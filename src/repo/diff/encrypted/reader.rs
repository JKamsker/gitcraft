//! Read exactly the two Git sides, distinguishing absent files from read failures.

use std::path::Path;
use std::time::{Duration, Instant};

use crate::git::{self, Area, ChangedFile};
use crate::repo::DiffKey;

const MAX_BYTES: usize = 2 * 1024 * 1024;
type At = Option<(Option<String>, String)>;

pub(super) fn read_sides(repo: &Path, key: &DiffKey) -> Result<(String, String), String> {
    read_sides_active(repo, key, &|| true)
}
pub(super) fn read_sides_active(
    repo: &Path,
    key: &DiffKey,
    active: &dyn Fn() -> bool,
) -> Result<(String, String), String> {
    // In-process when it can be: the reads below start git processes.
    if let DiffKey::Commit { hash, path } = key
        && let Ok((old, new)) = crate::git::commit_file_sides(repo, hash, path)
    {
        return Ok((
            side_text(old.unwrap_or_default())?,
            side_text(new.unwrap_or_default())?,
        ));
    }
    let read = Read {
        active,
        repo,
        deadline: Instant::now() + Duration::from_secs(20),
    };
    let (old, new) = locations(&read, key)?;
    let sides = read_both(&read, [old, new])?;
    let [old, new] = sides.map(side_text);
    Ok((old?, new?))
}

struct Read<'a> {
    repo: &'a Path,
    active: &'a dyn Fn() -> bool,
    deadline: Instant,
}
impl Read<'_> {
    fn bytes(&self, args: &[&str], limit: usize) -> Result<Vec<u8>, String> {
        let remaining = self.deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(crate::i18n::text("repo-core-1758").to_owned());
        }
        let bytes = crate::git::file_comparison::raw_output(self.repo, args, self.active)?;
        if bytes.len() > limit {
            return Err(crate::i18n::text("repo-core-1759").into());
        }
        Ok(bytes)
    }
    fn text(&self, args: &[&str]) -> Result<String, String> {
        String::from_utf8(self.bytes(args, MAX_BYTES)?)
            .map_err(|_| crate::i18n::text("repo-core-1760").to_owned())
    }
    fn files(&self, from: &str, to: Option<&str>) -> Result<Vec<ChangedFile>, String> {
        let mut args = vec![
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "-M",
            "--name-status",
            "-z",
            "--end-of-options",
            from,
        ];
        args.extend(to);
        args.push("--");
        Ok(git::parse_name_status(&self.text(&args)?))
    }
    /// The first parent of commit `hash`, and the files it changed from there.
    fn commit(&self, hash: &str) -> Result<(Option<String>, Vec<ChangedFile>), String> {
        let out = self.text(&[
            // All files of a first commit are new, whatever the log is set to show.
            "-c",
            "log.showRoot=true",
            "show",
            "--no-show-signature",
            "--no-notes",
            // Not `-m`, which means whatever `log.diffMerges` is set to.
            "--diff-merges=first-parent",
            "-M",
            "--no-ext-diff",
            "--no-textconv",
            "--name-status",
            "-z",
            "--format=%P",
            "--end-of-options",
            hash,
            "--",
        ])?;
        let (parents, files) = out.split_once('\0').unwrap_or((&out, ""));
        let parent = parents.split_whitespace().next().map(str::to_owned);
        let files = files.strip_prefix('\n').unwrap_or(files);
        Ok((parent, git::parse_name_status(files)))
    }
}

fn locations(read: &Read<'_>, key: &DiffKey) -> Result<(At, At), String> {
    let at = |rev: Option<&str>, path: &str| Some((rev.map(str::to_owned), path.to_owned()));
    let changed = |files: Vec<ChangedFile>, path: &str, old: Option<&str>, new: Option<&str>| {
        let file = files
            .into_iter()
            .find(|f| f.path == path)
            .ok_or_else(|| crate::i18n::text("repo-core-1768").to_owned())?;
        let before = (file.status != 'A' && old.is_some())
            .then(|| at(old, file.old_path.as_deref().unwrap_or(path)))
            .flatten();
        let after = (file.status != 'D').then(|| at(new, path)).flatten();
        Ok((before, after))
    };
    match key {
        DiffKey::Remerge { .. } => Err(crate::i18n::text("repo-core-1769").to_owned()),
        DiffKey::Commit { hash, path } => {
            let (parent, files) = read.commit(hash)?;
            changed(files, path, parent.as_deref(), Some(hash))
        }
        DiffKey::Range { from, to, path } => changed(
            read.files(from, to.as_deref())?,
            path,
            Some(from),
            to.as_deref(),
        ),
        DiffKey::Work(file) => match file.area {
            Area::Staged => Ok((
                (file.code != 'A')
                    .then(|| at(Some("HEAD"), file.old_path.as_deref().unwrap_or(&file.path)))
                    .flatten(),
                (file.code != 'D')
                    .then(|| at(Some(""), &file.path))
                    .flatten(),
            )),
            Area::Unstaged => Ok((
                at(
                    Some(""),
                    if matches!(file.code, 'R' | 'C') {
                        file.old_path.as_deref().unwrap_or(&file.path)
                    } else {
                        &file.path
                    },
                ),
                (file.code != 'D').then(|| at(None, &file.path)).flatten(),
            )),
            Area::Untracked => Ok((None, at(None, &file.path))),
            Area::Conflicted => Err(crate::i18n::text("repo-core-1773").to_owned()),
        },
    }
}

