//! What speaks for one commit needing earlier ones: the files it changes that the target lacks,
//! who wrote the lines it changes and those beside them, and who introduced the names it uses.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use super::{Change, Clue, Limits, Written, symbols};
use crate::git;
use crate::insights::transform::{self, diff};

/// More names than this in one `git grep` would make its command line long.
const NAMES_AT_ONCE: usize = 200;
/// More ranges of a file than this aren't traced.
const MAX_RANGES: usize = 300;

/// The clues for `needing`, each with the index of the one of `earlier` it speaks for (oldest
/// first, all before it), and how many files weren't traced.
pub(super) fn of(
    repo: &Path,
    needing: &Change,
    earlier: &[Change],
    target: &str,
    limits: &Limits,
) -> Result<(Vec<(usize, Clue)>, usize), String> {
    let mut clues = Vec::new();
    let mut missed = 0;
    let hash = &needing.commit.hash;
    // A commit without a parent changes nothing that was there.
    if let Ok(parent) = git::resolve(repo, &format!("{hash}^")) {
        let index: HashMap<&str, usize> = earlier
            .iter()
            .enumerate()
            .map(|(i, c)| (c.commit.hash.as_str(), i))
            .collect();
        clues.extend(files(repo, hash, &parent, target, &index)?);
        let (lines, untraced) = lines(repo, hash, &parent, target, &index, limits)?;
        clues.extend(lines);
        missed = untraced;
    }
    clues.extend(names(repo, needing, earlier, target)?);
    Ok((clues, missed))
}

/// Who created the files that `hash` changes, moves or deletes and that the target lacks.
fn files(
    repo: &Path,
    hash: &str,
    parent: &str,
    target: &str,
    index: &HashMap<&str, usize>,
) -> Result<Vec<(usize, Clue)>, String> {
    // Without renames, a moved file is one deleted: its old name is what must be there.
    let changed = git::run(
        Some(repo),
        &[
            "diff-tree",
            "-r",
            "--no-renames",
            "--diff-filter=a",
            "--name-only",
            "-z",
            parent,
            hash,
            "--",
        ],
    )?;
    let mut clues = Vec::new();
    let changed: Vec<&str> = changed.split('\0').filter(|p| !p.is_empty()).collect();
    for some in changed.chunks(NAMES_AT_ONCE) {
        let mut args = vec!["ls-tree", "--full-tree", "--name-only", "-z", target, "--"];
        args.extend(some);
        let there = git::run(Some(repo), &args)?;
        let there: BTreeSet<&str> = there.split('\0').collect();
        for path in some.iter().filter(|p| !there.contains(*p)) {
            let created = git::run(
                Some(repo),
                &[
                    "--literal-pathspecs",
                    "log",
                    "--no-show-signature",
                    "-1",
                    "--format=%H",
                    "--diff-filter=A",
                    "--no-renames",
                    &format!("{target}..{parent}"),
                    "--",
                    path,
                ],
            )?;
            if let Some(&i) = index.get(created.trim()) {
                clues.push((
                    i,
                    Clue::File {
                        path: (*path).to_owned(),
                    },
                ));
            }
        }
    }
    Ok(clues)
}

/// The lines a change touches in one file, and those next to them; each in order, none
/// overlapping.
#[derive(Default)]
struct Touched {
    changed: BTreeSet<u32>,
    /// What is read: the changed ones with their neighbours.
    ranges: Vec<(u32, u32)>,
}

impl Touched {
    fn add(&mut self, start: u32, len: u32) {
        let (first, last) = if len == 0 {
            // Lines added after line `start` (none before the first).
            (start.max(1), start + 1)
        } else {
            self.changed.extend(start..start + len);
            (start.saturating_sub(1).max(1), start + len)
        };
        match self.ranges.last_mut() {
            Some(previous) if first <= previous.1 + 1 => previous.1 = previous.1.max(last),
            _ => self.ranges.push((first, last)),
        }
    }
}

/// The lines of a file that one commit wrote, among those read.
#[derive(Default)]
struct Wrote {
    changed: Vec<u32>,
    beside: Vec<u32>,
    then: String,
}

impl Wrote {
    fn clue(self, path: &str) -> Clue {
        let written = |lines: &[u32]| Written {
            path: path.to_owned(),
            lines: runs(lines),
            then: self.then.clone(),
        };
        if self.changed.is_empty() {
            Clue::Beside(written(&self.beside))
        } else {
            Clue::Lines(written(&self.changed))
        }
    }
}

