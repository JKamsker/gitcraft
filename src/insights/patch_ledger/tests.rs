//! A fork's `main` and its `refs/remotes/upstream/main`, in a real repository.

use super::*;
use crate::git::fixture::Repo;
use crate::insights::Evidence;

/// A repository whose upstream is where `main` is now.
fn fork(name: &str) -> Result<Repo, String> {
    let repo = Repo::new(name)?;
    let files = [("a.txt", Some("1\n2\n3\n4\n5\n")), ("b.txt", Some("b\n"))];
    repo.commit("base", &files)?;
    repo.git(&["branch", "upstream"])?;
    Ok(repo)
}

/// Commits on upstream, with `main` checked out again after.
fn upstream(repo: &Repo, message: &str, files: &[(&str, Option<&str>)]) -> Result<String, String> {
    repo.git(&["checkout", "-q", "upstream"])?;
    let made = repo.commit(message, files)?;
    repo.git(&["update-ref", "refs/remotes/upstream/main", &made])?;
    repo.git(&["checkout", "-q", "main"])?;
    Ok(made)
}

fn ledger(commits: &[&str]) -> Ledger {
    let mut ledger = Ledger::default();
    for commit in commits {
        ledger.put(Entry {
            commit: (*commit).to_owned(),
            ..Entry::default()
        });
    }
    ledger
}

fn hashes(briefs: &[crate::insights::cherry_plan::Brief]) -> Vec<&str> {
    briefs.iter().map(|b| b.hash.as_str()).collect()
}

