//! The manifest as a file: what is taken from one, which someone else may have written.

use std::collections::HashSet;
use std::io::{Read, Write};
use std::path::Path;

use super::{FORMAT, MAX_NAME, MAX_REPOSITORIES, Manifest, Repository, VERSION, address};
use crate::i18n::{message, text};

/// The largest file read.
const MAX_BYTES: u64 = 1 << 20;

/// The most remotes of one repository taken from a file.
const MAX_REMOTES: usize = 200;

/// The longest a file's name may be on the common file systems, in bytes.
pub(super) const MAX_NAME_BYTES: usize = 255;

/// The most characters of what is wrong with a file that are shown.
const MAX_DETAIL: usize = 200;

/// What is read first: a later version may not have the rest as it is known here.
#[derive(serde::Deserialize)]
struct Head {
    format: String,
    version: u32,
}

pub(crate) fn read(file: &Path) -> Result<Manifest, String> {
    let failed = |e: std::io::Error| format!("{}: {e}", file.display());
    // Not a pipe or a device, which would never end.
    if !std::fs::metadata(file).map_err(failed)?.is_file() {
        return Err(text("workspace-manifest-not-one").into());
    }
    let mut bytes = Vec::new();
    (std::fs::File::open(file).map_err(failed)?)
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(text("workspace-manifest-too-big").into());
    }
    parse(&bytes)
}

pub(super) fn parse(bytes: &[u8]) -> Result<Manifest, String> {
    // Editors on Windows put a byte order mark first.
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    let head: Head =
        serde_json::from_slice(bytes).map_err(|_| text("workspace-manifest-not-one"))?;
    if head.format != FORMAT || head.version == 0 {
        return Err(text("workspace-manifest-not-one").into());
    }
    if head.version > VERSION {
        return Err(message(
            "workspace-manifest-newer",
            &[("version", head.version.to_string().into())],
        ));
    }
    let manifest: Manifest = serde_json::from_slice(bytes).map_err(|e| damaged(&e.to_string()))?;
    checked(manifest)
}

/// `detail` quotes what is in the file, which can be as long as the file.
fn damaged(detail: &str) -> String {
    let mut detail: String = detail.chars().take(MAX_DETAIL + 1).collect();
    if let Some((end, _)) = detail.char_indices().nth(MAX_DETAIL) {
        detail.truncate(end);
        detail.push('…');
    }
    message("workspace-manifest-damaged", &[("detail", detail.into())])
}

/// `manifest`, once every value in it is one that can be acted on.
fn checked(mut manifest: Manifest) -> Result<Manifest, String> {
    if !short(&manifest.name) {
        return Err(damaged("name"));
    }
    if manifest.label.as_ref().is_some_and(|label| !short(label)) {
        return Err(damaged("label"));
    }
    if manifest.repositories.is_empty() || manifest.repositories.len() > MAX_REPOSITORIES {
        return Err(damaged("repositories"));
    }
    let mut names = HashSet::new();
    for repository in &mut manifest.repositories {
        if !folder_name(&repository.name) || !names.insert(repository.name.to_lowercase()) {
            return Err(damaged(&format!("name: {:?}", repository.name)));
        }
        check_repository(repository)?;
    }
    Ok(manifest)
}

fn check_repository(repository: &mut Repository) -> Result<(), String> {
    let name = &repository.name;
    let commits = repository.submodules.iter().map(|s| &s.commit);
    for commit in std::iter::once(&repository.commit).chain(commits) {
        if !commit_id(commit) {
            return Err(damaged(&format!("{name}: commit {commit:?}")));
        }
    }
    if (repository.submodules.iter()).any(|s| s.path.chars().any(char::is_control)) {
        return Err(damaged(&format!("{name}: submodules")));
    }
    // Shown, compared, and never run; still, only what a manifest would itself be given.
    repository.remotes.retain_mut(|remote| {
        let url = address::portable(&remote.url);
        remote.url = url.unwrap_or_default();
        !remote.url.is_empty() && short(&remote.name)
    });
    repository.remotes.truncate(MAX_REMOTES);
    for submodule in &mut repository.submodules {
        submodule.url = submodule.url.as_deref().and_then(address::submodule);
    }
    if (repository.branch.as_ref()).is_some_and(|branch| branch.chars().any(char::is_control)) {
        repository.branch = None;
    }
    Ok(())
}

fn short(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= MAX_NAME
        && !name.chars().any(char::is_control)
}

/// A whole object id: an abbreviated one, or a branch's name, could be another commit there.
fn commit_id(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// A name that is one folder on every system: no path, no device of Windows, nothing Windows
/// would cut from its end.
pub(super) fn folder_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    let stem = stem.to_ascii_uppercase();
    let device = matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|port| {
        stem.strip_prefix(port)
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    });
    short(name)
        && name.len() <= MAX_NAME_BYTES
        && !device
        && !name.starts_with([' ', '-'])
        && !name.ends_with([' ', '.'])
        && !name.eq_ignore_ascii_case(".git")
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|'])
}

/// Writes `manifest` to `file` whole or not at all: to a new file beside it, then renamed over
/// it (the save dialog asked about one already there). One that couldn't be opened again isn't
/// written.
pub(crate) fn write(file: &Path, manifest: &Manifest) -> Result<(), String> {
    let mut bytes = serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?;
    bytes.push(b'\n');
    if bytes.len() as u64 > MAX_BYTES {
        return Err(text("workspace-manifest-too-big").into());
    }
    parse(&bytes)?;
    let mut name = file.file_name().unwrap_or_default().to_owned();
    name.push(format!(".{}.tmp", std::process::id()));
    let temp = file.with_file_name(name);
    let failed = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut new = (std::fs::OpenOptions::new().write(true).create_new(true))
        .open(&temp)
        .map_err(failed)?;
    let written = new.write_all(&bytes).and_then(|()| new.sync_all());
    drop(new);
    written
        .and_then(|()| std::fs::rename(&temp, file))
        .map_err(|e| {
            let _ = std::fs::remove_file(&temp);
            failed(e)
        })
}