/// The bytes of the two sides, empty for one that isn't there. Those Git has to read are read
/// by one of it.
fn read_both(read: &Read<'_>, sides: [At; 2]) -> Result<[Vec<u8>; 2], String> {
    let mut bytes = [Vec::new(), Vec::new()];
    let mut by_git = Vec::new();
    for (side, bytes) in sides.into_iter().zip(&mut bytes) {
        check_active(read)?;
        match side {
            None => {}
            Some((None, path)) => *bytes = working_file(read, &path)?,
            Some((Some(rev), path)) => {
                let object = if rev.is_empty() {
                    format!(":0:{path}")
                } else {
                    format!("{rev}:{path}")
                };
                match git::file_comparison::native_blob(read.repo, &object, MAX_BYTES) {
                    Some(Ok(native)) => *bytes = native,
                    Some(Err(())) => return Err(crate::i18n::text("repo-core-1777").to_owned()),
                    // It can't be asked for on a line: that ends at the break, and Git drops
                    // a carriage return before it (macOS has files named `Icon\r`).
                    None if object.contains(['\n', '\r']) => *bytes = object_by_git(read, &object)?,
                    None => by_git.push((object, bytes)),
                }
            }
        }
    }
    if !by_git.is_empty() {
        check_active(read)?;
        let (specs, bytes): (Vec<String>, Vec<&mut Vec<u8>>) = by_git.into_iter().unzip();
        let found = git::file_comparison::raw_blobs(read.repo, &specs, read.active)?;
        for (found, bytes) in found.into_iter().zip(bytes) {
            *bytes = found.ok_or_else(|| crate::i18n::text("repo-core-1776").to_owned())?;
        }
    }
    check_active(read)?;
    Ok(bytes)
}

fn working_file(read: &Read<'_>, path: &str) -> Result<Vec<u8>, String> {
    let version = crate::git::file_comparison::raw_working(read.repo, path, read.active)?;
    if version.warning.is_some()
        || !matches!(version.mode.as_deref(), None | Some("100644" | "100755"))
    {
        return Err(crate::i18n::text("repo-core-1778").into());
    }
    // Missing is distinct from a failed read. Only an actual missing side is empty.
    Ok(version.bytes)
}

/// Reject a private diff read once cancelled or past its deadline.
fn check_active(read: &Read<'_>) -> Result<(), String> {
    if !(read.active)() {
        return Err(crate::i18n::text("repo-core-3914").into());
    }
    if Instant::now() >= read.deadline {
        return Err(crate::i18n::text("repo-core-1758").into());
    }
    Ok(())
}

/// Read one immutable Git object with a size bound and CLI fallback.
fn object_by_git(read: &Read<'_>, object: &str) -> Result<Vec<u8>, String> {
    // Bind both reads to one immutable id, even if HEAD or the index moves.
    let blob = read.text(&["rev-parse", "--verify", "--end-of-options", object])?;
    let blob = blob.trim();
    let size = read.text(&["cat-file", "-s", "--", blob])?;
    if size
        .trim()
        .parse::<usize>()
        .map_err(|_| crate::i18n::text("repo-core-1776"))?
        > MAX_BYTES
    {
        return Err(crate::i18n::text("repo-core-1777").to_owned());
    }
    read.bytes(&["cat-file", "blob", blob], MAX_BYTES)
}

