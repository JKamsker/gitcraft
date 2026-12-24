//! A simulated power cut on a real filesystem, with real Git. `ci/power_cut.py` runs these two
//! (they are ignored otherwise): [`cut`] puts a merge aside, brings it back or drops it in a
//! repository on a disk image mounted through a loop device, and copies the image at the
//! first and last of each kind of boundary. A copy holds what the kernel had sent to the disk
//! by then and nothing else: what was written but never flushed is missing or empty in it, as
//! after a power cut (on a disk that keeps what it was sent). The script mounts each copy
//! where the image was, and [`restart`] recovers from it.
//!
//! The base commits are synced, and the worktree's files, index and merge state flushed one by
//! one; what Git wrote for the merge (what was staged) isn't, as Git leaves it.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// The script's folder: `disk.img`, mounted on `disk/` (the temp folder of this process).
const WORK: &str = "GITCRAFT_POWER_CUT";
const FILES: [&str; 5] = ["a.txt", "b.txt", "new.txt", "notes.txt", "untracked.txt"];
/// Of the Git directory.
const STATE: [&str; 4] = ["index", "MERGE_HEAD", "MERGE_MSG", "MERGE_AUTOSTASH"];
/// The boundaries passed when the power went, one a line.
const PASSED: &str = "GITCRAFT_POWER_CUT_PASSED";

/// What must come back, and what was going on: kept off the disk that loses power.
#[derive(Serialize, Deserialize)]
struct Expected {
    repo: PathBuf,
    action: String,
    files: BTreeMap<String, Vec<u8>>,
    state: BTreeMap<String, Vec<u8>>,
    parked: Option<Parked>,
}

fn work() -> Result<PathBuf, String> {
    std::env::var_os(WORK)
        .map(PathBuf::from)
        .ok_or_else(|| format!("{WORK} isn't set: run ci/power_cut.py"))
}

fn bytes_of(dir: &Path, names: &[&str]) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let read = |name: &&str| {
        let bytes = std::fs::read(dir.join(name)).map_err(|e| format!("{name}: {e}"))?;
        Ok(((*name).to_owned(), bytes))
    };
    names.iter().map(read).collect()
}

/// `label` without what changes from run to run or file to file.
fn kind(label: &str) -> &str {
    let words = label.split(' ').take(2).collect::<Vec<_>>().join(" ");
    label.get(..words.len()).unwrap_or(label)
}

/// Whether the step before the boundary `label` can have changed the disk: a read of Git's
/// can't, so a cut after it is the one before it again.
fn writes(label: &str) -> bool {
    label.strip_prefix("git:").is_none_or(|command| {
        [
            "update-ref",
            "config branch.",
            "reset",
            "checkout",
            "read-tree",
        ]
        .iter()
        .any(|w| command.starts_with(w))
    })
}

fn sync(args: &[&Path]) -> Result<(), String> {
    let done = std::process::Command::new("sync").args(args).status();
    match done {
        Ok(status) if status.success() => Ok(()),
        other => Err(format!("sync: {other:?}")),
    }
}

/// `mid_merge`, the merge itself not flushed by Git.
fn unflushed_merge() -> Result<Repo, String> {
    let repo = mid_merge("power-cut")?;
    // Everything so far is on the disk; the merge is then made again, after it.
    repo.git(&["merge", "--abort"]).ok();
    repo.git(&["reset", "-q", "--hard"])?;
    repo.commit("other", &[("other.txt", Some("other\n"))])?;
    repo.git(&["branch", "-f", "other"])?;
    repo.git(&["repack", "-adq"])?;
    repo.git(&["prune", "--expire=now"])?;
    sync(&[])?;
    write(
        repo.path(),
        "notes.txt",
        "notes, changed before the merge\n",
    )?;
    let merge = ["merge", "-q", "--autostash", "side"];
    assert!(repo.git(&merge).is_err(), "it conflicts");
    // Saved unchanged: the reset writes it again.
    write(repo.path(), "other.txt", "other\n")?;
    write(repo.path(), "b.txt", "b by hand, after the sync\n")?;
    repo.git(&["add", "b.txt"])?;
    write(repo.path(), "notes.txt", "notes, changed meanwhile\n")?;
    write(repo.path(), "untracked.txt", "mine\n")?;
    let gd = repo.path().join(".git");
    let files = FILES.iter().map(|f| repo.path().join(f));
    let all: Vec<PathBuf> = files.chain(STATE.iter().map(|f| gd.join(f))).collect();
    let mut paths: Vec<&Path> = all.iter().map(PathBuf::as_path).collect();
    paths.extend([repo.path(), &gd]);
    sync(&paths)?;
    Ok(repo)
}

