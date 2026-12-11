//! Native, bounded Windows file-policy snapshot and copy, in-process and handle-based.
//!
//! The protocol of the PowerShell metadata helper (and checked against it), with three
//! deliberate improvements: every call goes through one handle opened without following
//! the final path component (a symbolic link, junction or other name-surrogate reparse
//! point is refused; a Cloud Files placeholder or Dedup file is the file itself); an
//! unprivileged read keeps the mandatory integrity label instead of dropping it; and a copy
//! writes the source's descriptor as it is stored (`SetKernelObjectSecurity`), where
//! `SetSecurityInfo` would merge the target folder's inheritable ACEs into an unprotected
//! DACL and mark an absent SACL present.
//!
//! Scope: what a copy writes and verifies, OWNER|GROUP|DACL|SACL|LABEL, with
//! SeSecurityPrivilege enabled on this thread while a handle is opened for the SACL, when the
//! token holds it (as GetNamedSecurityInfo did). Any failure in that scope narrows it to
//! OWNER|GROUP|DACL|LABEL (so elevation never makes a read or copy fail that would work
//! unprivileged); only ERROR_PRIVILEGE_NOT_HELD narrows that further to OWNER|GROUP|DACL. A
//! snapshot is the canonical descriptor bound to the scope captured.
//!
//! Reads are as raw as the write: `GetKernelObjectSecurity` returns the descriptor as the
//! file system stores it. `GetSecurityInfo` does not. For a DACL not marked auto-inherited
//! (no `SE_DACL_AUTO_INHERITED`: CI's temp folder and everything created below it) it
//! rewrites the descriptor against the parent folder's inheritable ACEs, marking matching
//! ACEs inherited and the DACL protected when the parent's ACEs are missing, and whether it
//! does depends on the information requested and the stored SACL bits (elevated CI: one
//! unchanged file read `0x8014` with the SACL requested, `0x9014` with only the label). A
//! snapshot through it was therefore not the policy, scopes disagreed, and a copy of such a
//! read wrote the rewrite (the protection) into the target.
//!
//! Resource attribute, scoped policy ID, process trust label and access filter ACEs are
//! outside the protocol: system components and file classification set them, a handle
//! opened by an ordinary process may not (elevated CI: ERROR_ACCESS_DENIED), so they are
//! neither written nor compared.
//!
//! These are synchronous file-system calls without a process deadline. Callers run them on
//! background workers (staging mutations, standalone tool jobs), never on a UI thread; a
//! hung network share blocks only that worker, for as long as the OS I/O timeouts allow.
use crate::security_descriptor::{self, DescriptorError, LABEL_INFORMATION, SACL_INFORMATION};
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HANDLE, WIN32_ERROR};
use windows::Win32::Security::{
    GetKernelObjectSecurity, GetSecurityDescriptorLength, OBJECT_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, SetKernelObjectSecurity,
};

mod deadline;
mod privilege;
mod streams;

const BASIC_POLICY: u32 = 0x0000_0007;
const LABEL_POLICY: u32 = BASIC_POLICY | LABEL_INFORMATION;
const SACL_POLICY: u32 = LABEL_POLICY | SACL_INFORMATION;
/// Widest first; see `narrows` for when a narrower one is tried.
const SCOPES: [u32; 3] = [SACL_POLICY, LABEL_POLICY, BASIC_POLICY];

const READ_CONTROL: u32 = 0x0002_0000;
const WRITE_DAC: u32 = 0x0004_0000;
const WRITE_OWNER: u32 = 0x0008_0000;
const ACCESS_SYSTEM_SECURITY: u32 = 0x0100_0000;
const FILE_READ_ATTRIBUTES: u32 = 0x0000_0080;
const SHARE_ALL: u32 = 0x1 | 0x2 | 0x4;
/// `FILE_FLAG_BACKUP_SEMANTICS` (folders too) | `FILE_FLAG_OPEN_REPARSE_POINT` (no follow).
const NO_FOLLOW: u32 = 0x0200_0000 | 0x0020_0000;

