//! What `git reset --keep` would lose without a word: a file git ignores, where the commit it
//! goes to has one. Git keeps local changes and untracked files then, but not those, and has no
//! option to (`git checkout` has `--no-overwrite-ignore`).

use std::collections::{HashMap, HashSet};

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

    /// From what `git diff-tree` lists: `:<mode> <mode> <object> <object> A`, then the path.
    fn read(raw: &str, fold: bool) -> Self {
        let mut brought = Self {
            fold,
            files: HashMap::new(),
            folders: HashSet::new(),
            submodules: HashSet::new(),
        };
        let mut words = raw.split('\0');
        while let (Some(about), Some(path)) = (words.next(), words.next()) {
            let key = brought.key(path);
            for (at, _) in key.match_indices('/') {
                brought.folders.insert(key[..at].to_owned());
            }
            let mode = about.split(' ').nth(1).unwrap_or_default();
            if mode == "160000" {
                brought.submodules.insert(key);
                continue;
            }
            // A link is never what a plain file here holds.
            let plain = mode.starts_with("100");
            let object = about.split(' ').nth(3).filter(|_| plain);
            brought
                .files
                .insert(key, object.unwrap_or_default().to_owned());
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
fn target(op: &[String]) -> Option<(Option<&str>, &str)> {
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
pub(super) fn check(
    op: &[String],
    checkout: Option<&str>,
    mut run: impl FnMut(&[&str]) -> Result<String, String>,
) -> Result<(), String> {
    let Some((there, to)) = target(op) else {
        return Ok(());
    };
    let there = there.map_or_else(Vec::new, |folder| vec!["-C", folder]);
    let mut ask = |args: &[&str]| run(&[&there, args].concat());
    // Only what HEAD doesn't have can be ignored here.
    let raw = ask(&[
        "diff-tree",
        "-r",
        "-z",
        "--no-renames",
        "--diff-filter=A",
        "HEAD",
        to,
        "--",
    ])?;
    if raw.is_empty() {
        return Ok(());
    }
    let fold = ask(&["config", "--type=bool", "--get", "core.ignorecase"]);
    let brought = Brought::read(&raw, fold.is_ok_and(|v| v.trim() == "true"));
    let found = in_the_way(&mut ask, &brought)?;
    let refuses = |to: &str| {
        (found.iter()).all(|path| ask(&["cat-file", "-e", &format!("{to}:{path}")]).is_ok())
    };
    if found.is_empty() || checkout.is_some_and(refuses) {
        return Ok(());
    }
    let more = if found.len() > NAMED { ", …" } else { "" };
    let named = found[..found.len().min(NAMED)].join(", ");
    Err(crate::i18n::message(
        "repo-reset-ignored-in-the-way",
        &[
            ("count", found.len().into()),
            ("files", format!("{named}{more}").into()),
        ],
    ))
}

/// The ignored files that `brought` would replace, but not those that are the same.
fn in_the_way(
    ask: &mut impl FnMut(&[&str]) -> Result<String, String>,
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
            if object.is_empty() || ours.get(i) != Some(object) {
                found.push(path.clone());
            }
        }
    }
    found.sort();
    found.dedup();
    Ok(found)
}