fn act(action: &str, repo: &Path, parked: Option<&Parked>) -> Result<(), String> {
    match (action, parked) {
        ("park", _) => park(repo, "cut", &["a.txt".to_owned()]).map(drop),
        ("restore", Some(p)) => bring_back(repo, p),
        ("drop", Some(p)) => drop_to_branch(repo, p).map(drop),
        _ => Err(format!("unknown action {action}")),
    }
}

/// A fresh merge, put aside already unless `action` does that.
fn prepared(action: &str) -> Result<(Repo, Expected), String> {
    let repo = unflushed_merge()?;
    let mut expected = Expected {
        repo: repo.path().to_owned(),
        action: action.to_owned(),
        files: bytes_of(repo.path(), &FILES)?,
        state: bytes_of(&repo.path().join(".git"), &STATE)?,
        parked: None,
    };
    if action != "park" {
        expected.parked = Some(park(repo.path(), "cut", &["a.txt".to_owned()])?);
    }
    if action == "restore" {
        // Bringing it back checks its branch out: Git writes `HEAD`.
        repo.git(&["checkout", "-q", "other"])?;
        sync(&[])?;
    }
    Ok((repo, expected))
}

#[test]
#[ignore = "needs a disk image of its own: run ci/power_cut.py"]
fn cut() -> Result<(), String> {
    let work = work()?;
    for action in ["park", "restore", "drop"] {
        // Once to see which boundaries there are, then again to cut at them.
        let (repo, expected) = prepared(action)?;
        traced(None);
        act(action, repo.path(), expected.parked.as_ref())?;
        let labels = effects::TRACE.with(|t| t.borrow().0.clone());
        drop(repo);
        let mut wanted = BTreeSet::new();
        for (n, label) in labels.iter().enumerate() {
            if !writes(label) {
                continue;
            }
            let same = |l: &&String| kind(l) == kind(label);
            let first = !labels[..n].iter().any(|l| same(&l));
            if first || !labels[n + 1..].iter().any(|l| same(&l)) {
                wanted.insert(n + 1);
            }
        }
        let (repo, expected) = prepared(action)?;
        let text = serde_json::to_vec(&expected).map_err(|e| e.to_string())?;
        std::fs::write(work.join(format!("{action}.json")), text).map_err(|e| e.to_string())?;
        let mut n = 0;
        let mut passed = String::new();
        let to = work.clone();
        effects::HOOK.with(|h| {
            *h.borrow_mut() = Some(Box::new(move |label| {
                n += 1;
                passed += &format!("{label}\n");
                if wanted.contains(&n) {
                    let name = format!("{action}-{n:03}");
                    let image = to.join(name.clone() + ".img");
                    let copied = std::process::Command::new("cp")
                        .args([
                            "--sparse=always".as_ref(),
                            to.join("disk.img").as_path(),
                            &image,
                        ])
                        .status()
                        .is_ok_and(|s| s.success())
                        && std::fs::write(to.join(name + ".passed"), &passed).is_ok();
                    assert!(copied, "no copy at {label}");
                }
            }));
        });
        let done = act(action, repo.path(), expected.parked.as_ref());
        effects::HOOK.with(|h| *h.borrow_mut() = None);
        done?;
    }
    Ok(())
}

