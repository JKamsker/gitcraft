//! Copies between real files whose policy is set natively: a copy writes exactly the
//! source's descriptor in its scope, whatever the target or the target's folder holds.
use super::tests::temp;
use super::*;
use std::path::PathBuf;
use windows::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
use windows::core::PCWSTR;

const DACL: u32 = 0x0000_0004;

/// Set the parts `info` of the descriptor `sddl` on `path` as given (nothing merged).
pub(super) fn set(path: &Path, info: u32, sddl: &str) -> Result<(), String> {
    let text: Vec<u16> = sddl.encode_utf16().chain([0]).collect();
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: a NUL-terminated string alive for the call and a live out pointer; the
    // returned descriptor is freed below.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            PCWSTR(text.as_ptr()),
            1,
            &raw mut descriptor,
            None,
        )
    }
    .map_err(|e| format!("{sddl}: {e}"))?;
    let set = open(path, read_access(info) | WRITE_DAC | WRITE_OWNER)
        .map_err(|e| format!("{}: {e:?}", path.display()))
        .and_then(|file| {
            // SAFETY: the live handle of `file` and the descriptor converted above.
            unsafe {
                SetKernelObjectSecurity(
                    HANDLE(file.as_raw_handle()),
                    OBJECT_SECURITY_INFORMATION(info),
                    descriptor,
                )
            }
            .map_err(|e| format!("{sddl} on {}: {e}", path.display()))
        });
    // SAFETY: allocated by the conversion above and freed exactly once.
    let _ = unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
    set
}

fn files<const N: usize>(dir: &Path, names: [&str; N]) -> Result<[PathBuf; N], String> {
    let paths = names.map(|name| dir.join(name));
    for path in &paths {
        std::fs::write(path, b"policy").map_err(|e| e.to_string())?;
    }
    Ok(paths)
}

fn scope_of(snapshot: &[u8]) -> u32 {
    snapshot
        .first_chunk::<4>()
        .map_or(0, |b| u32::from_le_bytes(*b))
}

/// The snapshot of `path` in `scope`, in hex, for a failure message.
fn hex(path: &Path, scope: u32) -> String {
    match file_policy_snapshot_in_scope(path, scope) {
        Ok(bytes) => bytes.iter().map(|b| format!("{b:02x}")).collect(),
        Err(e) => format!("{e:?}"),
    }
}

/// Both files' snapshots in `scope`, and the target's before the copy, for a failure message.
fn compare(source: &Path, target: &Path, scope: u32, before: &str) -> String {
    format!(
        "scope {scope:#x}\nsource {}\ntarget {}\nbefore {before}",
        hex(source, scope),
        hex(target, scope)
    )
}

#[test]
fn an_unprotected_dacl_is_copied_as_stored_never_merged_with_the_target_folder()
-> Result<(), String> {
    let dir = temp("verbatim").map_err(|e| e.to_string())?;
    let folder = dir.0.join("folder");
    std::fs::create_dir(&folder).map_err(|e| e.to_string())?;
    // As in CI's temp folder: inheritable ACEs in a DACL that is not auto-inherited, so the
    // folder's files receive them as explicit ACEs. SetSecurityInfo with an unprotected DACL
    // merged them in again (as inherited) after the source's own: 3 ACEs became 6.
    set(
        &folder,
        DACL,
        "D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FA;;;OW)",
    )?;
    let [source, target] = files(&folder, ["source", "target"])?;
    set(&source, DACL, "D:(A;;FA;;;OW)(A;;FR;;;WD)")?;
    let expected = file_policy_snapshot(&source).map_err(|e| format!("{e:?}"))?;
    assert_ne!(file_policy_snapshot(&target), Ok(expected.clone()));
    assert_eq!(copy_file_policy(&source, &target), Ok(()));
    assert_eq!(file_policy_snapshot(&target), Ok(expected));
    // A narrower retry of the same copy after a wider one.
    for scope in [LABEL_POLICY, BASIC_POLICY] {
        let before = hex(&target, scope);
        let copied = copy_in_scope(&source, &target, scope);
        let context = compare(&source, &target, scope, &before);
        assert_eq!(copied, Ok(()), "{context}");
    }
    Ok(())
}

