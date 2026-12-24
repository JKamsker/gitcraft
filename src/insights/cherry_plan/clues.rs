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
        let span = Span {
            repo,
            hash,
            parent: &parent,
            target,
            index,
        };
        let changed = changed(&span)?;
        clues.extend(files(&span, &changed)?);
        let (lines, untraced) = lines(&span, &changed, limits)?;
        clues.extend(lines);
        missed = untraced;
    }
    clues.extend(names(repo, needing, earlier, target)?);
    Ok((clues, missed))
}

/// A commit and what it is compared with: its parent, the target, and the earlier commits.
struct Span<'a> {
    repo: &'a Path,
    hash: &'a str,
    parent: &'a str,
    target: &'a str,
    index: HashMap<&'a str, usize>,
}

impl Span<'_> {
    /// The latest of the earlier commits that changed `path`, in a way `filter` asks for.
    fn latest(&self, path: &str, filter: &str) -> Result<Option<usize>, String> {
        let range = format!("{}..{}", self.target, self.parent);
        let args = [
            "--literal-pathspecs",
            "-c",
            "log.follow=false",
            "log",
            "--no-show-signature",
            "-1",
            "--format=%H",
            filter,
            "--no-merges",
            "--no-renames",
            "--ignore-submodules=none",
            &range,
            "--",
            path,
        ];
        let hash = git::run(Some(self.repo), &args)?;
        Ok(self.index.get(hash.trim()).copied())
    }
}

/// A file that was there before the change, and whether it is a submodule.
struct Before {
    path: String,
    submodule: bool,
}

/// The files that a commit changes, moves or deletes.
fn changed(span: &Span) -> Result<Vec<Before>, String> {
    // Without renames, a moved file is one deleted: its old name is what must be there.
    let args = [
        "diff-tree",
        "-r",
        "--raw",
        "--no-renames",
        "--ignore-submodules=none",
        "--diff-filter=a",
        "-z",
        span.parent,
        span.hash,
        "--",
    ];
    let out = git::run(Some(span.repo), &args)?;
    let mut fields = out.split('\0');
    let mut changed = Vec::new();
    // `:<mode before> <mode after> <blob> <blob> <letter>`, then the name.
    while let (Some(modes), Some(path)) = (fields.next(), fields.next()) {
        changed.push(Before {
            path: path.to_owned(),
            submodule: modes.starts_with(":160000 "),
        });
    }
    Ok(changed)
}

/// Who created the files `changed` that the target lacks.
fn files(span: &Span, changed: &[Before]) -> Result<Vec<(usize, Clue)>, String> {
    let mut clues = Vec::new();
    for some in changed.chunks(NAMES_AT_ONCE) {
        let mut args = vec![
            "--literal-pathspecs",
            "ls-tree",
            "--full-tree",
            "--name-only",
            "-z",
            span.target,
            "--",
        ];
        args.extend(some.iter().map(|f| f.path.as_str()));
        let there = git::run(Some(span.repo), &args)?;
        let there: BTreeSet<&str> = there.split('\0').collect();
        for file in some.iter().filter(|f| !there.contains(f.path.as_str())) {
            if let Some(i) = span.latest(&file.path, "--diff-filter=A")? {
                let path = file.path.clone();
                clues.push((i, Clue::File { path }));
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

    /// Which of the earlier commits in `index` wrote what, `blamed` being the lines read.
    fn wrote(
        &self,
        blamed: &[git::BlameLine],
        index: &HashMap<&str, usize>,
    ) -> BTreeMap<usize, Wrote> {
        // Lines come in order, and only the last range may end before it says (at the end of
        // the file).
        let numbers = self.ranges.iter().flat_map(|&(a, b)| a..=b);
        let mut wrote: BTreeMap<usize, Wrote> = BTreeMap::new();
        for (line, number) in blamed.iter().zip(numbers) {
            if let Some(&i) = index.get(line.hash.as_str()) {
                let wrote = wrote.entry(i).or_default();
                wrote.then.clone_from(&line.file);
                if self.changed.contains(&number) {
                    wrote.changed.push(number);
                } else {
                    wrote.beside.push(number);
                }
            }
        }
        wrote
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

/// Who wrote the lines that a commit changes, and those beside them; of a file without lines (a
/// binary one, a submodule), who changed it last. And how many files that wasn't told of.
fn lines(
    span: &Span,
    changed: &[Before],
    limits: &Limits,
) -> Result<(Vec<(usize, Clue)>, usize), String> {
    let all = transform::Limits::default();
    let read = diff::read(span.repo, span.parent, span.hash, &all)?;
    let submodules = changed.iter().filter(|f| f.submodule);
    let whole: BTreeSet<&str> = submodules
        .map(|f| f.path.as_str())
        .chain(read.binaries.iter().map(String::as_str))
        .collect();
    let mut untraced = read.too_large.len() + read.beyond + usize::from(read.hunks_cut);
    untraced += whole.len().saturating_sub(limits.max_files);
    let mut clues = Vec::new();
    for path in whole.iter().take(limits.max_files) {
        if let Some(i) = span.latest(path, "--diff-filter=ADMT")? {
            let path = (*path).to_owned();
            clues.push((i, Clue::Whole { path }));
        }
    }
    let mut touched: BTreeMap<String, Touched> = BTreeMap::new();
    for hunk in read.hunks {
        if !hunk.old_path.is_empty() && !whole.contains(hunk.old_path.as_str()) {
            let file = touched.entry(hunk.old_path).or_default();
            file.add(hunk.old_start, hunk.old_len);
        }
    }
    let range = format!("{}..{}", span.target, span.parent);
    for (n, (path, file)) in touched.into_iter().enumerate() {
        if n >= limits.max_files || file.ranges.len() > MAX_RANGES {
            untraced += 1;
            continue;
        }
        let blamed = match git::blame_ranges(span.repo, &range, &path, &file.ranges) {
            Ok(blamed) => blamed,
            // An empty file: there was no line to write.
            Err(e) if e.contains("has only 0 lines") => continue,
            Err(_) => {
                untraced += 1;
                continue;
            }
        };
        let wrote = file.wrote(&blamed, &span.index);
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