fn traced(stop: Option<usize>) {
    effects::TRACE.with(|t| *t.borrow_mut() = (Vec::new(), stop));
}

/// Every byte of what `expected` holds, in the worktree or else in the archive at `dir`.
fn whole(expected: &Expected, dir: Option<&Path>) -> Result<(), String> {
    let gd = expected.repo.join(".git");
    let (files, state) = match dir {
        Some(dir) => (dir.join("raw"), dir.to_owned()),
        None => (expected.repo.clone(), gd),
    };
    for (base, kept) in [(files, &expected.files), (state, &expected.state)] {
        for (name, bytes) in kept {
            // Not Git's: never touched, so never in the archive.
            let base = if name == "untracked.txt" {
                &expected.repo
            } else {
                &base
            };
            let found = std::fs::read(base.join(name)).map_err(|e| format!("{name}: {e}"))?;
            if &found != bytes {
                return Err(format!("{name} in {} differs", base.display()));
            }
        }
    }
    Ok(())
}

/// Each version of the conflicted files the index kept in `dir` names, and Git's own merge.
fn versions(repo: &Path, dir: &Path) -> Result<(), String> {
    let index = dir.join("index");
    let index = index.to_str().ok_or("not Unicode")?;
    let listed = crate::git::run_with_index(repo, index, &["ls-files", "-u"])?;
    let ids: Vec<_> = listed.lines().filter_map(|l| l.split(' ').nth(1)).collect();
    assert!(ids.len() >= 3, "{listed}");
    for id in ids {
        run(repo, &["cat-file", "blob", id])?;
    }
    let tree = std::fs::read_to_string(dir.join("AUTO_MERGE")).map_err(|e| e.to_string())?;
    run(
        repo,
        &["cat-file", "blob", &format!("{}:a.txt", tree.trim())],
    )
    .map(|_| ())
}

/// Where in `passed` the first boundary starting with `label` after `from` is.
fn at(passed: &[&str], from: usize, label: &str) -> Option<usize> {
    let rest = passed.get(from..)?;
    rest.iter()
        .position(|l| l.starts_with(label))
        .map(|n| from + n + 1)
}

/// What each boundary passed promises is there before anything looks at the archive: listing
/// would pin a lost ref again, and a drop make its branch again.
fn promised(expected: &Expected, passed: &[&str]) -> Result<(), String> {
    let repo = expected.repo.as_path();
    let there = |reference: &str| -> Result<(), String> {
        let id = run(repo, &["rev-parse", "--verify", reference])
            .map_err(|e| format!("{reference} is lost: {e}"))?;
        if let Some(parked) = &expected.parked {
            assert_eq!(id.trim(), parked.snapshot, "{reference}");
        }
        pins::intact(repo, id.trim())
    };
    let original = "refs/gitcraft/parked/cut";
    let recovery = "refs/gitcraft/parked-recovery/cut";
    let pinned = at(passed, 0, "snapshot-pinned");
    let deleting = at(passed, 0, &format!("git:update-ref -d {original}"));
    if deleting.is_none() && (expected.action != "park" || pinned.is_some()) {
        there(original)?;
    }
    if let Some(from) = deleting
        && at(passed, from, &format!("entries-synced:{original}")).is_some()
    {
        assert!(there(original).is_err(), "a deleted ref is back");
    }
    match (expected.action.as_str(), pinned) {
        ("restore", Some(_)) => there(recovery)?,
        ("drop", Some(from)) => {
            there("refs/heads/parked/merge-cut")?;
            let described = "branch.parked/merge-cut.description";
            run(repo, &["config", "--get", described])?;
            if at(passed, from, "snapshot-pinned").is_some() {
                there(recovery)?;
            }
        }
        _ => {}
    }
    if at(passed, 0, "cleared-worktree-synced").is_some() || expected.action != "park" {
        let stash = trimmed(run(repo, &["rev-parse", "--verify", "refs/stash"])?);
        let set_aside = expected.state.get("MERGE_AUTOSTASH").ok_or("no stash")?;
        assert_eq!(stash, String::from_utf8_lossy(set_aside).trim());
        pins::intact(repo, &stash)?;
    }
    Ok(())
}

