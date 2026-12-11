//! The in-process policy protocol against the reviewed PowerShell helper, on real files.
use super::native_fixtures::{icacls, native, scope_of, write};
use super::*;
use std::path::PathBuf;

const LABEL: u32 = 0x10;

/// Inherited, granted, denied, low-integrity-labelled, and protected under a parent whose
/// inheritable ACE widens access. Each with the folder a copy target should be made in.
///
/// Every fixture's DACL is first reset (`icacls /reset`) to its folder's inheritance and
/// thereby marked auto-inherited, as on a typical volume. CI's temp folder is not, and for a
/// DACL not so marked the helper's GetNamedSecurityInfo rewrites what it reads against the
/// parent folder (unprivileged: explicit ACEs reported as inherited), where the native
/// reader returns the descriptor as stored. `gitcraft-os`'s copy tests pin that case.
fn fixtures(dir: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let wide = dir.join("wide");
    std::fs::create_dir(&wide).map_err(|e| e.to_string())?;
    icacls(&wide, &["/grant", "*S-1-1-0:(OI)(CI)(F)"])?;
    let mut files = Vec::new();
    for (name, args) in [
        ("inherited", &[][..]),
        ("granted ' $() & ü", &["/grant:r", "*S-1-1-0:(R)"][..]),
        ("denied", &["/deny", "*S-1-1-0:(WD)"][..]),
        ("labelled", &["/setintegritylevel", "L"][..]),
    ] {
        let path = dir.join(name);
        write(&path, b"policy fixture")?;
        icacls(&path, &["/reset"])?;
        if !args.is_empty() {
            icacls(&path, args)?;
        }
        files.push((path, dir.to_path_buf()));
    }
    let protected = wide.join("protected");
    write(&protected, b"policy fixture")?;
    icacls(&protected, &["/reset"])?;
    icacls(&protected, &["/inheritance:d"])?;
    icacls(&protected, &["/remove:g", "*S-1-1-0"])?;
    files.push((protected, wide));
    Ok(files)
}

#[test]
fn native_snapshots_equal_the_helpers_in_its_scope_and_tell_policies_apart() -> Result<(), String> {
    let temp = crate::git::file_comparison::Scratch::new()?;
    let files = fixtures(&temp.0)?;
    let mut seen = Vec::new();
    for (path, _) in &files {
        let helper = script_snapshot(path)?;
        assert_eq!(
            native(path, scope_of(&helper)?)?,
            helper,
            "{}",
            path.display()
        );
        let widest = snapshot(path)?;
        assert_eq!(widest, snapshot(path)?, "repeated reads are stable");
        assert_ne!(
            scope_of(&widest)? & LABEL,
            0,
            "the label is in scope unprivileged"
        );
        seen.push(widest);
    }
    for (i, a) in seen.iter().enumerate() {
        for b in &seen[i + 1..] {
            assert_ne!(a, b, "every fixture policy is distinct");
        }
    }
    Ok(())
}

#[test]
fn a_low_integrity_label_is_captured_and_kept_across_a_copy() -> Result<(), String> {
    let temp = crate::git::file_comparison::Scratch::new()?;
    let source = temp.0.join("source");
    write(&source, b"labelled")?;
    let unlabelled = snapshot(&source)?;
    icacls(&source, &["/setintegritylevel", "L"])?;
    let labelled = snapshot(&source)?;
    assert_ne!(labelled, unlabelled, "the label is part of the policy");
    let target = temp.0.join("target");
    write(&target, b"candidate")?;
    assert_ne!(snapshot(&target)?, labelled);
    prepare(&source, &target)?;
    assert_eq!(snapshot(&target)?, labelled);
    // The helper's narrower scope never saw the label; the native copy agrees within it.
    let basic = scope_of(&script_snapshot(&source)?)?;
    assert_eq!(native(&target, basic)?, script_snapshot(&source)?);
    Ok(())
}

#[test]
fn native_copies_reproduce_every_fixture_policy_as_the_helper_reads_it() -> Result<(), String> {
    // Only the helper's reader is the reference here. Its SetNamedSecurityInfo copy merges
    // the target folder's inheritable ACEs into an unprotected DACL, so on a folder whose
    // DACL is not auto-inherited (CI's temp folder) it is no faithful copy itself.
    let temp = crate::git::file_comparison::Scratch::new()?;
    for (i, (source, folder)) in fixtures(&temp.0)?.iter().enumerate() {
        let target = folder.join(format!("native-{i}"));
        write(&target, b"candidate")?;
        let expected = snapshot(source)?;
        if i > 0 {
            // Only the plainly inherited fixture already equals a fresh sibling.
            assert_ne!(snapshot(&target)?, expected, "{}", source.display());
        }
        if let Err(e) = prepare(source, &target) {
            let hex = |b: Vec<u8>| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
            return Err(format!(
                "{}: {e}\nsource {}\ntarget {}",
                source.display(),
                hex(snapshot(source)?),
                hex(snapshot(&target)?)
            ));
        }
        assert_eq!(snapshot(&target)?, expected, "{}", source.display());
        let helper = script_snapshot(source)?;
        assert_eq!(native(&target, scope_of(&helper)?)?, helper);
    }
    Ok(())
}

#[test]
#[ignore = "requires an elevated shell with SeSecurityPrivilege held; run explicitly"]
fn elevated_audit_aces_are_captured_and_copied_like_the_helper() -> Result<(), String> {
    let temp = crate::git::file_comparison::Scratch::new()?;
    let source = temp.0.join("audited");
    write(&source, b"audited")?;
    let plain = snapshot(&source)?;
    if scope_of(&plain)? & 0x8 == 0 {
        return Err("not elevated: the audit SACL is not in scope".into());
    }
    let powershell = PathBuf::from(std::env::var_os("SystemRoot").ok_or("No SystemRoot")?)
        .join("System32")
        .join("WindowsPowerShell")
        .join("v1.0")
        .join("powershell.exe");
    super::native_fixtures::run(fixture_policy_command(&powershell, &source, true))?;
    let audited = snapshot(&source)?;
    assert_ne!(audited, plain, "the audit ACE is part of the policy");
    let helper = script_snapshot(&source)?;
    assert_eq!(native(&source, scope_of(&helper)?)?, helper);
    let target = temp.0.join("target");
    write(&target, b"candidate")?;
    prepare(&source, &target)?;
    assert_eq!(snapshot(&target)?, audited, "the audit ACE is copied");
    Ok(())
}
