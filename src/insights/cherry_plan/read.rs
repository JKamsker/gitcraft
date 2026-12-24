//! Reading the commits between the target and the one picked, with the names each introduces.

use std::collections::HashMap;
use std::path::Path;

use super::symbols::{self, Names};
use super::{Brief, Change, Gap, Limits};
use crate::git;
use crate::insights::commits;
use crate::insights::transform::diff::{Listed, PLAIN, parse_numstat, parse_patch};

/// Nothing but NUL is sure not to be in a title.
const FORMAT: &str = "--format=%m%x00%H%x00%P%x00%an%x00%ct%x00%s";

/// What every `git log` here is started with: names as they are, a root commit's files, and
/// submodules compared (what the command line says of them isn't heeded for patch-ids).
const LOG: [&str; 9] = [
    "-c",
    "diff.ignoreSubmodules=none",
    "-c",
    "core.quotePath=false",
    "-c",
    "log.showRoot=true",
    "log",
    "--no-show-signature",
    "--encoding=UTF-8",
];

/// A commit as `git log --numstat -z` lists it.
struct Logged {
    /// `=`: the other side has the same change.
    mark: char,
    commit: Brief,
    parents: usize,
    files: Vec<Listed>,
}

fn parse_log(out: &str) -> Vec<Logged> {
    let mut tokens = out.split('\0').peekable();
    let mut found = Vec::new();
    while let Some(mark) = tokens.next() {
        let Some(mark) = mark.trim_start_matches('\n').chars().next() else {
            continue;
        };
        let mut field = || tokens.next().unwrap_or_default();
        let hash = field().to_owned();
        let parents = field().split_whitespace().count();
        let commit = Brief {
            hash,
            author: field().to_owned(),
            time: field().parse().unwrap_or(0),
            summary: field().to_owned(),
        };
        let mut files = Vec::new();
        while let Some(file) = tokens.next_if(|token| is_count(token)) {
            files.push(file);
            // A renamed file's names follow: the old one, then the new one.
            if file.ends_with('\t') {
                files.extend([tokens.next(), tokens.next()].into_iter().flatten());
            }
        }
        found.push(Logged {
            mark,
            commit,
            parents,
            files: parse_numstat(&files.join("\0")),
        });
    }
    found
}

/// Whether `token` starts a file as `--numstat` lists it: its lines added, and deleted.
fn is_count(token: &str) -> bool {
    let mut parts = token.trim_start_matches('\n').splitn(3, '\t');
    let mut count = || {
        let part = parts.next();
        part.is_some_and(|p| p == "-" || p.parse::<u32>().is_ok())
    };
    count() && count() && parts.next().is_some()
}

/// Whether a file has too many changed lines to be read for names.
fn is_large(file: &Listed, limits: &Limits) -> bool {
    file.lines.is_some_and(|n| n > limits.max_file_lines)
}

/// Reads the names off the patches of commits.
struct Reader<'a> {
    repo: &'a Path,
    /// By the commit's hash; none for one that Git says too much of.
    names: HashMap<String, Names>,
}

impl Reader<'_> {
    /// Reads `some`, less the files that match `without`.
    fn read(&mut self, some: &[&Logged], without: &[String]) -> Result<(), String> {
        let hashes: String = some
            .iter()
            .map(|c| format!("{}\n", c.commit.hash))
            .collect();
        let mut args = LOG.to_vec();
        args.extend(["--no-walk=unsorted", "--stdin", "-p", "-U0"]);
        args.extend(PLAIN);
        args.push("--format=%x1e%H");
        if !without.is_empty() {
            args.extend(["--", ":(top)"]);
            args.extend(without.iter().map(String::as_str));
        }
        let out = match git::run_input(Some(self.repo), &args, &hashes) {
            Ok(out) => out,
            Err(e) if commits::said_too_much(&e) => {
                if some.len() < 2 {
                    return Ok(());
                }
                let (these, those) = some.split_at(some.len() / 2);
                self.read(these, without)?;
                return self.read(those, without);
            }
            Err(e) => return Err(e),
        };
        // At a line's start, where nothing of a file or a name can be: a changed line may hold
        // the mark itself.
        for record in format!("\n{out}").split("\n\x1e").skip(1) {
            let (hash, patch) = record.split_once('\n').unwrap_or((record, ""));
            let hunks = parse_patch(patch, usize::MAX).0;
            self.names.insert(hash.to_owned(), symbols::read(&hunks));
        }
        Ok(())
    }
}