/// `ERROR_PRIVILEGE_NOT_HELD`.
const PRIVILEGE_NOT_HELD: u32 = 1314;
/// `ERROR_INVALID_NAME`, for a path with an embedded NUL.
const INVALID_NAME: u32 = 123;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicyError {
    /// The file has a named data stream, which a bounded save cannot preserve.
    NamedStreams,
    /// The path names a link, junction or other reparse point, which is never followed.
    ReparsePoint,
    /// A Win32 error opening the file or reading or applying its policy.
    Native(u32),
    /// A Win32 error listing the file's data streams.
    StreamQuery(u32),
    /// The descriptor is empty or exceeds 1 MiB.
    TooLarge,
    /// The OS returned a descriptor that is not well formed.
    Malformed,
    /// The target's policy differs from the source's after the copy.
    Differs,
    /// The source's policy changed while it was copied.
    SourceChanged,
}

fn descriptor_error(error: DescriptorError) -> PolicyError {
    match error {
        DescriptorError::TooLarge => PolicyError::TooLarge,
        DescriptorError::Malformed => PolicyError::Malformed,
    }
}

/// The policy of the file at `path`, comparable with any other snapshot. The whole
/// attempt (open, stream check, read, canonical form) runs in each scope `widest` tries.
pub fn file_policy_snapshot(path: &Path) -> Result<Vec<u8>, PolicyError> {
    let path = path.to_path_buf();
    deadline::bounded(deadline::DEADLINE, move |_| {
        widest(|scope| snapshot_in_scope(&path, scope))
    })
}

/// The policy in exactly `scope`, never narrowed: for comparison with a reference.
pub fn file_policy_snapshot_in_scope(path: &Path, scope: u32) -> Result<Vec<u8>, PolicyError> {
    let path = path.to_path_buf();
    deadline::bounded(deadline::DEADLINE, move |_| snapshot_in_scope(&path, scope))
}

fn snapshot_in_scope(path: &Path, scope: u32) -> Result<Vec<u8>, PolicyError> {
    let file = open(path, read_access(scope))?;
    streams::refuse_named(&file)?;
    Descriptor::read(&file, scope)?.snapshot()
}

/// Apply the policy of `source` to `target`, then verify both through their handles.
///
/// `target` must be a file the caller owns and discards on any error (staging's index
/// candidate, a save's replacement), and never publishes after an error: after
/// `ERROR_TIMEOUT` a write admitted before the deadline may still start or complete (see
/// `deadline`). That write is the source's own policy, the one the copy was to give it.
pub fn copy_file_policy(source: &Path, target: &Path) -> Result<(), PolicyError> {
    let (source, target) = (source.to_path_buf(), target.to_path_buf());
    deadline::bounded(deadline::DEADLINE, move |writes| {
        widest_attempt(|scope| copy_attempt(&source, &target, scope, writes))
    })
}

/// A failed attempt in one scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attempt {
    /// Nothing was written: `narrows` decides whether a narrower scope is tried.
    Failed(PolicyError),
    /// The policy was written, then not verified. Final: a narrower scope would only verify
    /// less of what was written (a changed audit ACE would pass unseen).
    Written(PolicyError),
}

impl From<PolicyError> for Attempt {
    fn from(error: PolicyError) -> Self {
        Self::Failed(error)
    }
}

impl Attempt {
    fn error(self) -> PolicyError {
        match self {
            Self::Failed(error) | Self::Written(error) => error,
        }
    }
}

/// One scope's copy alone, for the tests.
#[cfg(test)]
fn copy_in_scope(source: &Path, target: &Path, scope: u32) -> Result<(), PolicyError> {
    copy_attempt(source, target, scope, &deadline::Writes::new()).map_err(Attempt::error)
}

