//! Imported reports on disk, in gitcraft's own data folder: `coverage-ci/<commit>-<repository>/`,
//! holding `source.json` (an [`Import`]) and the reports it lists. Never in the repository. Each
//! repository has its own: another's CI (a fork's, say) may have measured the same commit.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use sha2::{Digest, Sha256};

use super::{Import, archive::Entry};
use crate::insights::coverage::{Format, Report, merge, parse};

const SOURCE: &str = "source.json";
/// The most recent imports kept.
const KEPT: usize = 20;

#[cfg(test)]
thread_local! {
    /// Where a test's imports are kept; none are found or kept without it.
    pub(in crate::insights) static ROOT: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn root() -> Option<PathBuf> {
    ROOT.with(|r| r.borrow().clone())
}

#[cfg(not(test))]
fn root() -> Option<PathBuf> {
    crate::portable::data_dir().map(|d| d.join("coverage-ci"))
}

/// The folder of the import of commit `sha` in the repository `repo` (which may not exist);
/// `None` for anything but a full id.
fn folder(repo: &Path, sha: &str) -> Option<PathBuf> {
    let full = matches!(sha.len(), 40 | 64) && sha.bytes().all(|b| b.is_ascii_hexdigit());
    full.then(root)
        .flatten()
        .map(|r| r.join(format!("{}-{}", sha.to_ascii_lowercase(), id(repo))))
}

/// What a repository's folders are told by: enough of its path's hash.
fn id(repo: &Path) -> String {
    let hash = Sha256::digest(repo.to_string_lossy().as_bytes());
    hash.iter().take(8).map(|b| format!("{b:02x}")).collect()
}

fn import_at(source: &Path) -> Option<Import> {
    serde_json::from_str(&std::fs::read_to_string(source).ok()?).ok()
}

/// The import kept for commit `sha` of `repo`, and the file that identifies it.
pub(in crate::insights::coverage) fn stored(repo: &Path, sha: &str) -> Option<(Import, PathBuf)> {
    let source = folder(repo, sha)?.join(SOURCE);
    let import = import_at(&source)?;
    (import.sha.eq_ignore_ascii_case(sha) && !import.reports.is_empty()).then_some((import, source))
}

fn file_name(index: usize, format: Format) -> String {
    match format {
        Format::Lcov => format!("{index}.info"),
        Format::Cobertura => format!("{index}.xml"),
    }
}

/// What tells `reports` from others by the same names.
pub(super) fn digest(reports: &[Entry]) -> String {
    let mut hash = Sha256::new();
    for report in reports {
        hash.update((report.text.len() as u64).to_le_bytes());
        hash.update(&report.text);
    }
    let hash = hash.finalize();
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

/// The reports of `import`, read from beside `source` as one; an error when another import was
/// moved there meanwhile, whose reports have other names for other files.
pub(in crate::insights::coverage) fn read(
    import: &Import,
    source: &Path,
) -> Result<Report, String> {
    let parts = import
        .reports
        .iter()
        .enumerate()
        .map(|(i, name)| {
            let path = source.with_file_name(file_name(i, import.format()));
            let text = std::fs::read_to_string(path).map_err(|e| format!("{name}: {e}"))?;
            let mut report = parse(name, &text).map_err(|e| format!("{name}: {e}"))?;
            // Under the commit's own names; what isn't a file of the commit goes.
            let files = import.files.get(i);
            report.sources.clear();
            report.files.retain_mut(|f| {
                let path = files.and_then(|files| files.get(&f.path));
                if let Some(path) = path {
                    f.path.clone_from(path);
                }
                path.is_some()
            });
            Ok(report)
        })
        .collect::<Result<Vec<_>, String>>()?;
    if import_at(source).as_ref() != Some(import) {
        return Err(format!("{} was replaced", import.label()));
    }
    let mut report = merge::merged(parts);
    // Something in the artifact that couldn't be told apart may say more of these.
    report.files.retain(|f| !import.doubtful.contains(&f.path));
    Ok(report)
}

/// Keeps `import` with its `reports`, in place of what was kept for the same commit. Written
/// apart and moved into place whole, so a half-written import is never read.
pub(super) fn keep(repo: &Path, import: &Import, reports: &[Entry]) -> Result<(), String> {
    let to = folder(repo, &import.sha).ok_or("no folder to keep the report in")?;
    let root = to.parent().ok_or("no folder to keep the report in")?;
    let said = |e: std::io::Error| e.to_string();
    std::fs::create_dir_all(root).map_err(said)?;
    let part = tempfile::Builder::new()
        .prefix(".import-")
        .tempdir_in(root)
        .map_err(said)?;
    for (i, report) in reports.iter().enumerate() {
        let name = file_name(i, import.format());
        std::fs::write(part.path().join(name), &report.text).map_err(said)?;
    }
    let source = serde_json::to_string_pretty(import).map_err(|e| e.to_string())?;
    std::fs::write(part.path().join(SOURCE), source).map_err(said)?;
    // What was kept makes way, and comes back when this can't take its place. Gone already when
    // another import of the same commit does this too; anything else that keeps it there fails
    // the move.
    let aside = tempfile::Builder::new()
        .prefix(".import-")
        .tempdir_in(root)
        .map_err(said)?;
    let before = aside.path().join("before");
    let moved = std::fs::rename(&to, &before).is_ok();
    if let Err(e) = std::fs::rename(part.path(), &to) {
        if moved {
            let _ = std::fs::rename(&before, &to);
        }
        // The same import may have been moved there meanwhile. Not another, which would go on
        // being shown.
        if stored(repo, &import.sha).is_none_or(|(kept, _)| kept != *import) {
            return Err(said(e));
        }
    }
    prune(root);
    Ok(())
}

/// Deletes all but the [`KEPT`] newest imports under `root`; only folders this module made.
fn prune(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    let mut imports: Vec<(SystemTime, PathBuf)> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter_map(|dir| {
            let made = std::fs::metadata(dir.join(SOURCE)).ok()?.modified().ok()?;
            Some((made, dir))
        })
        .collect();
    imports.sort_by(|a, b| b.cmp(a));
    for (_, dir) in imports.into_iter().skip(KEPT) {
        let _ = std::fs::remove_dir_all(dir);
    }
}