/// Who wrote the lines that `hash` changes, and those beside them.
fn lines(
    repo: &Path,
    hash: &str,
    parent: &str,
    target: &str,
    index: &HashMap<&str, usize>,
    limits: &Limits,
) -> Result<(Vec<(usize, Clue)>, usize), String> {
    let read = diff::read(repo, parent, hash, &transform::Limits::default())?;
    let mut touched: BTreeMap<String, Touched> = BTreeMap::new();
    for hunk in read.hunks.into_iter().filter(|h| !h.old_path.is_empty()) {
        let file = touched.entry(hunk.old_path).or_default();
        file.add(hunk.old_start, hunk.old_len);
    }
    let mut untraced = read.too_large.len() + read.beyond + usize::from(read.hunks_cut);
    let range = format!("{target}..{parent}");
    let mut clues = Vec::new();
    for (n, (path, file)) in touched.into_iter().enumerate() {
        if n >= limits.max_files || file.ranges.len() > MAX_RANGES {
            untraced += 1;
            continue;
        }
        let blamed = match git::blame_ranges(repo, &range, &path, &file.ranges) {
            Ok(blamed) => blamed,
            // An empty file: there was no line to write.
            Err(e) if e.contains("has only 0 lines") => continue,
            Err(e) => return Err(e),
        };
        // Lines come in order, and only the last range may end before it says (at the end of
        // the file).
        let numbers = file.ranges.iter().flat_map(|&(a, b)| a..=b);
        let mut wrote: BTreeMap<usize, Wrote> = BTreeMap::new();
        for (line, number) in blamed.iter().zip(numbers) {
            if let Some(&i) = index.get(line.hash.as_str()) {
                let wrote = wrote.entry(i).or_default();
                wrote.then.clone_from(&line.file);
                if file.changed.contains(&number) {
                    wrote.changed.push(number);
                } else {
                    wrote.beside.push(number);
                }
            }
        }
        clues.extend(wrote.into_iter().map(|(i, wrote)| (i, wrote.clue(&path))));
    }
    Ok((clues, untraced))
}

/// Numbers in order, as ranges: 1 2 3 7 is 1-3, 7-7.
fn runs(numbers: &[u32]) -> Vec<(u32, u32)> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for &n in numbers {
        match runs.last_mut() {
            Some(last) if last.1 + 1 == n => last.1 = n,
            _ => runs.push((n, n)),
        }
    }
    runs
}

/// Who introduced the names that `needing` uses and that the target doesn't have anywhere.
fn names(
    repo: &Path,
    needing: &Change,
    earlier: &[Change],
    target: &str,
) -> Result<Vec<(usize, Clue)>, String> {
    let definers = symbols::definers(earlier.iter().map(|c| &c.names));
    let used: Vec<(&String, &(String, u32), usize)> = needing
        .names
        .used
        .iter()
        .filter_map(|(name, at)| Some((name, at, *definers.get(name.as_str())?)))
        .collect();
    let mut clues = Vec::new();
    let mut before: HashMap<usize, bool> = HashMap::new();
    for some in used.chunks(NAMES_AT_ONCE) {
        let there = there(repo, some.iter().map(|(name, ..)| name.as_str()), target)?;
        for &(name, used, i) in some.iter().filter(|(name, ..)| !there.contains(*name)) {
            let by = &earlier[i];
            // Of two branches merged, the one doesn't build on the other.
            let builds_on = *before
                .entry(i)
                .or_insert_with(|| git::is_ancestor(repo, &by.commit.hash, &needing.commit.hash));
            if let Some(defined) = by.names.added.get(name).filter(|_| builds_on) {
                clues.push((
                    i,
                    Clue::Symbol {
                        name: name.clone(),
                        used: used.clone(),
                        defined: defined.clone(),
                    },
                ));
            }
        }
    }
    Ok(clues)
}

/// Which of `names` are words anywhere in the files of `target`.
fn there<'a>(
    repo: &Path,
    names: impl Iterator<Item = &'a str>,
    target: &str,
) -> Result<BTreeSet<String>, String> {
    let mut args = vec![
        "grep",
        "-h",
        "-o",
        "-w",
        "-I",
        "-F",
        "--no-color",
        "--no-line-number",
        "--no-column",
        "--no-recurse-submodules",
    ];
    for name in names {
        args.extend(["-e", name]);
    }
    args.extend([target, "--", ":(top)"]);
    // 1: none of them.
    let out = git::run_ok_codes(Some(repo), &args, &[0, 1])?;
    Ok(out.lines().map(|l| l.trim().to_owned()).collect())
}
