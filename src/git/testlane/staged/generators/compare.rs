//! What the generators wrote, taken into the snapshot's own index as `git add` would (line
//! endings, ignored files, modes) and compared with the staged tree.

use crate::git::{self, LITERAL_PATHS};
use std::path::{Path, PathBuf};

/// More changed files than this are not a stale output but a wrong `outputs`.
const MAX_FILES: usize = 5000;
/// A larger file's diff isn't read.
const MAX_DIFF_BLOB: u64 = 1024 * 1024;
const MAX_DIFF_LINES: usize = 2000;

/// A generated file that differs from the staged one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct GeneratedFile {
    pub path: String,
    /// `A` for one that isn't staged, `D` for one no longer generated, else `M` or `T`.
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
        let env = [
            ("GIT_DIR", self.git_dir.as_str()),
            ("GIT_WORK_TREE", self.worktree.as_str()),
        ];
        git::run_env(Some(&self.root), args, &env)
    }

    /// The staged tree with everything taken so far.
    pub fn tree(&self) -> Result<String, String> {
        Ok(self.git(&["write-tree"])?.trim().to_owned())
    }

    /// Takes `outputs` in: the files that differ from the staged ones, or the outputs that are
    /// neither staged nor there now.
    pub fn take(
        &self,
        outputs: &[String],
    ) -> Result<Result<Vec<GeneratedFile>, Vec<String>>, String> {
        let mut missing = Vec::new();
        for output in outputs {
            let there = std::fs::symlink_metadata(self.root.join(output)).is_ok();
            if !there
                && self
                    .git(&[LITERAL_PATHS, "ls-files", "-z", "--", output])?
                    .is_empty()
            {
                missing.push(output.clone());
            }
        }
        if !missing.is_empty() {
            return Ok(Err(missing));
        }
        let mut add = vec![
            "-c",
            "core.safecrlf=false",
            LITERAL_PATHS,
            "add",
            "-A",
            "--",
        ];
        add.extend(outputs.iter().map(String::as_str));
        self.git(&add)?;
        let tree = self.tree()?;
        let mut compare = vec![
            LITERAL_PATHS,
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

/// `:<old mode> <new mode> <old blob> <new blob> <status>\0<path>\0`…
fn parse(raw: &str) -> Result<Vec<GeneratedFile>, String> {
    let mut files = Vec::new();
    let mut fields = raw.split('\0');
    while let (Some(entry), Some(path)) = (fields.next(), fields.next()) {
        let columns: Vec<&str> = entry.trim_start_matches(':').split(' ').collect();
        let [_, mode, _, _, status] = columns[..] else {
            return Err(crate::i18n::text("staged-paths").into());
        };
        // A name that isn't UTF-8 was replaced in reading it: it could not be staged by name.
        if path.contains('\u{fffd}') {
            return Err(crate::i18n::text("staged-paths").into());
        }
        if mode == "160000" {
            return Err(crate::i18n::message(
                "generators-nested",
                &[("path", path.to_owned().into())],
            ));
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

/// The patch from the staged `path` to the generated one, its first lines; an error says why
/// it isn't shown.
pub(crate) fn generated_diff(
    repo: &Path,
    staged: &str,
    generated: &str,
    path: &str,
) -> Result<Vec<String>, String> {
    let sizes = git::run(
        Some(repo),
        &[LITERAL_PATHS, "ls-tree", "-l", "-z", generated, "--", path],
    )?;
    let before = git::run(
        Some(repo),
        &[LITERAL_PATHS, "ls-tree", "-l", "-z", staged, "--", path],
    )?;
    let large = [&sizes, &before].into_iter().any(|row| {
        row.split_once('\t')
            .and_then(|(entry, _)| entry.split_whitespace().last())
            .and_then(|size| size.parse::<u64>().ok())
            .is_some_and(|size| size > MAX_DIFF_BLOB)
    });
    if large {
        return Err(crate::i18n::text("generators-diff-large").into());
    }
    let patch = git::run(
        Some(repo),
        &[
            LITERAL_PATHS,
            "diff-tree",
            "-p",
            "--no-color",
            "--no-ext-diff",
            "--no-textconv",
            "--no-renames",
            staged,
            generated,
            "--",
            path,
        ],
    )?;
    let mut lines: Vec<String> = patch
        .lines()
        .take(MAX_DIFF_LINES + 1)
        .map(str::to_owned)
        .collect();
    if lines.len() > MAX_DIFF_LINES {
        lines[MAX_DIFF_LINES] = "…".to_owned();
    }
    Ok(lines)
}