/// `logged` with the names each introduces and uses, without the files with more changed lines
/// than the limit.
fn changes(repo: &Path, logged: &[&Logged], limits: &Limits) -> Result<Vec<Change>, String> {
    let large = |f: &&Listed| is_large(f, limits);
    let mut reader = Reader {
        repo,
        names: HashMap::new(),
    };
    // Read by itself when a file is left out, which would be left out of the others too.
    let (whole, partly): (Vec<&Logged>, Vec<&Logged>) = logged
        .iter()
        .partition(|c| !c.files.iter().any(|f| large(&f)));
    // A few at a time: what they print is held at once.
    for some in whole.chunks(50) {
        reader.read(some, &[])?;
    }
    for one in partly {
        // By both its names, or a renamed one looks deleted.
        let without: Vec<String> = one
            .files
            .iter()
            .filter(large)
            .flat_map(|f| [Some(&f.path), f.old_path.as_ref()])
            .flatten()
            .map(|path| format!(":(exclude,top,literal){path}"))
            .collect();
        if !commits::too_long(without.iter().map(String::as_str)) {
            reader.read(&[one], &without)?;
        }
    }
    let change = |c: &&Logged| {
        let names = reader.names.remove(&c.commit.hash);
        let large = match names {
            Some(_) => c.files.iter().filter(large).count(),
            None => c.files.len(),
        };
        Change {
            commit: c.commit.clone(),
            names: names.unwrap_or_default(),
            same_there: c.mark == '=',
            large,
        }
    };
    Ok(logged.iter().map(change).collect())
}

/// The commit picked: refused when it is a merge, as which side to pick would have to be said.
pub(super) fn commit(repo: &Path, hash: &str, limits: &Limits) -> Result<Change, String> {
    let mut args = LOG.to_vec();
    args.extend(["-1", "--numstat", "-z"]);
    args.extend(PLAIN);
    args.extend([FORMAT, hash, "--"]);
    let logged = parse_log(&git::run(Some(repo), &args)?);
    let one = logged
        .first()
        .ok_or_else(|| crate::i18n::text("cherry-plan-error-unreadable").to_owned())?;
    if one.parents > 1 {
        return Err(crate::i18n::text("cherry-plan-error-merge").to_owned());
    }
    changes(repo, &[one], limits)?
        .pop()
        .ok_or_else(|| crate::i18n::text("cherry-plan-error-unreadable").to_owned())
}

/// The commits in between.
pub(super) struct Between {
    /// Oldest first, with those whose change the target has under another commit.
    pub changes: Vec<Change>,
    pub gaps: Vec<Gap>,
}

/// The commits before `picked` that aren't in `target`, merges left out.
pub(super) fn between(
    repo: &Path,
    picked: &str,
    target: &str,
    limits: &Limits,
) -> Result<Between, String> {
    let sides = format!("{target}...{picked}");
    let max = format!("-n{}", limits.max_commits.saturating_add(2));
    let mut args = LOG.to_vec();
    args.extend(["--topo-order", "--cherry-mark", "--right-only"]);
    args.extend(["--no-merges", &max, "--numstat", "-z"]);
    args.extend(PLAIN);
    args.extend([FORMAT, &sides, "--"]);
    let mut logged = parse_log(&git::run(Some(repo), &args)?);
    logged.retain(|c| c.commit.hash != picked);
    let mut lines = 0usize;
    let fit = logged
        .iter()
        .take(limits.max_commits)
        .take_while(|c| {
            let read = c.files.iter().filter_map(|f| f.lines);
            lines += read.filter(|n| *n <= limits.max_file_lines).sum::<u32>() as usize;
            lines <= limits.max_lines
        })
        .count();
    let mut gaps = Vec::new();
    if fit < logged.len() {
        gaps.push(Gap::Commits(fit));
        logged.truncate(fit);
    }
    let oldest_first: Vec<&Logged> = logged.iter().rev().collect();
    Ok(Between {
        changes: changes(repo, &oldest_first, limits)?,
        gaps,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_are_told_apart_whatever_is_in_a_title_or_a_name() {
        let out = "=\0h1\0p1 p2\0An\x1f\09\0t\x1e=\0\n1\t2\t\x1e>\0-\t-\t\x003\t4\told\0new\0>\0h2\0\0\
                   B\0x\0\0";
        let found = parse_log(out);
        assert_eq!(found.len(), 2);
        let (one, two) = (&found[0], &found[1]);
        assert_eq!((one.mark, one.parents, one.commit.time), ('=', 2, 9));
        assert_eq!(one.commit.summary, "t\x1e=");
        let files: Vec<(&str, Option<&str>)> = one
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.old_path.as_deref()))
            .collect();
        assert_eq!(files, [("\x1e>", None), ("new", Some("3\t4\told"))]);
        assert_eq!((two.mark, two.parents), ('>', 0));
        assert_eq!((two.commit.hash.as_str(), two.files.len()), ("h2", 0));
    }
}