#[test]
fn a_label_is_copied_and_a_missing_label_is_copied_as_missing() -> Result<(), String> {
    let dir = temp("label").map_err(|e| e.to_string())?;
    let [labelled, plain, target] = files(&dir.0, ["labelled", "plain", "target"])?;
    set(&labelled, LABEL_INFORMATION, "S:(ML;;NW;;;LW)")?;
    let low = file_policy_snapshot(&labelled).map_err(|e| format!("{e:?}"))?;
    let unlabelled = file_policy_snapshot(&plain).map_err(|e| format!("{e:?}"))?;
    assert_ne!(
        low, unlabelled,
        "the label is in scope with or without privilege"
    );
    assert_eq!(copy_file_policy(&labelled, &target), Ok(()));
    assert_eq!(file_policy_snapshot(&target), Ok(low));
    assert_eq!(copy_file_policy(&plain, &target), Ok(()));
    assert_eq!(file_policy_snapshot(&target), Ok(unlabelled));
    Ok(())
}

#[test]
fn every_scope_copies_on_its_own_and_after_a_wider_one() -> Result<(), String> {
    let dir = temp("scopes").map_err(|e| e.to_string())?;
    let [source, plain, target] = files(&dir.0, ["source", "plain", "target"])?;
    // One protected DACL on every file, so neither the kernel's auto-inheritance nor CI's
    // temp folder decides it. (There, writing the SACL converted the source's explicit ACEs
    // into inherited ones, which NTFS then kept over the equal explicit ACEs of another file
    // whose DACL a narrower copy set: see the module documentation.)
    for path in [&source, &plain, &target] {
        set(path, DACL, "D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;FA;;;OW)")?;
    }
    let held = privilege::SecurityPrivilege::enable().is_some();
    let scopes: &[u32] = if held {
        // An audit ACE as well as the label, both copied in the SACL scope.
        set(
            &source,
            SACL_INFORMATION | LABEL_INFORMATION,
            "S:(AU;SA;FR;;;WD)(ML;;NW;;;LW)",
        )?;
        &SCOPES
    } else {
        set(&source, LABEL_INFORMATION, "S:(ML;;NW;;;LW)")?;
        &SCOPES[1..]
    };
    let widest = file_policy_snapshot(&source).map_err(|e| format!("{e:?}"))?;
    assert_eq!(
        scope_of(&widest),
        scopes[0],
        "the widest scope this caller may use"
    );
    assert_eq!(copy_file_policy(&source, &target), Ok(()));
    assert_eq!(file_policy_snapshot(&target), Ok(widest));
    // Unprivileged too: the label scope alone removes a label the source lacks.
    let before = hex(&target, LABEL_POLICY);
    let copied = copy_in_scope(&plain, &target, LABEL_POLICY);
    let context = compare(&plain, &target, LABEL_POLICY, &before);
    assert_eq!(copied, Ok(()), "{context}");
    for &scope in scopes {
        let fresh = dir.0.join(format!("fresh-{scope:x}"));
        std::fs::write(&fresh, b"policy").map_err(|e| e.to_string())?;
        assert_eq!(copy_in_scope(&source, &fresh, scope), Ok(()), "{scope:#x}");
        assert_eq!(
            file_policy_snapshot_in_scope(&fresh, scope),
            file_policy_snapshot_in_scope(&source, scope),
            "{scope:#x}"
        );
        // A narrower retry after a wider attempt: what the wider one wrote outside the
        // narrower scope is the source's own and is not compared.
        for &narrower in scopes.iter().filter(|&&s| s < scope) {
            let before = hex(&fresh, narrower);
            let copied = copy_in_scope(&plain, &fresh, narrower);
            let context = compare(&plain, &fresh, narrower, &before);
            assert_eq!(copied, Ok(()), "{context}");
        }
    }
    Ok(())
}