/// A side read, as text: refused when too large, binary or not UTF-8.
fn side_text(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.len() > MAX_BYTES {
        return Err(crate::i18n::text("repo-core-1777").to_owned());
    }
    if bytes.contains(&0) {
        return Err(crate::i18n::text("repo-core-1779").to_owned());
    }
    String::from_utf8(bytes).map_err(|_| crate::i18n::text("repo-core-1780").to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::{StatusFile, fixture::Repo};

    /// Construct a worktree diff key for staged or unstaged fixture paths.
    fn key(path: &str, area: Area, code: char, old: Option<&str>) -> DiffKey {
        DiffKey::Work(StatusFile {
            path: path.into(),
            area,
            code,
            old_path: old.map(str::to_owned),
        })
    }

    /// Check that both sides of staged and unstaged private diffs match Git.
    #[test]
    fn staged_and_unstaged_sides_match_private_git_reader() -> Result<(), String> {
        let repo = Repo::new("raw-work-sides")?;
        repo.commit("base", &[("space ü.cs", Some("old\r\n"))])?;
        std::fs::write(repo.path().join("space ü.cs"), "staged\r\n").map_err(|e| e.to_string())?;
        repo.git(&["add", "."])?;
        std::fs::write(repo.path().join("space ü.cs"), "working\n").map_err(|e| e.to_string())?;
        let read = Read {
            repo: repo.path(),
            active: &|| true,
            deadline: Instant::now() + Duration::from_secs(20),
        };
        for area in [Area::Staged, Area::Unstaged] {
            let k = key("space ü.cs", area, 'M', None);
            let (old, new) = locations(&read, &k)?;
            for side in [old, new] {
                let read_side = |side: At| {
                    let [only, _] = read_both(&read, [side, None])?;
                    side_text(only)
                };
                let expected = match &side {
                    Some((Some(rev), path)) => side_text(object_by_git(
                        &read,
                        &if rev.is_empty() {
                            format!(":0:{path}")
                        } else {
                            format!("{rev}:{path}")
                        },
                    )?)?,
                    _ => read_side(side.clone())?,
                };
                assert_eq!(read_side(side)?, expected);
            }
        }
        assert_eq!(
            read_sides(repo.path(), &key("space ü.cs", Area::Staged, 'M', None))?,
            ("old\r\n".into(), "staged\r\n".into())
        );
        repo.git(&["checkout", "--", "space ü.cs"])?;
        repo.git(&["mv", "space ü.cs", "renamed.cs"])?;
        assert_eq!(
            read_sides(
                repo.path(),
                &key("renamed.cs", Area::Staged, 'R', Some("space ü.cs"))
            )?,
            ("old\r\n".into(), "staged\r\n".into())
        );
        repo.git(&["reset", "--hard", "HEAD"])?;
        repo.git(&["rm", "space ü.cs"])?;
        assert_eq!(
            read_sides(repo.path(), &key("space ü.cs", Area::Staged, 'D', None))?,
            ("old\r\n".into(), "".into())
        );
        Ok(())
    }

    /// Check private-file probes respect byte limits and cancellation.
    #[test]
    fn bounded_probe_keeps_recognition_limits_and_cancellation() -> Result<(), String> {
        let repo = Repo::new("raw-probe-limits")?;
        let path = "secret.json";
        let k = key(path, Area::Staged, 'A', None);
        let ciphertext = r#"{"secret":"ENC[cipher]","sops":{"mac":"ENC[mac]","version":"3.9.0"}}"#;
        std::fs::write(repo.path().join(path), ciphertext).map_err(|e| e.to_string())?;
        repo.git(&["add", "."])?;
        assert_eq!(read_sides(repo.path(), &k)?, ("".into(), ciphertext.into()));
        assert_eq!(super::super::probe_checked(repo.path(), &k), Some(true));
        for bytes in [vec![0, 1], vec![0xff], vec![b'x'; MAX_BYTES + 1]] {
            std::fs::write(repo.path().join(path), bytes).map_err(|e| e.to_string())?;
            repo.git(&["add", "."])?;
            assert!(read_sides(repo.path(), &k).is_err());
            assert_eq!(super::super::probe_checked(repo.path(), &k), None);
        }
        let cancelled = Read {
            repo: repo.path(),
            active: &|| false,
            deadline: Instant::now() + Duration::from_secs(20),
        };
        assert!(read_both(&cancelled, [None, None]).is_err());
        let expired = Read {
            repo: repo.path(),
            active: &|| true,
            deadline: Instant::now() - Duration::from_secs(1),
        };
        assert!(read_both(&expired, [None, None]).is_err());
        Ok(())
    }

    /// Read-only parity/performance check against an explicitly selected real repository.
    #[test]
    #[ignore = "set GITCRAFT_PARITY_REPO to a repository with staged text files"]
    fn staged_probe_repository_parity_and_timing() -> Result<(), String> {
        let path =
            std::env::var_os("GITCRAFT_PARITY_REPO").ok_or("GITCRAFT_PARITY_REPO is required")?;
        let repo = Path::new(&path);
        let files = git::status(repo)?.staged;
        assert!(!files.is_empty());
        let mut native_time = Duration::ZERO;
        let mut git_time = Duration::ZERO;
        for (i, file) in files.iter().enumerate() {
            let k = DiffKey::Work(file.clone());
            let start = Instant::now();
            let actual = read_sides(repo, &k)?;
            native_time += start.elapsed();
            let read = Read {
                repo,
                active: &|| true,
                deadline: Instant::now() + Duration::from_secs(20),
            };
            let start = Instant::now();
            let (old, new) = locations(&read, &k)?;
            let legacy = |side: At| match side {
                Some((Some(rev), path)) => side_text(object_by_git(
                    &read,
                    &if rev.is_empty() {
                        format!(":0:{path}")
                    } else {
                        format!("{rev}:{path}")
                    },
                )?),
                side => side_text(read_both(&read, [side, None])?.concat()),
            };
            let expected = (legacy(old)?, legacy(new)?);
            git_time += start.elapsed();
            // Avoid including private file contents in test output on failure.
            assert!(actual == expected, "staged side mismatch at sample {i}");
            if (i + 1) % 16 == 0 {
                println!("verified {} staged files", i + 1);
            }
        }
        println!(
            "{} staged files: native probes {:.1} ms total / {:.2} ms mean; legacy Git probes {:.1} ms total / {:.2} ms mean",
            files.len(),
            native_time.as_secs_f64() * 1000.0,
            native_time.as_secs_f64() * 1000.0 / files.len() as f64,
            git_time.as_secs_f64() * 1000.0,
            git_time.as_secs_f64() * 1000.0 / files.len() as f64,
        );
        let mut source: Vec<_> = files.iter().filter(|f| f.path.ends_with(".cs")).collect();
        source.sort_by_key(|f| {
            std::cmp::Reverse(
                std::fs::metadata(repo.join(&f.path))
                    .map(|m| m.len())
                    .unwrap_or(0),
            )
        });
        for (i, file) in source.into_iter().take(3).enumerate() {
            let start = Instant::now();
            let data = crate::repo::diff::load(
                repo,
                &DiffKey::Work(file.clone()),
                git::DiffOptions::default(),
                true,
            )?;
            println!(
                "large C# sample {i}: prepared {} diff lines in {:.1} ms",
                data.lines.len(),
                start.elapsed().as_secs_f64() * 1000.0
            );
        }
        Ok(())
    }

    /// What Git lists and reads for a commit when it isn't read in-process.
    #[test]
    fn a_merge_and_an_odd_name_are_read_by_git_whatever_the_log_is_set_to() -> Result<(), String> {
        let repo = Repo::new("raw-commit-sides")?;
        let root = repo.commit("base", &[("kept", Some("kept\n")), ("Icon", Some("old\n"))])?;
        repo.git(&["checkout", "-q", "-b", "side"])?;
        // As macOS names a folder's icon; Windows allows no such name.
        let odd = if cfg!(windows) { "Icon ü" } else { "Icon\r" };
        repo.git(&["mv", "Icon", odd])?;
        let side = repo.commit("side", &[("added", Some("added\n"))])?;
        repo.git(&["checkout", "-q", "-"])?;
        let first = repo.commit("main", &[("kept", Some("changed\n"))])?;
        repo.git(&["merge", "-q", "--no-ff", "-m", "merge", &side])?;
        let merge = repo.git(&["rev-parse", "HEAD"])?.trim().to_owned();
        // A shallow repository is left to Git.
        std::fs::write(repo.path().join(".git/shallow"), format!("{root}\n"))
            .map_err(|e| e.to_string())?;
        let read = Read {
            repo: repo.path(),
            active: &|| true,
            deadline: Instant::now() + Duration::from_secs(60),
        };
        for format in ["first-parent", "off", "combined", "remerge"] {
            repo.git(&["config", "log.diffMerges", format])?;
            let (parent, mut files) = read.commit(&merge)?;
            assert_eq!(parent.as_deref(), Some(first.as_str()), "{format}");
            files.sort_by(|a, b| a.path.cmp(&b.path));
            let files: Vec<_> = files.iter().map(|f| (f.status, f.path.as_str())).collect();
            assert_eq!(files, [('R', odd), ('A', "added")], "{format}");
            let sides = [(&first, "Icon"), (&merge, odd)]
                .map(|(rev, path)| Some((Some(rev.clone()), path.to_owned())));
            assert_eq!(read_both(&read, sides)?, [b"old\n", b"old\n"], "{format}");
        }
        let (parent, files) = read.commit(&root)?;
        assert_eq!((parent, files.len()), (None, 2));
        Ok(())
    }
}
