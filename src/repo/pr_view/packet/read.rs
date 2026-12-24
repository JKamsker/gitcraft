//! What a packet holds of the changes: each file's patch, read once from the pinned commits.
//! The secrets check and the export both go by what is read here, so what was checked is what
//! is written.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::git::{self, ChangedFile};
use crate::pull_request::{PrDetails, PrFiles};
use crate::repo::diff::{self, DiffLine};
use crate::tasks::Cancellation;

use super::scan::{self, Finding};

/// A file with more changed lines than this is named, not shown.
const MAX_FILE_LINES: u32 = 10_000;
/// Nor is any file once the packet holds this many lines: a browser has to open it.
const MAX_LINES: usize = 100_000;

/// Why a file's changes aren't in the packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Omitted {
    Binary,
    TooLong,
    /// Git has no patch under the name it gave: one that isn't UTF-8, say.
    Unread,
}

pub(super) struct FilePatch {
    pub file: ChangedFile,
    /// `old mode` and `new mode`, as git writes them.
    pub mode: Option<(String, String)>,
    pub lines: Vec<DiffLine>,
    pub omitted: Option<Omitted>,
}

/// The changes, read, and where secrets may be in all a packet could hold.
pub(super) struct Prepared {
    pub patches: Vec<FilePatch>,
    pub findings: Vec<Finding>,
}

/// Reads the changes of `files` with `context` lines around each, counting the files read in
/// `done`. Gives up between two files once `stop` is cancelled.
pub(super) fn prepare(
    repo: &Path,
    details: &PrDetails,
    files: &PrFiles,
    context: u32,
    done: &AtomicUsize,
    stop: &Cancellation,
) -> Result<Prepared, String> {
    let mut patches = Vec::with_capacity(files.files.len());
    let mut total = 0;
    for file in &files.files {
        if stop.is_cancelled() {
            return Err(crate::i18n::text("review-packet-stopped").to_owned());
        }
        let patch = read(repo, files, file, context, MAX_LINES - total)?;
        total += patch.lines.len();
        patches.push(patch);
        done.fetch_add(1, Ordering::Relaxed);
    }
    let findings = scan::findings(details, &patches);
    Ok(Prepared { patches, findings })
}

fn read(
    repo: &Path,
    files: &PrFiles,
    file: &ChangedFile,
    context: u32,
    room: usize,
) -> Result<FilePatch, String> {
    let left_out = |omitted, mode| FilePatch {
        file: file.clone(),
        mode,
        lines: Vec::new(),
        omitted: Some(omitted),
    };
    let changed = file
        .added
        .unwrap_or(0)
        .saturating_add(file.removed.unwrap_or(0));
    if changed > MAX_FILE_LINES || room == 0 {
        return Ok(left_out(Omitted::TooLong, None));
    }
    let text = own(&patch(repo, files, file, context)?, file);
    if text.is_empty() {
        return Ok(left_out(Omitted::Unread, None));
    }
    let mode = mode(&text);
    if is_binary(&text) {
        return Ok(left_out(Omitted::Binary, mode));
    }
    let lines = diff::parse(&text);
    if lines.len() > room {
        return Ok(left_out(Omitted::TooLong, mode));
    }
    Ok(FilePatch {
        file: file.clone(),
        mode,
        lines,
        omitted: None,
    })
}

/// The patch of one file. The file's own bytes, never what a textconv or external diff driver
/// of this machine makes of them (a decrypted file, say).
fn patch(repo: &Path, files: &PrFiles, file: &ChangedFile, context: u32) -> Result<String, String> {
    let unified = format!("--unified={context}");
    let mut args = vec![
        "-c",
        "core.quotePath=false",
        "--literal-pathspecs",
        "diff",
        "-M",
        "--no-color",
        "--no-ext-diff",
        "--no-textconv",
        "--submodule=short",
        "--src-prefix=a/",
        "--dst-prefix=b/",
        &unified,
        &files.from,
        &files.to,
        "--",
        &file.path,
    ];
    // Limited to its new name, a renamed file looks new from top to bottom.
    args.extend(file.old_path.as_deref());
    git::run(Some(repo), &args)
}

/// The parts of `patch` about `file` itself. A path also names all that is below it, and more
/// than one file comes back when a folder took the place of a file or the other way round. (A
/// file that became a link has two parts.)
fn own(patch: &str, file: &ChangedFile) -> String {
    let new = quoted("b/", &file.path);
    let olds = [Some(file.path.as_str()), file.old_path.as_deref()];
    let headers = olds.map(|old| old.map(|old| format!("diff --git {} {new}", quoted("a/", old))));
    let mut mine = false;
    let of_file = |line: &&str| {
        if line.starts_with("diff --git ") {
            let header = line.trim_end_matches('\n');
            mine = headers.iter().flatten().any(|h| h == header);
        }
        mine
    };
    patch.split_inclusive('\n').filter(of_file).collect()
}

/// A path as git writes it in a patch: in quotes when something in it needs them.
fn quoted(prefix: &str, path: &str) -> String {
    let mut out = String::new();
    for c in path.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\u{7}' => out.push_str("\\a"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{b}' => out.push_str("\\v"),
            '\u{c}' => out.push_str("\\f"),
            '\r' => out.push_str("\\r"),
            c if c.is_ascii_control() => out.push_str(&format!("\\{:03o}", u32::from(c))),
            c => out.push(c),
        }
    }
    if out == path {
        format!("{prefix}{path}")
    } else {
        format!("\"{prefix}{out}\"")
    }
}

/// The lines of `patch` before its first hunk.
fn preamble(patch: &str) -> impl Iterator<Item = &str> {
    patch.lines().take_while(|line| !line.starts_with("@@"))
}

fn is_binary(patch: &str) -> bool {
    preamble(patch).any(|line| line.starts_with("Binary files "))
}

fn mode(patch: &str) -> Option<(String, String)> {
    let value = |prefix| preamble(patch).find_map(|line| line.strip_prefix(prefix));
    Some((
        value("old mode ")?.trim().to_owned(),
        value("new mode ")?.trim().to_owned(),
    ))
}
