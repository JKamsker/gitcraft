//! What `git reset --keep` would lose without a word: a file git ignores, where the commit it
//! goes to has one. Git keeps local changes and untracked files then, but not those, and has no
//! option to (`git checkout` has `--no-overwrite-ignore`). Nor does it look into a submodule whose
//! place a file takes: it deletes the folder.

use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The most paths hashed in one command: a command line has a length limit (32 767 characters on
/// Windows).
const ASKED: usize = 100;

/// How many files in a reset's way are named.
const NAMED: usize = 5;

/// The files a reset brings, by their path (in lower case where the file system doesn't tell
/// case apart), with their object.
struct Brought {
    fold: bool,
    files: HashMap<String, String>,
    /// The folders they are in.
    folders: HashSet<String>,
    /// The submodules it brings: git leaves a folder that is there as it is.
    submodules: HashSet<String>,
    /// The submodules something else takes the place of.
    leaving: Vec<String>,
}

/// How something ignored stands to what is brought.
enum Way {
    Clear,
    /// At the place of a file, which has this object.
    Same(String),
    /// In the way otherwise: a file where a folder goes, or something in a folder where a file
    /// goes.
    Blocks,
    /// A whole ignored folder something is brought into: what is in it decides.
    Within,
}

impl Brought {
    fn key(&self, path: &str) -> String {
        if self.fold {
            path.to_lowercase()
        } else {
            path.to_owned()
        }
    }

    /// From what `git diff-tree` lists: `:<mode> <mode> <object> <object> <status>`, then the path.
    fn read(raw: &str, fold: bool) -> Self {
        let mut brought = Self {
            fold,
            files: HashMap::new(),
            folders: HashSet::new(),
            submodules: HashSet::new(),
            leaving: Vec::new(),
        };
        let mut words = raw.split('\0');
        while let (Some(about), Some(path)) = (words.next(), words.next()) {
            let about: Vec<&str> = about.split(' ').collect();
            let [before, mode, _, object, status] = about.as_slice() else {
                continue;
            };
            let left = *before == ":160000";
            if left {
                brought.leaving.push(path.to_owned());
            }
            // Only what HEAD doesn't have can be ignored here.
            if *status != "A" && !(left && *status == "T") {
                continue;
            }
            let key = brought.key(path);
            for (at, _) in key.match_indices('/') {
                brought.folders.insert(key[..at].to_owned());
            }
            if *mode == "160000" {
                brought.submodules.insert(key);
                continue;
            }
            // A link is never what a plain file here holds.
            let plain = mode.starts_with("100");
            let object = if plain { *object } else { "" };
            brought.files.insert(key, object.to_owned());
        }
        brought
    }

    fn way(&self, ignored: &str) -> Way {
        let key = self.key(ignored);
        let path = key.trim_end_matches('/');
        let folder = path.len() < key.len();
        if path
            .match_indices('/')
            .any(|(at, _)| self.files.contains_key(&path[..at]))
        {
            return Way::Blocks;
        }
        if self.submodules.contains(path) {
            return if folder { Way::Clear } else { Way::Blocks };
        }
        match (self.files.get(path), folder) {
            (Some(object), false) => Way::Same(object.clone()),
            (Some(_), true) => Way::Within,
            (None, _) if !self.folders.contains(path) => Way::Clear,
            (None, true) => Way::Within,
            (None, false) => Way::Blocks,
        }
    }
}

/// The commit a `git reset --keep` goes to, and the folder it is for when not this one.
pub(super) fn target(op: &[String]) -> Option<(Option<&str>, &str)> {
    let words: Vec<&str> = op.iter().map(String::as_str).collect();
    let (there, reset) = match words.as_slice() {
        ["-C", folder, ..] => (Some(*folder), &op[2..]),
        _ => (None, op),
    };
    match reset {
        [reset, keep, to] if reset == "reset" && keep == "--keep" => Some((there, to)),
        [reset, quiet, keep, to] if reset == "reset" && quiet == "-q" && keep == "--keep" => {
            Some((there, to))
        }
        _ => None,
    }
}

/// Whether `op` is a reset [`check`] can answer for before the steps ahead of it
/// ran: its commit is named by its hash.
pub(super) fn known_ahead(op: &[String]) -> bool {
    target(op).is_some_and(|(_, to)| to.len() >= 40 && to.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Refuses a `git reset --keep` (an undo, mostly) that would put what its commit has over an
/// ignored file here, or a folder in its place. `op` can be one for another worktree
/// (`-C <folder>`); any other command passes. When `checkout` runs before it and would itself
/// refuse them all, that is left to it: what it says offers a way on.
pub(super) fn check(repo: &Path, op: &[String], checkout: Option<&str>) -> Result<(), String> {
    let Some((there, to)) = target(op) else {
        return Ok(());
    };
    let here = there.map_or_else(
        || repo.to_path_buf(),
        |there| crate::remote::join(repo, there),
    );
    let there = there.map_or_else(Vec::new, |folder| vec!["-C", folder]);
    let ask = |args: &[&str]| crate::git::run(Some(repo), &[&there, args].concat());
    let raw = ask(&[
        "diff-tree",
        "-r",
        "-z",
        "--no-renames",
        "--diff-filter=ADT",
        "HEAD",
        to,
        "--",
    ])?;
    if raw.is_empty() {
        return Ok(());
    }
    let fold = ask(&["config", "--type=bool", "--get", "core.ignorecase"]);
    let brought = Brought::read(&raw, fold.is_ok_and(|v| v.trim() == "true"));
    let submodules = submodules_in_use(&ask, &brought);
    if !submodules.is_empty() {
        return Err(crate::i18n::message(
            "repo-reset-submodule-in-use",
            &[
                ("count", submodules.len().into()),
                ("folders", named(&submodules).into()),
            ],
        ));
    }
    let found = in_the_way(&here, &ask, &brought)?;
    let refuses = |to: &str| {
        (found.iter()).all(|path| ask(&["cat-file", "-e", &format!("{to}:{path}")]).is_ok())
    };
    if found.is_empty() || checkout.is_some_and(refuses) {
        return Ok(());
    }
    Err(crate::i18n::message(
        "repo-reset-ignored-in-the-way",
        &[
            ("count", found.len().into()),
            ("files", named(&found).into()),
        ],
    ))
}

/// The first few of `paths`, as a message names them.
pub(super) fn named(paths: &[String]) -> String {
    let more = if paths.len() > NAMED { ", …" } else { "" };
    format!("{}{more}", paths[..paths.len().min(NAMED)].join(", "))
}

/// The submodules that go and hold what is nowhere else, where `brought` comes: changes, files
/// that are untracked or ignored there, or all of the submodule's own commits.
fn submodules_in_use(
    ask: &impl Fn(&[&str]) -> Result<String, String>,
    brought: &Brought,
) -> Vec<String> {
    let in_use = |folder: &&String| {
        // Its folder is not there, or it was never checked out: git looks at this repository.
        let Ok(dir) = ask(&["-C", folder, "rev-parse", "--show-prefix", "--git-dir"]) else {
            return false;
        };
        let (prefix, dir) = dir.split_once('\n').unwrap_or_default();
        if !prefix.trim().is_empty() {
            return false;
        }
        // Its repository is in the folder itself, not in this one's.
        if dir.trim() == ".git" && brought.files.contains_key(&brought.key(folder)) {
            return true;
        }
        let status = [
            "-C",
            folder,
            "status",
            "--porcelain",
            "-z",
            "--no-renames",
            "--untracked-files=normal",
            "--ignored",
        ];
        // What can't be told counts as in use.
        ask(&status).map_or(true, |out| {
            (out.split('\0').filter_map(|line| line.get(3..)))
                .any(|path| !matches!(brought.way(&format!("{folder}/{path}")), Way::Clear))
        })
    };
    (brought.leaving.iter()).filter(in_use).cloned().collect()
}

/// The ignored files that `brought` would replace, but not those that are the same.
fn in_the_way(
    here: &Path,
    ask: &impl Fn(&[&str]) -> Result<String, String>,
    brought: &Brought,
) -> Result<Vec<String>, String> {
    let list = [
        "ls-files",
        "-z",
        "--others",
        "--ignored",
        "--exclude-standard",
    ];
    // Whole folders by their name alone: `node_modules` can hold a hundred thousand files.
    let all = ask(&[&list[..], &["--directory", "--"]].concat())?;
    let (mut found, mut same, mut within) = (Vec::new(), Vec::new(), Vec::new());
    for path in all.split('\0').filter(|p| !p.is_empty()) {
        match brought.way(path) {
            Way::Clear => {}
            Way::Same(object) => same.push((path.to_owned(), object)),
            Way::Blocks => found.push(path.to_owned()),
            Way::Within => within.push(path),
        }
    }
    for folder in within {
        let inside = ask(&[&["--literal-pathspecs"], &list[..], &["--", folder]].concat())?;
        // A name that isn't UTF-8 is not found by what is left of it here.
        if inside.is_empty() && folder.contains('\u{fffd}') {
            found.push(folder.to_owned());
        }
        for path in inside.split('\0').filter(|p| !p.is_empty()) {
            match brought.way(path) {
                Way::Clear => {}
                Way::Same(object) => same.push((path.to_owned(), object)),
                // A repository in it: git names it without what it holds.
                Way::Blocks | Way::Within => found.push(path.to_owned()),
            }
        }
    }
    // A folder of ignored files only is listed along with them.
    same.sort();
    same.dedup();
    for some in same.chunks(ASKED) {
        let paths: Vec<&str> = some.iter().map(|(path, _)| path.as_str()).collect();
        // One that can't be read fails the lot: those are looked at one by one.
        let ours = match ask(&[&["hash-object", "--"], &paths[..]].concat()) {
            Ok(out) => out.lines().map(str::to_owned).collect(),
            Err(_) => (paths.iter())
                .map(|path| ask(&["hash-object", "--", path]).unwrap_or_default())
                .map(|out| out.trim().to_owned())
                .collect::<Vec<_>>(),
        };
        for (i, (path, object)) in some.iter().enumerate() {
            // What a link leads to was hashed: the link is lost, whatever that holds.
            if object.is_empty()
                || ours.get(i) != Some(object)
                || crate::remote::try_is_link(&crate::remote::join(here, path)).unwrap_or(true)
            {
                found.push(path.clone());
            }
        }
    }
    found.sort();
    found.dedup();
    Ok(found)
}