/// The power is back on. `GITCRAFT_POWER_CUT` names the action's JSON here.
#[test]
#[ignore = "needs a disk image of its own: run ci/power_cut.py"]
fn restart() -> Result<(), String> {
    let expected: Expected =
        serde_json::from_slice(&std::fs::read(work()?).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    let repo = expected.repo.as_path();
    // A machine takes a while to come back.
    for refs in [
        "gitcraft/parked",
        "gitcraft/parked-recovery",
        "heads/parked",
    ] {
        let Ok(entries) = std::fs::read_dir(repo.join(".git/refs").join(refs)) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.path().extension().is_some_and(|e| e == "lock") {
                super::snapshot_pins::age(&entry.path())?;
            }
        }
    }
    let passed = std::env::var_os(PASSED).ok_or("no boundaries passed")?;
    let passed = std::fs::read_to_string(passed).map_err(|e| e.to_string())?;
    let passed: Vec<&str> = passed.lines().collect();
    promised(&expected, &passed)?;
    // Git flushes neither the worktree it writes nor its index: cut before that is made up for,
    // what it was in the middle of is for the user to look at. The archive has all of it.
    let (writing, flushed) = match expected.action.as_str() {
        "park" => ("archive-manifest-written", "cleared-worktree-synced"),
        _ => ("phase:Restoring", "live-restore-synced"),
    };
    let midway = at(&passed, 0, writing).is_some() && at(&passed, 0, flushed).is_none();
    let (listed, incomplete) = list_all(repo)?;
    let Some(parked) = listed.first().cloned() else {
        // Before the archive was whole: the worktree was never touched.
        assert_eq!(expected.action, "park", "a finished archive is lost");
        whole(&expected, None)?;
        for (id, _) in &incomplete {
            forget(repo, id)?;
        }
        assert_eq!(list_all(repo)?, (Vec::new(), Vec::new()));
        println!("outcome: worktree untouched, nothing listed");
        return Ok(());
    };
    assert_eq!(listed.len(), 1);
    assert!(expected.parked.as_ref().is_none_or(|p| *p == parked));
    whole(&expected, Some(&discovery::locate(repo, &parked.id)?))?;
    pins::intact(repo, &parked.snapshot)?;
    let dir = discovery::locate(repo, &parked.id)?;
    let stash = std::fs::read_to_string(dir.join("MERGE_AUTOSTASH")).map_err(|e| e.to_string())?;
    pins::intact(repo, stash.trim())?;
    versions(repo, &dir)?;
    let outcome = match bring_back(repo, &parked) {
        Ok(()) => {
            whole(&expected, None)?;
            "brought back whole".to_owned()
        }
        Err(e) if !midway => return Err(format!("not brought back: {e}")),
        Err(e) => format!("bring back refused: {}", e.get(..60).unwrap_or(&e)),
    };
    whole(&expected, Some(&discovery::locate(repo, &parked.id)?))?;
    let branch = drop_to_branch(repo, &parked)?;
    for (name, bytes) in &expected.files {
        if name != "untracked.txt" {
            let kept = git::run_bytes(Some(repo), &["show", &format!("{branch}:{name}")])?;
            assert_eq!(&kept, bytes, "{name} on {branch}");
        }
    }
    let described = format!("branch.{branch}.description");
    let description = git::run(Some(repo), &["config", "--get", &described])?;
    assert!(description.contains("parked-recovery"), "{description}");
    assert_eq!(list_all(repo)?, (vec![parked], Vec::new()));
    println!("outcome: {outcome}; dropped to a branch");
    Ok(())
}