#[test]
fn a_patch_upstream_made_too_is_possibly_upstreamed_and_stays() -> Result<(), String> {
    let repo = fork("ledger-same")?;
    let ours = repo.commit("Two", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    let theirs = upstream(&repo, "Else", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    let ledger = ledger(&[&ours]);
    let before = ledger.clone();
    let report = check(repo.path(), &ledger)?;
    assert_eq!(ledger, before);
    let found = &report.entries[0];
    assert_eq!((&found.standing, &found.error), (&Standing::On, &None));
    let [Sign::Same(same), Sign::NothingLeft] = &found.signs[..] else {
        return Err(format!("{:?}", found.signs));
    };
    assert_eq!(same.hash, theirs);
    assert_eq!(found.applying, None);
    assert_eq!(found.flags(Status::Carried), [Flag::PossiblyUpstreamed]);
    assert_eq!(found.flags(Status::Upstreamed), [Flag::StillOnBranch]);
    assert!(report.unrecorded.is_empty());
    let at = Upstream::At {
        name: "refs/remotes/upstream/main".into(),
        tip: theirs.clone(),
        guessed: true,
    };
    assert_eq!(report.upstream, at);
    let tips = [
        ("HEAD".to_owned(), ours),
        ("upstream/main".to_owned(), theirs),
    ];
    assert_eq!(report.provenance.tips, tips);
    Ok(())
}

#[test]
fn conflicts_name_the_files_and_the_upstream_commits_behind_them() -> Result<(), String> {
    let repo = fork("ledger-conflict")?;
    let ours = repo.commit("ours", &[("a.txt", Some("1\n2\nOURS\n4\n5\n"))])?;
    let clean = repo.commit("clean", &[("b.txt", Some("c\n"))])?;
    let theirs = upstream(&repo, "theirs", &[("a.txt", Some("1\n2\nTHEIRS\n4\n5\n"))])?;
    let report = check(repo.path(), &ledger(&[&ours, &clean]))?;
    let Some(Applying::Conflicts(files)) = &report.entries[0].applying else {
        return Err(format!("{:?}", report.entries[0]));
    };
    assert_eq!((files.len(), files[0].path.as_str()), (1, "a.txt"));
    assert_eq!(hashes(&files[0].changed_by), [&theirs]);
    assert_eq!(report.entries[0].flags(Status::Proposed), [Flag::Conflicts]);
    assert_eq!(report.entries[1].applying, Some(Applying::Clean));
    assert!(report.entries[1].flags(Status::Carried).is_empty());
    assert!(report.entries.iter().all(|e| e.signs.is_empty()));
    Ok(())
}

#[test]
fn a_patch_on_another_patch_applies_after_it() -> Result<(), String> {
    let repo = fork("ledger-stacked")?;
    let one = repo.commit("one", &[("a.txt", Some("1\n2\nA\n4\n5\n"))])?;
    let two = repo.commit("two", &[("a.txt", Some("1\n2\nB\n4\n5\n"))])?;
    upstream(&repo, "aside", &[("b.txt", Some("c\n"))])?;
    // The ledger's order isn't the branch's.
    let report = check(repo.path(), &ledger(&[&two, &one]))?;
    let applying: Vec<_> = report.entries.iter().map(|e| e.applying.clone()).collect();
    assert_eq!(
        applying,
        [Some(Applying::AfterEarlier), Some(Applying::Clean)]
    );
    // Without the first written down, nothing says that it would be there.
    let alone = check(repo.path(), &ledger(&[&two]))?;
    assert!(matches!(
        alone.entries[0].applying,
        Some(Applying::Conflicts(_))
    ));
    assert_eq!(hashes(&alone.unrecorded), [&one]);
    Ok(())
}

#[test]
fn stacked_patches_are_recognised_after_a_rebase() -> Result<(), String> {
    let repo = fork("ledger-stack-rebased")?;
    let one = repo.commit("one", &[("a.txt", Some("1\n2\nA\n4\n5\n"))])?;
    let two = repo.commit("two", &[("a.txt", Some("1\n2\nB\n4\n5\n"))])?;
    upstream(&repo, "aside", &[("b.txt", Some("c\n"))])?;
    repo.git(&["rebase", "-q", "refs/remotes/upstream/main"])?;
    let report = check(repo.path(), &ledger(&[&one, &two]))?;
    let rewritten = |e: &Checked| matches!(e.standing, Standing::Rewritten(_));
    assert!(report.entries.iter().all(rewritten));
    let applying: Vec<_> = report.entries.iter().map(|e| e.applying.clone()).collect();
    assert_eq!(
        applying,
        [Some(Applying::Clean), Some(Applying::AfterEarlier)]
    );
    assert_eq!(report.provenance.partial, None);
    Ok(())
}

#[test]
fn a_reverted_patch_is_not_simply_there() -> Result<(), String> {
    let repo = fork("ledger-reverted")?;
    let ours = repo.commit("Two", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    upstream(&repo, "Else", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    repo.git(&["revert", "--no-edit", "HEAD"])?;
    let revert = repo.rev("HEAD")?;
    let ledger = ledger(&[&ours]);
    let found = check(repo.path(), &ledger)?.entries.remove(0);
    assert_eq!(found.standing, Standing::On);
    assert_eq!(found.reverted.as_ref().map(|c| &c.hash), Some(&revert));
    let flags = [Flag::PossiblyUpstreamed, Flag::PossiblyReverted];
    assert_eq!(found.flags(Status::Carried), flags);
    assert!(found.flags(Status::Retired).is_empty());
    // The revert reverted, it is there again; upstream's taken back isn't there any more.
    repo.git(&["revert", "--no-edit", "HEAD"])?;
    repo.git(&["checkout", "-q", "upstream"])?;
    repo.git(&["revert", "--no-edit", "HEAD"])?;
    let back = repo.rev("HEAD")?;
    repo.git(&["update-ref", "refs/remotes/upstream/main", &back])?;
    repo.git(&["checkout", "-q", "main"])?;
    let found = check(repo.path(), &ledger)?.entries.remove(0);
    assert_eq!(found.reverted, None);
    let [Sign::Same(_), Sign::TakenBack { by, .. }] = &found.signs[..] else {
        return Err(format!("{:?}", found.signs));
    };
    assert_eq!(by.hash, back);
    assert_eq!(found.applying, Some(Applying::Clean));
    assert!(found.flags(Status::Carried).is_empty());
    // Upstream has it again, its commit in its history besides.
    let again = upstream(&repo, "Again", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    repo.git(&["checkout", "-q", "main"])?;
    let mut report = check(repo.path(), &ledger)?;
    let found = report.entries.remove(0);
    let [Sign::Same(same), Sign::NothingLeft] = &found.signs[..] else {
        return Err(format!("{:?}", found.signs));
    };
    assert_eq!(same.hash, again);
    let taken = Checked {
        signs: vec![
            Sign::Contains,
            Sign::TakenBack {
                of: ours.clone(),
                by: same.clone(),
            },
            Sign::NothingLeft,
        ],
        ..found
    };
    let flags = [Flag::PossiblyUpstreamed];
    assert_eq!(taken.flags(Status::Carried), flags);
    assert!(taken.flags(Status::Upstreamed).is_empty());
    Ok(())
}

#[test]
fn a_revert_rebased_with_its_patch_is_still_told() -> Result<(), String> {
    let repo = fork("ledger-revert-rebased")?;
    let ours = repo.commit("ours", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    repo.git(&["revert", "--no-edit", "HEAD"])?;
    upstream(&repo, "aside", &[("b.txt", Some("c\n"))])?;
    repo.git(&["rebase", "-q", "refs/remotes/upstream/main"])?;
    let found = check(repo.path(), &ledger(&[&ours]))?.entries.remove(0);
    assert!(matches!(found.standing, Standing::Rewritten(_)));
    let revert = found.reverted.as_ref().map(|c| c.hash.clone());
    assert_eq!(revert, Some(repo.rev("HEAD")?));
    assert_eq!(found.flags(Status::Carried), [Flag::PossiblyReverted]);
    // Picked again after the revert, it is there.
    repo.git(&["cherry-pick", &ours])?;
    let found = check(repo.path(), &ledger(&[&ours]))?.entries.remove(0);
    assert_eq!(found.reverted, None);
    let Standing::Rewritten(now) = &found.standing else {
        return Err(format!("{found:?}"));
    };
    assert_eq!(now.hash, repo.rev("HEAD")?);
    Ok(())
}

#[test]
fn a_remotes_head_is_the_branch_it_stands_for() -> Result<(), String> {
    let repo = fork("ledger-head")?;
    let tip = repo.rev("HEAD")?;
    let (head, main) = ("refs/remotes/upstream/HEAD", "refs/remotes/upstream/trunk");
    repo.git(&["update-ref", main, &tip])?;
    repo.git(&["symbolic-ref", head, main])?;
    let mut ledger = ledger(&[]);
    for guessed in [true, false] {
        let report = check(repo.path(), &ledger)?;
        let at = Upstream::At {
            name: main.into(),
            tip: tip.clone(),
            guessed,
        };
        assert_eq!(report.upstream, at);
        assert_eq!(report.provenance.tips[1].0, "upstream/trunk");
        ledger.upstream = Some(head.into());
    }
    Ok(())
}

#[test]
fn a_rebased_patch_is_found_again_and_a_dropped_one_is_said() -> Result<(), String> {
    let repo = fork("ledger-rebased")?;
    let kept = repo.commit("kept", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    let edited = repo.commit("edited", &[("b.txt", Some("c\n"))])?;
    let dropped = repo.commit("dropped", &[("d.txt", Some("d\n"))])?;
    upstream(&repo, "aside", &[("o.txt", Some("o\n"))])?;
    repo.git(&["reset", "-q", "--hard", "refs/remotes/upstream/main"])?;
    repo.git(&["cherry-pick", &kept])?;
    let again = repo.rev("HEAD")?;
    let other = repo.commit("edited", &[("b.txt", Some("d\n"))])?;
    let gone = "1".repeat(40);
    let report = check(repo.path(), &ledger(&[&kept, &edited, &dropped, &gone]))?;
    let standing: Vec<&Standing> = report.entries.iter().map(|e| &e.standing).collect();
    let [
        Standing::Rewritten(now),
        Standing::Off { alike: Some(alike) },
        off,
        missing,
    ] = &standing[..]
    else {
        return Err(format!("{standing:?}"));
    };
    assert_eq!((&now.hash, &alike.hash), (&again, &other));
    assert_eq!(**off, Standing::Off { alike: None });
    assert_eq!(**missing, Standing::Missing);
    assert_eq!(report.entries[3].commit, None);
    assert_eq!(
        report.entries[3].flags(Status::Carried),
        [Flag::NotOnBranch]
    );
    assert!(report.entries[3].flags(Status::Retired).is_empty());
    // The rewritten one is the ledger's; the edited one isn't, as it may be another change.
    assert_eq!(hashes(&report.unrecorded), [&other]);
    Ok(())
}

#[test]
fn upstream_commits_that_speak_of_a_patch_are_a_hint() -> Result<(), String> {
    let repo = fork("ledger-named")?;
    let title = "Keep the lock while writing";
    let ours = repo.commit(title, &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    let by_title = upstream(&repo, title, &[("a.txt", Some("1\nY\n3\n4\n5\n"))])?;
    let by_request = upstream(&repo, "Lock it (#12)", &[("c.txt", Some("c\n"))])?;
    let message = format!("Pick\n\n(cherry picked from commit {ours})");
    let by_hash = upstream(&repo, &message, &[("d.txt", Some("d\n"))])?;
    let mut ledger = ledger(&[&ours]);
    ledger.entries[0].link = "https://forge.example/a/b/pull/12".into();
    let report = check(repo.path(), &ledger)?;
    let signs = &report.entries[0].signs;
    let [
        Sign::NamesCommit(a),
        Sign::NamesRequest(b),
        Sign::SameTitle(c),
    ] = &signs[..]
    else {
        return Err(format!("{signs:?}"));
    };
    assert_eq!(
        [&a.hash, &b.hash, &c.hash],
        [&by_hash, &by_request, &by_title]
    );
    assert!(signs.iter().all(|s| s.evidence() == Evidence::Inferred));
    assert!(matches!(
        report.entries[0].applying,
        Some(Applying::Conflicts(_))
    ));
    Ok(())
}

#[test]
fn a_merged_patch_is_in_upstream_itself() -> Result<(), String> {
    let repo = fork("ledger-merged")?;
    let ours = repo.commit("ours", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    repo.git(&["update-ref", "refs/remotes/upstream/main", &ours])?;
    let report = check(repo.path(), &ledger(&[&ours]))?;
    assert_eq!(report.entries[0].signs, [Sign::Contains]);
    assert!(report.entries[0].flags(Status::Upstreamed).is_empty());
    assert_eq!(report.entries[0].applying, None);
    Ok(())
}

#[test]
fn without_an_upstream_nothing_is_compared() -> Result<(), String> {
    let repo = fork("ledger-unset")?;
    let ours = repo.commit("ours", &[("a.txt", Some("1\nX\n3\n4\n5\n"))])?;
    let mut ledger = ledger(&[&ours]);
    let report = check(repo.path(), &ledger)?;
    assert_eq!(report.upstream, Upstream::Unset);
    let found = &report.entries[0];
    assert_eq!((&found.standing, &found.applying), (&Standing::On, &None));
    ledger.upstream = Some("refs/remotes/gone/main".into());
    let gone = Upstream::Gone("refs/remotes/gone/main".into());
    assert_eq!(check(repo.path(), &ledger)?.upstream, gone);
    ledger.upstream = Some("refs/heads/upstream".into());
    ledger.branch = Some("refs/heads/upstream".into());
    let report = check(repo.path(), &ledger)?;
    assert_eq!(report.entries[0].standing, Standing::Off { alike: None });
    assert_eq!(report.entries[0].applying, Some(Applying::Clean));
    Ok(())
}

const CHANGED: [(&str, Option<&str>); 1] = [("a.txt", Some("1\nX\n3\n4\n5\n"))];

#[test]
fn a_patch_picked_again_after_its_revert_is_there() -> Result<(), String> {
    let repo = fork("ledger-again")?;
    let ours = repo.commit("ours", &CHANGED)?;
    repo.git(&["revert", "--no-edit", "HEAD"])?;
    repo.git(&["cherry-pick", &ours])?;
    let found = check(repo.path(), &ledger(&[&ours]))?.entries.remove(0);
    assert_eq!((found.standing, found.reverted), (Standing::On, None));
    Ok(())
}

#[test]
fn the_revert_of_the_merge_that_brought_a_patch_is_told() -> Result<(), String> {
    let repo = fork("ledger-merge-reverted")?;
    repo.git(&["checkout", "-q", "-b", "topic"])?;
    let ours = repo.commit("ours", &CHANGED)?;
    repo.git(&["checkout", "-q", "upstream"])?;
    let before = repo.commit("aside", &[("b.txt", Some("c\n"))])?;
    repo.git(&["merge", "-q", "--no-ff", "-m", "merge", "topic"])?;
    repo.git(&["revert", "--no-edit", "-m1", "HEAD"])?;
    let revert = repo.rev("HEAD")?;
    repo.git(&["update-ref", "refs/remotes/upstream/main", "HEAD"])?;
    let mut ledger = ledger(&[&ours, &before]);
    ledger.branch = Some("refs/heads/upstream".into());
    let report = check(repo.path(), &ledger)?;
    let [found, other] = &report.entries[..] else {
        return Err(format!("{report:?}"));
    };
    let [Sign::Contains, Sign::TakenBack { of, by }] = &found.signs[..] else {
        return Err(format!("{:?}", found.signs));
    };
    assert_eq!((of, &by.hash), (&ours, &revert));
    assert_eq!(found.applying, Some(Applying::Clean));
    assert_eq!(found.flags(Status::Carried), [Flag::PossiblyReverted]);
    // What was there before the merge is there still.
    assert_eq!(
        (&other.signs[..], &other.reverted),
        (&[Sign::Contains][..], &None)
    );
    Ok(())
}

#[test]
fn a_patch_that_conflicts_doesnt_stand_in_the_way_of_later_ones() -> Result<(), String> {
    let repo = fork("ledger-independent")?;
    let one = repo.commit("one", &[("a.txt", Some("1\n2\nOURS\n4\n5\n"))])?;
    let two = repo.commit("two", &[("b.txt", Some("c\n"))])?;
    let three = repo.commit("three", &[("b.txt", Some("d\n"))])?;
    upstream(&repo, "theirs", &[("a.txt", Some("1\n2\nTHEIRS\n4\n5\n"))])?;
    let report = check(repo.path(), &ledger(&[&one, &two, &three]))?;
    let applying: Vec<_> = report.entries.iter().map(|e| e.applying.clone()).collect();
    assert!(matches!(applying[0], Some(Applying::Conflicts(_))));
    assert_eq!(
        applying[1..],
        [Some(Applying::Clean), Some(Applying::AfterEarlier)]
    );
    Ok(())
}

#[test]
fn a_sign_taken_back_leaves_the_others() -> Result<(), String> {
    let repo = fork("ledger-relanded")?;
    let title = "Keep the lock while writing";
    let ours = repo.commit(title, &CHANGED)?;
    let ledger = ledger(&[&ours]);
    upstream(&repo, &format!("{title} (#12)"), &CHANGED)?;
    repo.git(&["checkout", "-q", "upstream"])?;
    repo.git(&["revert", "--no-edit", "HEAD"])?;
    repo.git(&["update-ref", "refs/remotes/upstream/main", "HEAD"])?;
    repo.git(&["checkout", "-q", "main"])?;
    let flags = |ledger: &Ledger| -> Result<Vec<Flag>, String> {
        let found = check(repo.path(), ledger)?.entries.remove(0);
        Ok(found.flags(Status::Carried))
    };
    assert!(!flags(&ledger)?.contains(&Flag::PossiblyUpstreamed));
    // Landed again in another way, it may be there; until that is taken back too.
    let other = [("a.txt", Some("1\nY\n3\n4\n5\n"))];
    upstream(&repo, &format!("{title} (#15)"), &other)?;
    assert!(flags(&ledger)?.contains(&Flag::PossiblyUpstreamed));
    repo.git(&["checkout", "-q", "upstream"])?;
    repo.git(&["revert", "--no-edit", "HEAD"])?;
    repo.git(&["update-ref", "refs/remotes/upstream/main", "HEAD"])?;
    repo.git(&["checkout", "-q", "main"])?;
    assert!(!flags(&ledger)?.contains(&Flag::PossiblyUpstreamed));
    Ok(())
}

#[test]
fn a_title_made_to_look_like_an_option_does_nothing() -> Result<(), String> {
    let repo = fork("ledger-forged")?;
    let title = |hash: &str| format!("Tidy\u{1e}{hash}\u{1f}Alice\u{1f}1\u{1f}Tidy");
    let ours = repo.commit(&title("--output=b.txt"), &CHANGED)?;
    // One that would have itself reverted for ever.
    let body = format!("{}\n\nThis reverts commit {ours}.", title(&ours));
    let back = repo.commit(&body, &[("a.txt", Some("1\n2\n3\n4\n5\n"))])?;
    let found = check(repo.path(), &ledger(&[&ours]))?.entries.remove(0);
    assert_eq!((&found.standing, &found.error), (&Standing::On, &None));
    assert_eq!(found.reverted.map(|c| c.hash), Some(back));
    let kept = std::fs::read_to_string(repo.path().join("b.txt")).map_err(|e| e.to_string())?;
    assert_eq!(kept, "b\n");
    Ok(())
}
