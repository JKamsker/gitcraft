//! The last stage of a run on a merge put aside: brought back, its review shown, applied.
use super::*;
use crate::resolver::park::Parked;

/// Brings `put_aside` back and applies the agent's work on it. Every wait is for a state the
/// tab settles in: just after the merge is back, the parked list is empty only until the
/// reload's read of it is in, which lists the merge again as a recovery archive.
pub(super) fn apply_retained_run(
    h: &mut H<'_>,
    repo: &Repo,
    dir: &Path,
    put_aside: &Parked,
) -> Result<(), String> {
    // Bring it back: its branch, its merge as it was, and the review opened.
    let id = put_aside.id.as_str();
    act(h, ResolverAct::BringBack(id.to_owned()));
    assert!(
        wait(h, |t| t.resolver.reviewing()
            && t.resolver
                .run
                .as_ref()
                .is_some_and(|r| r.id == id && r.parked.is_none())),
        "brought back and shown"
    );
    // Not put aside any more: its archive is only kept for recovery, and listed as that.
    let active = crate::agent::repo_file(dir, &format!("parked/{id}"))?;
    assert!(!active.exists(), "no merge put aside: {}", active.display());
    let archive = crate::resolver::park::recovery_location(dir, put_aside)?;
    assert!(archive.ends_with("parked"), "{}", archive.display());
    assert!(
        wait(h, |t| !t.resolver.reading_parked
            && t.resolver.parked.as_slice()
                == std::slice::from_ref(put_aside)),
        "listed for recovery only"
    );
    // The panel on the right shows its changes again (conflicted and staged files), not the
    // commit looked at meanwhile.
    assert!(
        wait(h, |t| t
            .selected
            .and_then(|i| t.commits.get(i))
            .is_some_and(|c| c.hash == crate::repo::WIP_HASH)),
        "its changes selected"
    );
    assert!(merging(dir));
    assert_eq!(
        repo.git(&["symbolic-ref", "--short", "HEAD"])?.trim(),
        "main"
    );
    assert!(
        repo.git(&["ls-files", "-u"])?.contains("a.txt"),
        "the conflict is back"
    );

    // Apply: the agent's file, marked resolved.
    act(h, ResolverAct::Apply);
    assert!(
        wait(h, |t| phase(t) == Some(Phase::Applied)
            && t.busy_op.is_none()),
        "applied"
    );
    assert!(
        wait(h, |_| repo
            .git(&["ls-files", "-u"])
            .is_ok_and(|u| u.is_empty())),
        "marked resolved"
    );
    let a = std::fs::read_to_string(dir.join("a.txt")).map_err(|e| e.to_string())?;
    assert_eq!(a.trim_end(), RESOLVED);
    assert!(merging(dir), "the merge goes on, to be committed");
    Ok(())
}
