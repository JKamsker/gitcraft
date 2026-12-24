//! Asking Git about commits for the planner and the ledger. What a commit says is its author's:
//! a title may hold any character but NUL, so NUL alone separates what is read. And a question
//! that couldn't be asked is an error here, never a "no".

use std::path::Path;

use super::cherry_plan::Brief;
use crate::git;

/// So much is put on one command line: Windows takes 32,767 characters.
const MAX_ARGUMENTS: usize = 16_000;

/// The commits `git log args` lists.
pub(super) fn log(repo: &Path, args: &[&str]) -> Result<Vec<Brief>, String> {
    let marked = marked(repo, args)?;
    Ok(marked.into_iter().map(|(_, commit)| commit).collect())
}

/// The commits `git log args` lists, each with Git's mark: `=` is one the other side has the
/// same change of, with `--cherry-mark`.
pub(super) fn marked(repo: &Path, args: &[&str]) -> Result<Vec<(char, Brief)>, String> {
    let records = records(repo, "--format=%m%H%x00%an%x00%ct%x00%s", args)?;
    let mut fields = records.split('\0');
    let mut found = Vec::new();
    while let (Some(commit), Some(author), Some(time), Some(summary)) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    {
        let mut hash = commit.chars();
        let mark = hash.next().unwrap_or('>');
        let commit = Brief {
            hash: hash.as_str().to_owned(),
            author: author.to_owned(),
            time: time.parse().unwrap_or(0),
            summary: summary.to_owned(),
        };
        found.push((mark, commit));
    }
    Ok(found)
}

/// The commits `git log args` lists, each with its whole message.
pub(super) fn messages(repo: &Path, args: &[&str]) -> Result<Vec<(String, String)>, String> {
    let records = records(repo, "--format=%H%x00%B", args)?;
    let mut fields = records.split('\0');
    let mut found = Vec::new();
    while let (Some(hash), Some(message)) = (fields.next(), fields.next()) {
        found.push((hash.to_owned(), message.to_owned()));
    }
    Ok(found)
}

fn records(repo: &Path, format: &str, args: &[&str]) -> Result<String, String> {
    let mut all = vec![
        "--literal-pathspecs",
        "log",
        "--no-show-signature",
        "--encoding=UTF-8",
        "-z",
        format,
    ];
    all.extend(args);
    git::run(Some(repo), &all)
}

/// Whether `text` is a commit's full hash.
pub(super) fn is_hash(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The commit `rev` is; `None` when there is none.
pub(super) fn resolve(repo: &Path, rev: &str) -> Result<Option<String>, String> {
    if rev.starts_with('-') {
        return Ok(None);
    }
    let rev = format!("{rev}^{{commit}}");
    // 1: no such commit.
    let ask = ["rev-parse", "--verify", "-q", &rev];
    let out = git::run_ok_codes(Some(repo), &ask, &[0, 1])?;
    let hash = out.trim();
    Ok(is_hash(hash).then(|| hash.to_owned()))
}

/// Whether `commit` is `of` or in its history.
pub(super) fn is_in(repo: &Path, commit: &str, of: &str) -> Result<bool, String> {
    let ask = ["merge-base", "--is-ancestor", commit, of];
    let (code, _) = git::run_code(Some(repo), &ask, &[0, 1])?;
    Ok(code == 0)
}

/// Whether the history was fetched only in part (`git clone --depth`): the oldest commits there
/// look like ones that add every file.
pub(super) fn is_shallow(repo: &Path) -> Result<bool, String> {
    let out = git::run(Some(repo), &["rev-parse", "--is-shallow-repository"])?;
    Ok(out.trim() == "true")
}

/// Whether Git was stopped because it said more than is kept of a program's output.
pub(super) fn said_too_much(error: &str) -> bool {
    error.contains("capture limit")
}

/// Whether `words` are too long together for one command line.
pub(super) fn too_long<'a>(words: impl IntoIterator<Item = &'a str>) -> bool {
    words.into_iter().map(|w| w.len() + 3).sum::<usize>() > MAX_ARGUMENTS
}

/// `items` in runs of at most `max`, the words of each run fitting on one command line.
pub(super) fn runs<T>(items: &[T], max: usize, word: impl Fn(&T) -> &str) -> Vec<&[T]> {
    let mut runs = Vec::new();
    let (mut from, mut length) = (0, 0);
    for (i, item) in items.iter().enumerate() {
        let one = word(item).len() + 3;
        if i > from && (i - from == max || length + one > MAX_ARGUMENTS) {
            runs.push(&items[from..i]);
            (from, length) = (i, 0);
        }
        length += one;
    }
    if from < items.len() {
        runs.push(&items[from..]);
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::fixture::Repo;

    #[test]
    fn a_title_cannot_pass_for_another_commit() -> Result<(), String> {
        let repo = Repo::new("commits-forged")?;
        repo.commit("base", &[("a.txt", Some("a\n"))])?;
        let title = "Tidy\u{1e}--output=a.txt\u{1f}Alice\u{1f}1\u{1f}Tidy";
        let forged = repo.commit(title, &[("a.txt", Some("b\n"))])?;
        let found = log(repo.path(), &["-1", &forged, "--"])?;
        assert_eq!(found.len(), 1);
        assert_eq!(
            (&found[0].hash, found[0].summary.as_str()),
            (&forged, title)
        );
        let all = messages(repo.path(), &["main", "--"])?;
        assert_eq!((all.len(), &all[0].0), (2, &forged));
        Ok(())
    }

    #[test]
    fn a_question_that_failed_is_no_answer() -> Result<(), String> {
        let repo = Repo::new("commits-asked")?;
        let one = repo.commit("one", &[("a.txt", Some("a\n"))])?;
        let two = repo.commit("two", &[("a.txt", Some("b\n"))])?;
        let path = repo.path();
        assert_eq!(resolve(path, &two[..9])?, Some(two.clone()));
        for none in ["nowhere", "--all", &"1".repeat(40)] {
            assert_eq!(resolve(path, none)?, None);
        }
        assert!(is_in(path, &one, &two)? && !is_in(path, &two, &one)?);
        assert!(is_in(path, &"1".repeat(40), &two).is_err());
        assert!(!is_shallow(path)?);
        let nowhere = path.join("nowhere");
        assert!(resolve(&nowhere, "HEAD").is_err() && is_shallow(&nowhere).is_err());
        Ok(())
    }

    #[test]
    fn long_command_lines_are_split() {
        let words: Vec<String> = (0..5).map(|_| "x".repeat(6000)).collect();
        let lengths = |max| -> Vec<usize> {
            let runs = runs(&words, max, |w| w.as_str());
            runs.iter().map(|r| r.len()).collect()
        };
        assert_eq!(lengths(9), [2, 2, 1]);
        assert_eq!(lengths(1), [1; 5]);
        assert!(too_long(words.iter().map(String::as_str)));
        assert!(runs(&[] as &[String], 3, |w| w.as_str()).is_empty());
    }
}
