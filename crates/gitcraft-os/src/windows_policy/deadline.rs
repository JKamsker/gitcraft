//! A deadline on the policy work itself, as the PowerShell helper had (a 20-second child
//! deadline): staging snapshots and copies policy while it holds `index.lock`, and a file
//! system that stalls a call (a hung network share) must not keep that lock.
//!
//! The work runs on a thread of its own. Past the deadline, no write is admitted any more
//! (`Writes`), and that thread's pending synchronous I/O is cancelled (`CancelSynchronousIo`,
//! repeated through a short grace period, since it cancels only what is pending at that
//! moment), so a stalled call fails. The caller gets `ERROR_TIMEOUT` either way and releases
//! its lock. A thread the cancellation cannot stop is left to end on its own; a write it
//! reaches later is refused. A write admitted before the deadline can still start or
//! complete after it: admitted but not yet in the kernel looks, from user mode, the same as
//! in flight, and waiting it out would be unbounded again (a killed helper's in-kernel write
//! could complete as well). Hence `copy_file_policy`'s contract: its target is a file the
//! caller owns and never publishes after an error.
use super::{PolicyError, native};
use std::os::windows::io::AsRawHandle;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::SeqCst};
use std::sync::mpsc::{RecvTimeoutError, sync_channel};
use std::time::Duration;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::System::IO::CancelSynchronousIo;

pub(super) const DEADLINE: Duration = Duration::from_secs(20);
const GRACE: Duration = Duration::from_secs(1);
const CANCEL_EVERY: Duration = Duration::from_millis(50);
/// `ERROR_TIMEOUT`.
pub(super) const TIMEOUT: u32 = 1460;

const RUNNING: u8 = 0;
const WRITING: u8 = 1;
const EXPIRED: u8 = 2;

/// Admission of the work's writes: none is admitted once its deadline has passed; one
/// admitted before it may still run after it.
pub(super) struct Writes(AtomicU8);

impl Writes {
    pub(super) fn new() -> Self {
        Self(AtomicU8::new(RUNNING))
    }
    /// Admit and run `write` unless the deadline has passed (`Native(ERROR_TIMEOUT)`, nothing
    /// run).
    pub(super) fn start<R>(&self, write: impl FnOnce() -> R) -> Result<R, PolicyError> {
        if self
            .0
            .compare_exchange(RUNNING, WRITING, SeqCst, SeqCst)
            .is_err()
        {
            return Err(PolicyError::Native(TIMEOUT));
        }
        let written = write();
        // Fails only once expired, which then stays so.
        let _ = self.0.compare_exchange(WRITING, RUNNING, SeqCst, SeqCst);
        Ok(written)
    }
    fn expire(&self) {
        self.0.store(EXPIRED, SeqCst);
    }
}

/// `work`'s result if it finishes within `deadline`, else `Native(ERROR_TIMEOUT)`, after
/// no further write is admitted and its pending I/O is cancelled.
pub(super) fn bounded<T: Send + 'static>(
    deadline: Duration,
    work: impl FnOnce(&Writes) -> Result<T, PolicyError> + Send + 'static,
) -> Result<T, PolicyError> {
    let writes = Arc::new(Writes::new());
    let (done, result) = sync_channel(1);
    let worker = {
        let writes = writes.clone();
        std::thread::Builder::new()
            .name("gitcraft-file-policy".into())
            .spawn(move || {
                let _ = done.send(work(&writes));
            })
            .map_err(native)?
    };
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
        Err(RecvTimeoutError::Timeout) => writes.expire(),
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
    fn work_within_the_deadline_returns_its_own_result_and_may_write() {
        assert_eq!(bounded(DEADLINE, |writes| writes.start(|| 7)), Ok(7));
        assert_eq!(
            bounded(DEADLINE, |_| Err::<(), _>(PolicyError::Differs)),
            Err(PolicyError::Differs)
        );
    }

    #[test]
    fn no_write_is_admitted_after_the_deadline_where_cancelling_cannot_stop_the_work() {
        let wrote = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (ended, end) = sync_channel(1);
        let flag = wrote.clone();
        let result = bounded(Duration::from_millis(100), move |writes| {
            // Not I/O, so nothing to cancel: the work resumes after the deadline and grace.
            std::thread::sleep(GRACE + Duration::from_millis(500));
            let _ = ended.send(writes.start(|| flag.store(true, SeqCst)));
            Ok(())
        });
        assert_eq!(result, Err(PolicyError::Native(TIMEOUT)));
        let started = end.recv_timeout(Duration::from_secs(10));
        assert_eq!(started, Ok(Err(PolicyError::Native(TIMEOUT))));
        assert!(!wrote.load(SeqCst), "the late write never ran");
    }

    #[test]
    fn a_write_admitted_before_the_deadline_still_reports_the_timeout_to_the_caller() {
        let (ended, end) = sync_channel(1);
        let started = std::time::Instant::now();
        let result = bounded(Duration::from_millis(100), move |writes| {
            // Admitted in time, then paused past the deadline and grace before writing.
            let late = writes.start(|| std::thread::sleep(GRACE + Duration::from_secs(4)));
            let _ = ended.send(late);
            Ok(())
        });
        // The caller is not held by the admitted write and is told the copy failed, so it
        // never publishes the target the write may still change.
        assert_eq!(result, Err(PolicyError::Native(TIMEOUT)));
        assert!(
            started.elapsed() < GRACE + Duration::from_millis(2500),
            "not held"
        );
        assert_eq!(end.recv_timeout(Duration::from_secs(10)), Ok(Ok(())));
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
        let result = bounded(Duration::from_millis(200), move |_| {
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
