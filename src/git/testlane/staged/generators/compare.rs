//! What the generators wrote, taken into the snapshot's own index as `git add` would (line
//! endings, ignored files, modes) and compared with the staged tree. A file whose bytes are
//! still the staged ones is left out: converting it anew could make another file of it.

use super::super::preflight;
use super::definitions::within;
use crate::git::{self, LITERAL_PATHS};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// More changed files than this are not a stale output but a wrong `outputs`.
const MAX_FILES: usize = 5000;
/// When the staged outputs were last written, as `make` and the like are told: before any
/// source (1980-01-02, which archives can hold too).
const LONG_AGO: Duration = Duration::from_secs(315_619_200);

/// A generated file that differs from the staged one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GeneratedFile {
    pub path: String,
    /// `A` for one that isn't staged, `D` for one the generator removed, else `M` or `T`.
    pub change: char,
}

pub(super) struct Outputs {
    root: PathBuf,
    staged: String,
    /// The snapshot's Git folder, found before any generator ran: one that removes the
    /// snapshot's `.git` must not have Git take another repository around it for its own.
    git_dir: String,
    worktree: String,
    /// What the snapshot's `.git` file says.
    link: Vec<u8>,
}

impl Outputs {
    pub fn new(root: &Path, staged: &str) -> Result<Self, String> {
        let git_dir = git::run(Some(root), &["rev-parse", "--absolute-git-dir"])?;
        Ok(Self {
            root: root.to_owned(),
            staged: staged.to_owned(),
            git_dir: git_dir.trim().to_owned(),
            worktree: git::bundle_git_path(root)?,
            link: std::fs::read(root.join(".git")).map_err(|e| e.to_string())?,
        })
    }

    /// Puts the snapshot's `.git` file back if a generator removed or replaced it: without it
    /// Git refuses to remove the snapshot.
    pub fn relink(&self) {
        let file = self.root.join(".git");
        let Ok(meta) = std::fs::symlink_metadata(&file) else {
            let _ = std::fs::write(&file, &self.link);
            return;
        };
        if meta.is_file() && std::fs::read(&file).is_ok_and(|now| now == self.link) {
            return;
        }
        let _ = if meta.is_dir() {
            std::fs::remove_dir_all(&file)
        } else {
            std::fs::remove_file(&file)
        };
        let _ = std::fs::write(&file, &self.link);
    }

    fn git(&self, args: &[&str]) -> Result<String, String> {
        self.git_input(args, None)
    }

    fn git_input(&self, args: &[&str], input: Option<&[u8]>) -> Result<String, String> {
        let git_dir = format!("--git-dir={}", self.git_dir);
        let worktree = format!("--work-tree={}", self.worktree);
        let mut all = vec![
            git_dir.as_str(),
            &worktree,
            LITERAL_PATHS,
            "-c",
            "core.safecrlf=false",
        ];
        all.extend(args);
        let ended = git::run_captured(&self.root, &all, input)?;
        match ended.code {
            Some(0) => Ok(ended.stdout),
            code => Err(match ended.stderr.trim() {
                "" => format!("git {}: {code:?}", args.first().unwrap_or(&"")),
                error => error.to_owned(),
            }),
        }
    }

    /// The staged tree with everything taken so far.
    pub fn tree(&self) -> Result<String, String> {
        Ok(self.git(&["write-tree"])?.trim().to_owned())
    }

    /// Makes the staged `outputs` and their folders older than everything else, as the order
    /// they were written in says nothing: a generator that goes by time would leave stale ones
    /// as they are.
    pub fn age(&self, outputs: &[String]) -> Result<(), String> {
        let files = self.staged(outputs)?;
        let mut paths = BTreeSet::new();
        for file in &files {
            paths.insert(file.path.as_str());
            let folders = file.path.match_indices('/').map(|(at, _)| &file.path[..at]);
            paths.extend(folders.filter(|f| outputs.iter().any(|output| within(f, output))));
        }
        let long_ago = SystemTime::UNIX_EPOCH + LONG_AGO;
        for path in paths {
            open_times(&self.root.join(path))
                .and_then(|opened| opened.set_modified(long_ago))
                .map_err(|e| format!("{path}: {e}"))?;
        }
        Ok(())
    }

