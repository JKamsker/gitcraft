//! Deleting build output in real worktrees, on folders laid out as Cargo lays them out.

use std::path::{Path, PathBuf};

use super::super::Blocker;
use super::super::tests::{Fixture, write};
use super::{Outcome, Plan, delete, inspect};

const TAG: &[u8] = b"Signature: 8a477f597d28d172789f06886806bc55\n\
# This file is a cache directory tag created by cargo.\n";
const HASH: &str = "0123456789abcdef";

/// A worktree with an unmerged branch that ignores `target`, and a debug build in it.
fn built(f: &Fixture) -> Result<PathBuf, String> {
    let wt = f.open_worktree("topic")?;
    write(&wt, ".gitignore", b"/target\n")?;
    write(&wt, "target/CACHEDIR.TAG", TAG)?;
    profile(&wt, "target/debug")?;
    Ok(wt)
}

fn profile(wt: &Path, at: &str) -> Result<(), String> {
    for (file, bytes) in [
        (".cargo-lock".to_owned(), &b""[..]),
        (format!("deps/libdep-{HASH}.rlib"), b"library"),
        (format!("deps/app-{HASH}"), b"binary!!"),
        (format!("build/dep-{HASH}/out/generated.rs"), b"made"),
        (format!(".fingerprint/app-{HASH}/bin-app"), b"mark"),
        ("incremental/app-1vyq0xk2ab3cd/s-x/query.bin".into(), b"inc"),
        ("app.d".into(), b"deps"),
    ] {
        write(wt, &format!("{at}/{file}"), bytes)?;
    }
    Ok(())
}

fn look(f: &Fixture, wt: &Path) -> Result<Plan, String> {
    inspect(f.repo.path(), wt, None)
}