/// Every part of `scope` is written, from the source's descriptor read in that scope, and
/// verified in it. A part the source lacks is written as empty (a label is removed, an
/// audit SACL emptied), so a narrower copy after a wider one leaves only the source's own
/// parts behind.
fn copy_attempt(
    source: &Path,
    target: &Path,
    scope: u32,
    writes: &deadline::Writes,
) -> Result<(), Attempt> {
    let source = open(source, read_access(scope))?;
    streams::refuse_named(&source)?;
    let descriptor = Descriptor::read(&source, scope)?;
    let before = descriptor.snapshot()?;
    let target = open(target, read_access(scope) | WRITE_DAC | WRITE_OWNER)?;
    // One SetKernelObjectSecurity call: when it fails, nothing was written. None is admitted
    // past the deadline (one admitted before it may still run after it).
    writes.start(|| descriptor.apply(&target))??;
    let verify = || {
        if Descriptor::read(&target, scope)?.snapshot()? != before {
            return Err(PolicyError::Differs);
        }
        if Descriptor::read(&source, scope)?.snapshot()? != before {
            return Err(PolicyError::SourceChanged);
        }
        Ok(())
    };
    verify().map_err(Attempt::Written)
}

fn read_access(scope: u32) -> u32 {
    let system = if scope & SACL_INFORMATION != 0 {
        ACCESS_SYSTEM_SECURITY
    } else {
        0
    };
    READ_CONTROL | FILE_READ_ATTRIBUTES | system
}

/// Whether a failure in `scope` lets the next, narrower scope be tried. With the SACL in
/// scope any failure does, so an elevated caller is never worse off than an unprivileged
/// one (the narrower scope is recorded in the snapshot). Below it, only a missing
/// privilege does. Named streams and links are refused in every scope.
fn narrows(scope: u32, error: PolicyError) -> bool {
    match error {
        PolicyError::NamedStreams | PolicyError::ReparsePoint => false,
        _ if scope & SACL_INFORMATION != 0 => true,
        PolicyError::Native(code) => code == PRIVILEGE_NOT_HELD,
        _ => false,
    }
}

/// `attempt` in the widest scope `narrows` permits, widest first.
fn widest<T>(mut attempt: impl FnMut(u32) -> Result<T, PolicyError>) -> Result<T, PolicyError> {
    widest_attempt(|scope| attempt(scope).map_err(Attempt::Failed))
}

/// As `widest`, where a failure after a write is final in every scope.
fn widest_attempt<T>(mut attempt: impl FnMut(u32) -> Result<T, Attempt>) -> Result<T, PolicyError> {
    let mut last = PolicyError::Native(PRIVILEGE_NOT_HELD);
    for scope in SCOPES {
        match attempt(scope) {
            Ok(value) => return Ok(value),
            Err(Attempt::Failed(error)) if narrows(scope, error) => last = error,
            Err(failed) => return Err(failed.error()),
        }
    }
    Err(last)
}

/// Open `path` itself, never what a link names; a reparse point is refused.
fn open(path: &Path, access: u32) -> Result<File, PolicyError> {
    use std::os::windows::ffi::OsStrExt;
    if path.as_os_str().encode_wide().any(|unit| unit == 0) {
        return Err(PolicyError::Native(INVALID_NAME));
    }
    // ACCESS_SYSTEM_SECURITY is checked at open; the handle keeps it, so the privilege is
    // enabled for this open alone (no wider than GetNamedSecurityInfo's own window).
    let privilege = (access & ACCESS_SYSTEM_SECURITY != 0)
        .then(privilege::SecurityPrivilege::enable)
        .flatten();
    let opened = std::fs::OpenOptions::new()
        .access_mode(access)
        .share_mode(SHARE_ALL)
        .custom_flags(NO_FOLLOW)
        .open(path);
    drop(privilege);
    let file = opened.map_err(native)?;
    // Only a name surrogate (link, junction) stands for another object; a Cloud Files
    // placeholder or Dedup file is the file itself.
    let (attributes, tag) = streams::attribute_tag(&file)?;
    if crate::reparse::is_link(attributes, tag) {
        return Err(PolicyError::ReparsePoint);
    }
    Ok(file)
}

