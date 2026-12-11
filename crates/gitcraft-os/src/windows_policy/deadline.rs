//! A deadline on the policy work itself, as the PowerShell helper had (a 20-second child
//! deadline): staging snapshots and copies policy while it holds `index.lock`, and a file
//! system that stalls a call (a hung network share) must not keep that lock.
//!
//! The work runs on a thread of its own. Past the deadline, that thread's pending
//! synchronous I/O is cancelled (`CancelSynchronousIo`, repeated through a short grace period,
//! since it cancels only what is pending at that moment), so the stalled call fails and the
//! work ends at its next check. The caller gets `ERROR_TIMEOUT` either way and releases its
//! lock. A call the file system does not cancel is left to finish on that thread; what it
//! may still write goes only to a target the caller has already been told is not prepared,
//! and so never publishes.
use super::{PolicyError, native};
use std::os::windows::io::AsRawHandle;
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::Duration;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::IO::CancelSynchronousIo;

pub(super) const DEADLINE: Duration = Duration::from_secs(20);
const GRACE: Duration = Duration::from_secs(1);
const CANCEL_EVERY: Duration = Duration::from_millis(50);
/// `ERROR_TIMEOUT`.
pub(super) const TIMEOUT: u32 = 1460;

/// `work`'s result if it finishes within `deadline`, else `Native(ERROR_TIMEOUT)` after its
/// pending I/O has been cancelled.
pub(super) fn bounded<T: Send + 'static>(
    deadline: Duration,
    work: impl FnOnce() -> Result<T, PolicyError> + Send + 'static,
) -> Result<T, PolicyError> {
    let (done, result) = sync_channel(1);
    let worker = std::thread::Builder::new()
        .name("gitcraft-file-policy".into())
        .spawn(move || {
            let _ = done.send(work());
        })
        .map_err(native)?;
    match result.recv_timeout(deadline) {
        Ok(result) => {
            let _ = worker.join();
            return result;
        }
        Err(RecvTimeoutError::Disconnected) => {
            // The work panicked: the panic belongs to the caller.
            if let Err(panic) = worker.join() {
                std::panic::resume_unwind(panic);
            }
            return Err(PolicyError::Malformed);
        }
        Err(RecvTimeoutError::Timeout) => {}
    }
    let mut waited = Duration::ZERO;
    while waited < GRACE && !worker.is_finished() {
        // SAFETY: the worker's thread handle, kept open by `worker`. Cancelling its pending
        // synchronous I/O makes that one call fail; with none pending, the error is ignored.
        let _ = unsafe { CancelSynchronousIo(HANDLE(worker.as_raw_handle())) };
        std::thread::sleep(CANCEL_EVERY);
        waited += CANCEL_EVERY;
    }
    // Dropping `worker` detaches a thread the cancellation could not stop.
    Err(PolicyError::Native(TIMEOUT))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use std::time::Instant;
    use windows::Win32::System::Pipes::CreatePipe;

    #[test]
    fn work_within_the_deadline_returns_its_own_result() {
        assert_eq!(bounded(DEADLINE, || Ok(7)), Ok(7));
        assert_eq!(
            bounded(DEADLINE, || Err::<(), _>(PolicyError::Differs)),
            Err(PolicyError::Differs)
        );
    }

    #[test]
    fn a_stalled_call_times_out_and_its_pending_io_is_cancelled() {
        let (mut read, mut write) = (HANDLE::default(), HANDLE::default());
        // SAFETY: two live out pointers; the handles are owned below.
        unsafe { CreatePipe(&raw mut read, &raw mut write, None, 0) }.expect("pipe");
        // SAFETY: handles just created and owned by nothing else.
        let (read, write) = unsafe {
            (
                OwnedHandle::from_raw_handle(read.0),
                OwnedHandle::from_raw_handle(write.0),
            )
        };
        let (ended, end) = sync_channel(1);
        let started = Instant::now();
        // A synchronous read of a pipe nobody writes to: it stalls as a hung share would.
        let result = bounded(Duration::from_millis(200), move || {
            let mut byte = [0u8; 1];
            let read = std::fs::File::from(read).read(&mut byte);
            let _ = ended.send(read.map_err(|e| e.raw_os_error()));
            Ok(())
        });
        assert_eq!(result, Err(PolicyError::Native(TIMEOUT)));
        assert!(started.elapsed() < Duration::from_secs(5), "bounded wait");
        // ERROR_OPERATION_ABORTED: the stalled read itself was cancelled, not abandoned.
        let read = end.recv_timeout(Duration::from_secs(5));
        assert_eq!(read, Ok(Err(Some(995))));
        drop(write);
    }
}