/// The plan's entries, relative to the worktree.
fn planned(wt: &Path, plan: &Plan) -> Result<Vec<String>, String> {
    let root = wt.canonicalize().map_err(|e| e.to_string())?;
    let mut all = Vec::new();
    for scope in &plan.scopes {
        for name in &scope.names {
            let path = scope.folder.join(name);
            let rel = path.strip_prefix(&root).map_err(|e| e.to_string())?;
            all.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    all.sort();
    Ok(all)
}

#[test]
fn only_what_cargo_made_goes_and_the_work_stays() -> Result<(), String> {
    let f = Fixture::new("build deletes")?;
    let wt = built(&f)?;
    profile(&wt, "target/x86_64-unknown-linux-gnu/release")?;
    // Unfinished work, and files of someone's own among the build output.
    write(&wt, "topic.txt", b"edited, not committed\n")?;
    write(&wt, "new.txt", b"untracked\n")?;
    write(&wt, "target/notes.txt", b"mine\n")?;
    write(&wt, "target/debug/app.sqlite", b"data\n")?;
    write(&wt, "target/debug/deps/.env", b"SECRET=1\n")?;
    write(&wt, "target/doc/app/index.html", b"doc\n")?;
    let plan = look(&f, &wt)?;
    assert_eq!(plan.blockers, []);
    let names = planned(&wt, &plan)?;
    assert_eq!(names.len(), 10, "{names:?}");
    assert!(names.contains(&format!("target/debug/deps/app-{HASH}")));
    assert!(names.contains(&format!(
        "target/x86_64-unknown-linux-gnu/release/build/dep-{HASH}"
    )));
    let kept: Vec<String> = (plan.kept.iter())
        .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
        .collect();
    for name in ["notes.txt", "app.sqlite", ".env", "doc", "app.d"] {
        assert!(kept.iter().any(|k| k == name), "{name} not in {kept:?}");
    }
    let outcome = delete(f.repo.path(), &wt, None, &plan)?;
    let Outcome::Deleted { freed, failed } = outcome else {
        return Err(format!("not deleted: {outcome:?}"));
    };
    assert_eq!(failed, []);
    assert_eq!((freed.files, freed.bytes), (10, 2 * 26));
    for name in names {
        assert!(!wt.join(&name).exists(), "{name} is still there");
    }
    for file in [
        "topic.txt",
        "new.txt",
        "target/notes.txt",
        "target/debug/app.sqlite",
        "target/debug/deps/.env",
        "target/doc/app/index.html",
        "target/debug/.cargo-lock",
    ] {
        assert!(wt.join(file).is_file(), "{file} is gone");
    }
    assert_eq!(look(&f, &wt)?.blockers, [Blocker::NoBuildOutput]);
    Ok(())
}

#[test]
fn a_build_since_the_preview_or_under_way_deletes_nothing() -> Result<(), String> {
    let f = Fixture::new("build changed")?;
    let wt = built(&f)?;
    let plan = look(&f, &wt)?;
    write(&wt, &format!("target/debug/deps/new-{HASH}.o"), b"object")?;
    assert_eq!(
        delete(f.repo.path(), &wt, None, &plan)?,
        Outcome::Changed,
        "a new file"
    );
    let plan = look(&f, &wt)?;
    write(
        &wt,
        &format!("target/debug/deps/app-{HASH}"),
        b"rebuilt, longer",
    )?;
    assert_eq!(delete(f.repo.path(), &wt, None, &plan)?, Outcome::Changed);

    let plan = look(&f, &wt)?;
    let lock = std::fs::File::options()
        .read(true)
        .write(true)
        .open(wt.join("target/debug/.cargo-lock"))
        .map_err(|e| e.to_string())?;
    lock.try_lock().map_err(|e| e.to_string())?;
    assert_eq!(look(&f, &wt)?.blockers, [Blocker::Building]);
    assert_eq!(
        delete(f.repo.path(), &wt, None, &plan)?,
        Outcome::Kept(vec![Blocker::Building])
    );
    lock.unlock().map_err(|e| e.to_string())?;
    let in_use = Some("a terminal");
    assert_eq!(
        delete(f.repo.path(), &wt, in_use, &plan)?,
        Outcome::Kept(vec![Blocker::InUse("a terminal".into())])
    );
    assert!(wt.join(format!("target/debug/deps/app-{HASH}")).exists());
    Ok(())
}

#[test]
fn folders_that_are_not_ignored_cargo_output_are_refused() -> Result<(), String> {
    let f = Fixture::new("build refused")?;
    let wt = built(&f)?;
    let main = f.repo.path();
    // The main worktree, and one git doesn't know.
    assert!(look(&f, main)?.blockers.contains(&Blocker::Primary));
    assert_eq!(look(&f, &f.scratch)?.blockers, [Blocker::Missing]);
    // Not ignored: git would add it.
    write(&wt, ".gitignore", b"/other\n")?;
    assert_eq!(look(&f, &wt)?.blockers, [Blocker::BuildNotIgnored(8)]);
    // Ignored, with a file of it tracked all the same.
    write(&wt, ".gitignore", b"/target\n")?;
    f.git(&wt, &["add", "-f", "target/debug/app.d"])?;
    assert_eq!(look(&f, &wt)?.blockers, [Blocker::BuildNotIgnored(1)]);
    f.git(&wt, &["rm", "-q", "--cached", "target/debug/app.d"])?;
    assert_eq!(look(&f, &wt)?.blockers, []);
    // Another tool's `target`.
    write(&wt, "target/CACHEDIR.TAG", b"something else\n")?;
    assert_eq!(look(&f, &wt)?.blockers, [Blocker::NoBuildOutput]);
    Ok(())
}

#[test]
fn looking_holds_no_lock_that_a_build_would_wait_for() -> Result<(), String> {
    let f = Fixture::new("build looked at")?;
    let wt = built(&f)?;
    let (plan, _held) = super::read(f.repo.path(), &wt, None, false)?;
    assert_eq!(plan.blockers, []);
    assert_eq!(look(&f, &wt)?.blockers, []);
    let (plan, held) = super::read(f.repo.path(), &wt, None, true)?;
    assert_eq!(plan.blockers, []);
    assert_eq!(look(&f, &wt)?.blockers, [Blocker::Building]);
    drop(held);
    Ok(())
}

#[test]
fn a_bare_repository_of_a_build_script_is_left_alone() -> Result<(), String> {
    let f = Fixture::new("build bare")?;
    let wt = built(&f)?;
    let made = format!("target/debug/build/dep-{HASH}");
    let bare = format!("{made}/out/cache.git");
    f.git(&wt, &["init", "-q", "--bare", &bare])?;
    let plan = look(&f, &wt)?;
    assert!(!planned(&wt, &plan)?.contains(&made));
    delete(f.repo.path(), &wt, None, &plan)?;
    assert!(wt.join(bare).join("HEAD").is_file());
    Ok(())
}

#[test]
fn a_repository_cloned_by_a_build_script_is_left_alone() -> Result<(), String> {
    let f = Fixture::new("build clone")?;
    let wt = built(&f)?;
    let clone = format!("target/debug/build/vendored-{HASH}");
    write(&wt, &format!("{clone}/out/src/.git/HEAD"), b"ref: x\n")?;
    let plan = look(&f, &wt)?;
    assert!(plan.kept.iter().any(|p| p.ends_with(&clone)));
    assert!(matches!(
        delete(f.repo.path(), &wt, None, &plan)?,
        Outcome::Deleted { .. }
    ));
    assert!(wt.join(&clone).join("out/src/.git/HEAD").is_file());
    Ok(())
}

#[cfg(unix)]
#[test]
fn links_are_never_followed_and_hard_links_counted_once() -> Result<(), String> {
    use std::os::unix::fs::symlink;
    let f = Fixture::new("build links")?;
    let wt = built(&f)?;
    let text = |e: std::io::Error| e.to_string();
    let outside = f.scratch.join("precious");
    write(&outside, "file.txt", b"keep\n")?;
    // A link in a build script's folder, and one named as Cargo names files.
    symlink(
        &outside,
        wt.join(format!("target/debug/build/dep-{HASH}/out/link")),
    )
    .map_err(text)?;
    symlink(&outside, wt.join(format!("target/debug/deps/link-{HASH}"))).map_err(text)?;
    // The finished binary is a link to the one in `deps`; another copy is linked from outside.
    let binary = wt.join(format!("target/debug/deps/app-{HASH}"));
    std::fs::hard_link(&binary, wt.join("target/debug/app")).map_err(text)?;
    let library = wt.join(format!("target/debug/deps/libdep-{HASH}.rlib"));
    std::fs::hard_link(&library, f.scratch.join("library")).map_err(text)?;
    let plan = look(&f, &wt)?;
    assert!(planned(&wt, &plan)?.contains(&"target/debug/app".to_owned()));
    let outcome = delete(f.repo.path(), &wt, None, &plan)?;
    let Outcome::Deleted { freed, failed } = outcome else {
        return Err(format!("not deleted: {outcome:?}"));
    };
    assert_eq!(failed, []);
    // The binary once; the library, still linked from outside, not at all.
    let link = std::fs::symlink_metadata(f.scratch.join("library")).map_err(text)?;
    assert_eq!(link.len(), 7);
    assert!(freed.bytes >= 8 + 4 + 4 + 3 && plan.size == freed);
    assert!(!wt.join("target/debug/app").exists());
    assert!(outside.join("file.txt").is_file());
    assert!(
        wt.join(format!("target/debug/deps/link-{HASH}"))
            .is_symlink()
    );

    // A `target` that is itself a link is not looked into.
    let elsewhere = f.scratch.join("elsewhere");
    std::fs::rename(wt.join("target"), &elsewhere).map_err(text)?;
    symlink(&elsewhere, wt.join("target")).map_err(text)?;
    assert_eq!(look(&f, &wt)?.blockers, [Blocker::NoBuildOutput]);
    Ok(())
}