    /// Puts the staged `outputs` back after a generator that failed, so that the next one
    /// doesn't read what is left of them.
    pub fn restore(&self, outputs: &[String]) -> Result<(), String> {
        for output in outputs {
            let mut path = self.root.clone();
            for name in output.split('/') {
                path.push(name);
                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    break;
                };
                // Anything in the way of the output, too: a link would lead out of here.
                let removed = if path == self.root.join(output) && meta.is_dir() {
                    std::fs::remove_dir_all(&path)
                } else if meta.is_dir() {
                    continue;
                } else {
                    std::fs::remove_file(&path)
                };
                removed.map_err(|e| format!("{output}: {e}"))?;
                break;
            }
        }
        preflight::rewrite(&self.root, &self.staged, |path| {
            outputs.iter().any(|output| within(path, output))
        })?;
        self.age(outputs)
    }

    fn staged(&self, outputs: &[String]) -> Result<Vec<Staged>, String> {
        let listed = self.list(&["ls-files", "--stage", "-z"], outputs)?;
        let rows = listed.iter().map(|row| {
            let (entry, path) = row.split_once('\t')?;
            let mut entry = entry.split(' ');
            Some(Staged {
                program: entry.next()? == "100755",
                blob: entry.next()?.to_owned(),
                path: path.to_owned(),
            })
        });
        rows.collect::<Option<_>>()
            .ok_or_else(|| crate::i18n::text("staged-paths").into())
    }

    fn list(&self, args: &[&str], outputs: &[String]) -> Result<Vec<String>, String> {
        let mut args = args.to_vec();
        args.push("--");
        args.extend(outputs.iter().map(String::as_str));
        let listed = self.git(&args)?;
        // A name that isn't UTF-8 was replaced in reading it: it could not be staged by name.
        if listed.contains('\u{fffd}') {
            return Err(crate::i18n::text("staged-paths").into());
        }
        let rows = listed.split('\0').filter(|row| !row.is_empty());
        Ok(rows.map(str::to_owned).collect())
    }

    /// The staged files whose bytes or mode are no longer the staged ones.
    fn rewritten(&self, staged: &[Staged]) -> Result<Vec<String>, String> {
        let (files, mut changed): (Vec<&Staged>, Vec<&Staged>) = staged.iter().partition(|file| {
            std::fs::symlink_metadata(self.root.join(&file.path))
                .is_ok_and(|meta| meta.is_file() && file.program == program(&meta, file))
        });
        let paths: String = files
            .iter()
            .map(|file| format!("{}\n", file.path))
            .collect();
        let hashes = self.git_input(
            &["hash-object", "--no-filters", "--stdin-paths"],
            Some(paths.as_bytes()),
        )?;
        let mut hashes = hashes.lines();
        changed.extend(
            files
                .into_iter()
                .filter(|file| hashes.next() != Some(&file.blob)),
        );
        Ok(changed.into_iter().map(|file| file.path.clone()).collect())
    }

    /// Takes `outputs` in: the files that differ from the staged ones, or the outputs at which
    /// nothing is staged and nothing was written that could be.
    pub fn take(
        &self,
        outputs: &[String],
    ) -> Result<Result<Vec<GeneratedFile>, Vec<String>>, String> {
        let staged = self.staged(outputs)?;
        let new = self.list(
            &["ls-files", "--others", "--exclude-standard", "-z"],
            outputs,
        )?;
        if let Some(nested) = new.iter().find(|path| path.ends_with('/')) {
            return Err(nested_repository(nested));
        }
        if new.len() > MAX_FILES {
            return Err(crate::i18n::text("generators-too-much").into());
        }
        let missing: Vec<String> = (outputs.iter())
            .filter(|output| {
                let mut paths = staged.iter().map(|file| &file.path).chain(&new);
                !paths.any(|path| within(path, output))
            })
            .cloned()
            .collect();
        if !missing.is_empty() {
            return Ok(Err(missing));
        }
        let mut changed = self.rewritten(&staged)?;
        changed.extend(new);
        // By name, not with `git add`: that refuses a staged file in an ignored folder.
        let paths: String = changed.iter().map(|path| format!("{path}\0")).collect();
        self.git_input(
            &[
                "update-index",
                "--add",
                "--remove",
                "--replace",
                "-z",
                "--stdin",
            ],
            Some(paths.as_bytes()),
        )?;
        let tree = self.tree()?;
        let mut compare = vec![
            "diff-tree",
            "-r",
            "-z",
            "--raw",
            "--no-renames",
            &self.staged,
            &tree,
            "--",
        ];
        compare.extend(outputs.iter().map(String::as_str));
        parse(&self.git(&compare)?).map(Ok)
    }
}

/// A file of the snapshot's index.
struct Staged {
    program: bool,
    blob: String,
    path: String,
}

/// Opens a file or folder to set its times.
#[cfg(not(windows))]
fn open_times(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}

#[cfg(windows)]
fn open_times(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_WRITE_ATTRIBUTES: u32 = 0x100;
    /// Without it Windows opens no folder.
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    std::fs::File::options()
        .access_mode(FILE_WRITE_ATTRIBUTES)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(path)
}

/// Whether the file is executable; where files don't say, it is as staged.
#[cfg(unix)]
fn program(meta: &std::fs::Metadata, _staged: &Staged) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn program(_meta: &std::fs::Metadata, staged: &Staged) -> bool {
    staged.program
}

fn nested_repository(path: &str) -> String {
    crate::i18n::message("generators-nested", &[("path", path.to_owned().into())])
}

/// `:<old mode> <new mode> <old blob> <new blob> <status>\0<path>\0`…
fn parse(raw: &str) -> Result<Vec<GeneratedFile>, String> {
    let mut files = Vec::new();
    let mut fields = raw.split('\0');
    while let (Some(entry), Some(path)) = (fields.next(), fields.next()) {
        let columns: Vec<&str> = entry.trim_start_matches(':').split(' ').collect();
        let [_, mode, _, _, status] = columns[..] else {
            return Err(crate::i18n::text("staged-paths").into());
        };
        if mode == "160000" {
            return Err(nested_repository(path));
        }
        files.push(GeneratedFile {
            path: path.to_owned(),
            change: status.chars().next().unwrap_or('M'),
        });
        if files.len() > MAX_FILES {
            return Err(crate::i18n::text("generators-too-much").into());
        }
    }
    Ok(files)
}