fn native(error: std::io::Error) -> PolicyError {
    PolicyError::Native(error.raw_os_error().map_or(0, |c| c as u32))
}

fn win32(error: &windows::core::Error) -> u32 {
    WIN32_ERROR::from_error(error).map_or(error.code().0 as u32, |c| c.0)
}

/// A self-relative descriptor for `info`, as `GetKernelObjectSecurity` returns it (the
/// file system's own, never rewritten), in aligned words.
struct Descriptor {
    info: u32,
    words: Vec<u64>,
}

impl Descriptor {
    fn read(file: &File, info: u32) -> Result<Self, PolicyError> {
        let handle = HANDLE(file.as_raw_handle());
        let mut words: Vec<u64> = Vec::new();
        // Twice at most: the size, then the descriptor; once more if it grew in between.
        for _ in 0..3 {
            let capacity = u32::try_from(words.len() * 8).map_err(|_| PolicyError::TooLarge)?;
            let buffer =
                (!words.is_empty()).then(|| PSECURITY_DESCRIPTOR(words.as_mut_ptr().cast()));
            let mut needed = 0u32;
            // SAFETY: the live handle of `file`; `buffer` is None with a zero length, or
            // `words`, `capacity` writable bytes alive for the call; a live out pointer.
            match unsafe {
                GetKernelObjectSecurity(handle, info, buffer, capacity, &raw mut needed)
            } {
                Ok(()) => return Ok(Self { info, words }),
                Err(e) if WIN32_ERROR::from_error(&e) == Some(ERROR_INSUFFICIENT_BUFFER) => {
                    let needed = needed as usize;
                    if needed == 0 || needed > security_descriptor::DESCRIPTOR_LIMIT {
                        return Err(PolicyError::TooLarge);
                    }
                    words = vec![0; needed.div_ceil(8)];
                }
                Err(e) => return Err(PolicyError::Native(win32(&e))),
            }
        }
        Err(PolicyError::Native(ERROR_INSUFFICIENT_BUFFER.0))
    }
    fn bytes(&self) -> Result<&[u8], PolicyError> {
        if self.words.is_empty() {
            return Err(PolicyError::Malformed);
        }
        let pointer = PSECURITY_DESCRIPTOR(self.words.as_ptr().cast_mut().cast());
        // SAFETY: a self-relative descriptor GetKernelObjectSecurity wrote into `words`.
        let len = unsafe { GetSecurityDescriptorLength(pointer) } as usize;
        if len == 0 || len > self.words.len() * 8 {
            return Err(PolicyError::Malformed);
        }
        // SAFETY: `len` bytes within `words`, alive as long as `self`.
        Ok(unsafe { std::slice::from_raw_parts(self.words.as_ptr().cast::<u8>(), len) })
    }
    fn snapshot(&self) -> Result<Vec<u8>, PolicyError> {
        security_descriptor::snapshot_bytes(self.info, self.bytes()?).map_err(descriptor_error)
    }
    /// Set every part of `info` on `target` as this descriptor stores it, protection and
    /// ACE inheritance flags included; nothing is merged from the target's folder.
    fn apply(&self, target: &File) -> Result<(), PolicyError> {
        let mut words = security_descriptor::to_set(self.bytes()?).map_err(descriptor_error)?;
        // SAFETY: the live handle of `target` and a well-formed self-relative descriptor in
        // `words`, aligned and alive for the call, which only reads it.
        unsafe {
            SetKernelObjectSecurity(
                HANDLE(target.as_raw_handle()),
                OBJECT_SECURITY_INFORMATION(self.info),
                PSECURITY_DESCRIPTOR(words.as_mut_ptr().cast()),
            )
        }
        .map_err(|e| PolicyError::Native(win32(&e)))
    }
}

#[cfg(test)]
mod copy_tests;
#[cfg(test)]
mod tests;
