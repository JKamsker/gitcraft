//! Reading the commits between the target and the one picked, with the names each introduces.

use std::collections::HashMap;
use std::path::Path;

use super::{Brief, Change, Gap, Limits, symbols};
use crate::git;
use crate::insights::transform::diff::{Hunk, Listed, PLAIN, parse_numstat, parse_patch};

/// Before each commit, and between its fields.
const RECORD: char = '\x1e';
const FIELD: char = '\x1f';

const FORMAT: &str = "--format=%x1e%m%x1f%H%x1f%P%x1f%an%x1f%ct%x1f%s";

/// What every `git log` here is started with: names as they are, and a root commit's files.
const LOG: [&str; 7] = [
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
    out.split(RECORD)
        .skip(1)
        .filter_map(|record| {
            let (head, files) = record.split_once('\0').unwrap_or((record, ""));
            let mut fields = head.trim_end_matches('\n').splitn(6, FIELD);
            let mark = fields.next()?.chars().next()?;
            let hash = fields.next()?.to_owned();
            let parents = fields.next()?.split_whitespace().count();
            Some(Logged {
                mark,
                commit: Brief {
                    hash,
                    author: fields.next()?.to_owned(),
                    time: fields.next()?.parse().unwrap_or(0),
                    summary: fields.next()?.to_owned(),
                },
                parents,
                files: parse_numstat(files),
            })
        })
        .collect()
}

/// The hunks of each of `commits`, by hash, without the files with more changed lines than the
/// limit.
fn patches(
    repo: &Path,
    commits: &[&Logged],
    limits: &Limits,
) -> Result<HashMap<String, Vec<Hunk>>, String> {
    let large = |f: &&Listed| f.lines.is_some_and(|n| n > limits.max_file_lines);
    let mut found = HashMap::new();
    // Read by itself when a file is left out, which would be left out of the others too.
    let (whole, partly): (Vec<&Logged>, Vec<&Logged>) = commits
        .iter()
        .partition(|c| !c.files.iter().any(|f| large(&f)));
    let mut read = |some: &[&Logged], without: &[String]| {
        let hashes: String = some
            .iter()
            .map(|c| format!("{}\n", c.commit.hash))
            .collect();
        let mut args = LOG.to_vec();
        args.extend([
            "--no-walk=unsorted",
            "--stdin",
            "-p",
            "-U0",
            "--no-textconv",
        ]);
        args.extend(PLAIN);
        args.push("--format=%x1e%H");
        if !without.is_empty() {
            args.extend(["--", ":(top)"]);
            args.extend(without.iter().map(String::as_str));
        }
        let out = git::run_input(Some(repo), &args, &hashes)?;
        // At a line's start: a changed line may hold the mark itself.
        for record in format!("\n{out}").split(&format!("\n{RECORD}")).skip(1) {
            let (hash, patch) = record.split_once('\n').unwrap_or((record, ""));
            let hunks = parse_patch(patch, usize::MAX).0;
            found.insert(hash.to_owned(), hunks);
        }
        Ok::<(), String>(())
    };
    // A few at a time: what they print is held at once.
    for some in whole.chunks(50) {
        read(some, &[])?;
    }
    for one in partly {
        let without: Vec<String> = one
            .files
            .iter()
            .filter(large)
            .map(|f| format!(":(exclude,top,literal){}", f.path))
            .collect();
        read(&[one], &without)?;
    }
    Ok(found)
}

fn changes(repo: &Path, logged: &[&Logged], limits: &Limits) -> Result<Vec<Change>, String> {
    let mut patches = patches(repo, logged, limits)?;
    Ok(logged
        .iter()
        .map(|c| Change {
            commit: c.commit.clone(),
            names: symbols::read(&patches.remove(&c.commit.hash).unwrap_or_default()),
        })
        .collect())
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
    /// Those the target lacks, oldest first.
    pub changes: Vec<Change>,
    pub already: usize,
    pub gaps: Vec<Gap>,
}

/// The commits before `picked` that `target` doesn't have, merges left out.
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
    let missing: Vec<&Logged> = logged.iter().rev().filter(|c| c.mark != '=').collect();
    let large = missing
        .iter()
        .flat_map(|c| &c.files)
        .filter(|f| f.lines.is_some_and(|n| n > limits.max_file_lines))
        .count();
    if large > 0 {
        gaps.push(Gap::LargeFiles(large));
    }
    Ok(Between {
        already: logged.len() - missing.len(),
        changes: changes(repo, &missing, limits)?,
        gaps,
    })
}
