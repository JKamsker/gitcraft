//! Effective configuration origins, plus absent default files that may be created later.
use std::path::{Path, PathBuf};
#[cfg(test)]
fn paths(repo: &Path) -> Vec<PathBuf> {
    with_includes(repo, origins(repo))
}
/// Whether something has to be watched that wasn't when `known` and their `watched` folders
/// were worked out from `origins`: a file that one of them includes since, or a folder made
/// above one. Git isn't asked for the origins again: what they include is seen in them. A
/// file that wasn't among them and is made during the setup is missed: a system config, a
/// linked worktree's `config.worktree`, or `.gitconfig` where `HOME` isn't set.
///
/// It has to start from the origins as they were spelled, not from `known`: that has links
/// resolved, beside which a relative include means another file, and on Windows such names
/// (`\\?\C:\…`) are none that Git can open.
pub(super) fn grew(
    repo: &Path,
    origins: Vec<PathBuf>,
    known: &[PathBuf],
    watched: &[PathBuf],
) -> bool {
    let keys: std::collections::BTreeSet<_> = known.iter().map(|file| key(file)).collect();
    parents(known) != watched
        || with_includes(repo, origins)
            .iter()
            .any(|file| !keys.contains(&key(file)))
}
/// The files that Git reads its configuration of `repo` from, and those it would.
pub(super) fn origins(repo: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    if let Ok(raw) = crate::git::run(Some(repo), &["config", "--null", "--list", "--show-origin"]) {
        for pair in raw.split('\0').collect::<Vec<_>>().as_chunks::<2>().0 {
            if let Some(path) = pair[0].strip_prefix("file:") {
                paths.push(repo.join(path));
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        paths.push(home.join(".gitconfig"));
        paths.push(home.join(".config/git/config"));
    }
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        paths.push(PathBuf::from(xdg).join("git/config"));
    }
    for variable in ["GIT_CONFIG_GLOBAL", "GIT_CONFIG_SYSTEM"] {
        if let Some(file) = std::env::var_os(variable) {
            paths.push(PathBuf::from(file));
        }
    }
    if let Some(profile) = crate::connections::current().git_config {
        paths.push(profile);
    }
    paths
}
/// `paths` and all they include, each once.
pub(super) fn with_includes(repo: &Path, mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    // Parse every discovered file without evaluating includeIf conditions: an
    // inactive include can become active after HEAD/config changes. Missing targets
    // remain dependencies, so creating them invalidates before the poll fallback.
    let mut seen = std::collections::BTreeSet::new();
    let mut pending = paths.clone();
    while let Some(file) = pending.pop() {
        if !file.is_absolute() || !seen.insert(key(&file)) {
            continue;
        }
        // Keep the link spelling for replacement events and the actual file for
        // edits in its target directory. Relative includes still use Git's spelling.
        if let Ok(target) = file.canonicalize() {
            paths.push(target);
        }
        if !may_include(&file) {
            continue;
        }
        let Ok(raw) = crate::git::run(
            Some(repo),
            &[
                "config",
                "--no-includes",
                "--file",
                &file.to_string_lossy(),
                "--null",
                "--path",
                "--get-regexp",
                "^(include|includeif\\..*)\\.path$",
            ],
        ) else {
            continue;
        };
        for row in raw.split('\0') {
            if let Some((_, target)) = row.split_once('\n') {
                let included = file.parent().unwrap_or(repo).join(target);
                paths.push(included.clone());
                pending.push(included);
            }
        }
    }
    paths
        .into_iter()
        .filter(|p| p.is_absolute())
        .map(|p| (key(&p), p))
        .collect::<std::collections::BTreeMap<_, _>>()
        .into_values()
        .collect()
}
/// Whether Git has to be asked what `file` includes. Most config files include nothing, and
/// each tab looks at several whenever it is watched: a file that isn't there has no includes,
/// nor has one without the word, which their sections' names can only be written with.
fn may_include(file: &Path) -> bool {
    match std::fs::metadata(file) {
        Ok(meta) if meta.is_file() => std::fs::read(file).map_or(true, |text| {
            text.windows(b"include".len())
                .any(|word| word.eq_ignore_ascii_case(b"include"))
        }),
        Ok(_) => true,
        Err(e) => e.kind() != std::io::ErrorKind::NotFound,
    }
}
fn key(path: &Path) -> String {
    let absolute = path
        .parent()
        .map(closest_canonical)
        .and_then(|p| path.file_name().map(|name| p.join(name)))
        .unwrap_or_else(|| path.into());
    let text = absolute.to_string_lossy();
    if cfg!(windows) {
        windows_key(&text)
    } else {
        text.into()
    }
}
fn closest_canonical(path: &Path) -> PathBuf {
    let mut missing = Vec::new();
    let mut current = path;
    loop {
        if let Ok(real) = current.canonicalize() {
            return missing
                .iter()
                .rev()
                .fold(real, |path, part| path.join(part));
        }
        match (current.parent(), current.file_name()) {
            (Some(parent), Some(name)) => {
                missing.push(name);
                current = parent;
            }
            _ => return path.into(),
        }
    }
}
fn windows_key(text: &str) -> String {
    let text = text.replace('\\', "/").to_lowercase();
    if let Some(network) = text.strip_prefix("//?/unc/") {
        format!("//{network}")
    } else {
        text.strip_prefix("//?/").unwrap_or(&text).into()
    }
}
pub(super) fn parents(files: &[PathBuf]) -> Vec<PathBuf> {
    files
        .iter()
        .filter_map(|file| {
            file.parent()?
                .ancestors()
                .find(|p| p.is_dir())
                .map(Path::to_path_buf)
        })
        .collect()
}
/// What the events of one watcher are held against, by their [`key`]s. They are worked out
/// ahead: a key asks the file system about every folder above its file, and a build that
/// writes thousands of files makes an event for each, in every tab that watches the folder.
pub(super) struct Watched {
    files: Vec<PathBuf>,
    roots: Vec<PathBuf>,
    keys: Keys,
}
struct Keys {
    files: Vec<String>,
    roots: Vec<String>,
}
impl Watched {
    /// `files` are the configurations, `roots` the folders whose changes count.
    pub(super) fn new(files: Vec<PathBuf>, roots: Vec<PathBuf>) -> Self {
        let keys = Keys::now(&files, &roots);
        Self { files, roots, keys }
    }
    /// Where an event at `path` is.
    pub(super) fn place(&self, path: &Path, structural: bool) -> Place {
        let at = key(path);
        match self.keys.place(&at, structural) {
            // Few events are. A folder above them all may have moved since, with a link left
            // in its place: the watches go with it, and so did what the keys were.
            Place::Elsewhere => Keys::now(&self.files, &self.roots).place(&at, structural),
            place => place,
        }
    }
}
impl Keys {
    fn now(files: &[PathBuf], roots: &[PathBuf]) -> Self {
        Self {
            files: files.iter().map(|file| key(file)).collect(),
            roots: roots.iter().map(|root| key(root)).collect(),
        }
    }
    fn place(&self, at: &str, structural: bool) -> Place {
        // A folder above one counts only when it is made, removed or renamed (`structural`):
        // Windows says a folder changed whenever anything in it did, and `.git` holds the
        // repository's own config, so git's every read would reload all.
        let changes = |file: &String| file == at || (structural && inside(file, at));
        if self.files.iter().any(changes) {
            Place::Configuration
        } else if self.roots.iter().any(|root| inside(at, root)) {
            Place::Root
        } else {
            Place::Elsewhere
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// It changes one of the configurations.
    Configuration,
    /// In one of the roots.
    Root,
    Elsewhere,
}

pub(super) fn covers(path: &Path, root: &Path) -> bool {
    inside(&key(path), &key(root))
}
/// Whether the first key is the second's or in it.
fn inside(path: &str, root: &str) -> bool {
    path == root
        || path.strip_prefix(root).is_some_and(|rest| {
            rest.starts_with(std::path::MAIN_SEPARATOR) || (cfg!(windows) && rest.starts_with('/'))
        })
}

#[cfg(test)]
fn changed(files: &[PathBuf], path: &Path, structural: bool) -> bool {
    Watched::new(files.to_vec(), Vec::new()).place(path, structural) == Place::Configuration
}
#[cfg(test)]
fn contains(files: &[PathBuf], path: &Path) -> bool {
    changed(files, path, false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_event_is_placed_in_a_configuration_a_root_or_neither() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let (root, common) = (dir.path().join("tree"), dir.path().join("common"));
        let config = root.join(".git/config");
        let watched = Watched::new(vec![config.clone()], vec![root.clone(), common.clone()]);
        for (path, structural, place) in [
            (config.clone(), false, Place::Configuration),
            (root.join(".git"), true, Place::Configuration),
            (root.join(".git"), false, Place::Root),
            (root.join("src/main.rs"), true, Place::Root),
            (common.join("refs/heads/main"), false, Place::Root),
            (dir.path().join("tree-2/a"), true, Place::Elsewhere),
        ] {
            assert_eq!(watched.place(&path, structural), place, "{path:?}");
        }
        Ok(())
    }
    /// inotify goes with a folder that moves and still names it as before.
    #[cfg(unix)]
    #[test]
    fn a_folder_moved_with_a_link_in_its_place_is_still_watched() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let (above, moved) = (dir.path().join("work"), dir.path().join("moved"));
        let root = above.join("tree");
        std::fs::create_dir_all(root.join(".git")).map_err(|e| e.to_string())?;
        let config = root.join(".git/config");
        let watched = Watched::new(vec![config.clone()], vec![root.clone()]);
        std::fs::rename(&above, &moved).map_err(|e| e.to_string())?;
        std::os::unix::fs::symlink(&moved, &above).map_err(|e| e.to_string())?;
        assert_eq!(watched.place(&root.join("a"), false), Place::Root);
        assert_eq!(watched.place(&config, false), Place::Configuration);
        Ok(())
    }
    #[test]
    fn real_config_origins_include_spaces_and_are_deduplicated() -> Result<(), String> {
        let repo = crate::git::fixture::Repo::new("staged-watch-origins")?;
        let included = repo.path().join("included config ü");
        std::fs::write(&included, "[test]\n command = example\n").map_err(|e| e.to_string())?;
        repo.git(&["config", "include.path", &included.to_string_lossy()])?;
        let files = paths(repo.path());
        assert!(contains(&files, &included));
        let local = repo.path().join(".git/config");
        assert_eq!(files.iter().filter(|p| key(p) == key(&local)).count(), 1);
        Ok(())
    }
    #[test]
    fn windows_verbatim_drive_and_unc_forms_have_the_same_identity() {
        assert_eq!(
            windows_key(r"\\?\C:\Repo\config"),
            windows_key(r"c:\repo\config")
        );
        assert_eq!(
            windows_key(r"\\?\UNC\Server\Share\config"),
            windows_key(r"\\server\share\config")
        );
    }
    #[test]
    fn absent_config_replacement_matches_its_parent_without_matching_other_files()
    -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let config = dir.path().join("config");
        assert!(contains(std::slice::from_ref(&config), &config));
        assert!(covers(dir.path(), dir.path()));
        assert!(covers(&config, dir.path()));
        assert!(!covers(&dir.path().with_extension("sibling"), dir.path()));
        assert!(!contains(&[config], &dir.path().join("other")));
        Ok(())
    }
    #[test]
    fn a_folder_above_a_config_counts_only_when_made_removed_or_renamed() -> Result<(), String> {
        let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
        let config = dir.path().join(".git/config");
        let files = std::slice::from_ref(&config);
        assert!(changed(files, &config, false));
        assert!(changed(files, &dir.path().join(".git"), true));
        assert!(!changed(files, &dir.path().join(".git"), false));
        Ok(())
    }
}

#[cfg(test)]
mod include_tests;
