//! One operation at a time in a tab: whatever takes the slot (`RepoTab::begin_op` and its kin,
//! which set `RepoTab::busy_op`) first looks whether it is free (#195). A starter that doesn't
//! would run over the operation under way, and its end would let go of a slot that isn't its
//! own. The scan reads the sources as text: it finds the starter that forgot to look, not one
//! whose look is wrong.

use std::collections::BTreeSet;
use std::path::Path;

/// What takes the slot.
const TAKES: [&str; 5] = [
    "busy_op = Some(",
    "begin_op(",
    "begin_op_at(",
    "begin_op_anew(",
    "hold_busy(",
];

/// Where the slot is taken by a function that leaves the look at it to those that call it: the
/// file and the function. Each function that calls it, in that file or beside it, has to look.
const LEFT_TO_CALLERS: [(&str, &str); 7] = [
    ("running/lifecycle.rs", "begin_op"),
    ("running/lifecycle.rs", "begin_op_at"),
    ("running/lifecycle.rs", "begin_op_anew"),
    ("running/lifecycle.rs", "hold_busy"),
    ("bundles.rs", "bundle_job"),
    ("forks/completion.rs", "approve_runs"),
    ("partial_stash/mod.rs", "stash_job"),
];

/// How a function looks at the slot before it takes it.
const LOOKS: [&str; 4] = [
    "busy_op.is_some()",
    "busy_op.is_none()",
    "= &self.busy_op",
    "refused_while_busy(",
];

/// The functions of a file, outside its tests: the name and the text of each.
fn functions(text: &str) -> Vec<(String, String)> {
    let mut found: Vec<(String, String)> = Vec::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        // A test module in the file ends what is looked at: they come last.
        if line.trim() == "#[cfg(test)]"
            && lines
                .peek()
                .is_some_and(|next| next.starts_with("mod ") && next.ends_with('{'))
        {
            break;
        }
        let code = line.split("//").next().unwrap_or_default();
        let name = code
            .split_once("fn ")
            .filter(|(before, _)| {
                before
                    .split_whitespace()
                    .all(|w| w.starts_with("pub") || w.starts_with("crate") || w.ends_with(')'))
            })
            .map(|(_, rest)| {
                rest.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            });
        if let Some(name) = name {
            found.push((name, String::new()));
        }
        if let Some((_, body)) = found.last_mut() {
            body.push_str(code);
            body.push('\n');
        }
    }
    found
}

fn sources(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> Result<(), String> {
    for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        // Tests set the slot up as they need it. `test_lane` and the like are no tests.
        let test = name == "tests"
            || name == "tests.rs"
            || name.starts_with("tests_")
            || name.ends_with("_tests")
            || name.ends_with("_tests.rs")
            || name.ends_with("_test_support.rs")
            || ["direct_tests", "test_support.rs", "palette_snapshot.rs"].contains(&&*name)
            || name == "lifetime_checks.rs";
        if test {
            continue;
        }
        if path.is_dir() {
            sources(&path, out)?;
        } else if name.ends_with(".rs") {
            out.push(path);
        }
    }
    Ok(())
}

#[test]
fn whatever_takes_the_operation_slot_first_looks_whether_it_is_free() -> Result<(), String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/repo");
    let mut files = Vec::new();
    sources(&root, &mut files)?;
    let looks = |text: &str| LOOKS.iter().any(|look| text.contains(look));
    let mut starters = 0;
    let mut unguarded = BTreeSet::new();
    let mut unguarded_calls = BTreeSet::new();
    for file in &files {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        let place = file.strip_prefix(&root).map_err(|e| e.to_string())?;
        let place = place.to_string_lossy().replace('\\', "/");
        for (name, body) in functions(&text) {
            // However it is wrapped.
            let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
            let taken = TAKES.iter().filter_map(|take| body.find(take)).min();
            if let Some(before) = taken.and_then(|at| body.get(..at)) {
                starters += TAKES.iter().map(|t| body.matches(t).count()).sum::<usize>();
                if !looks(before) {
                    unguarded.insert((place.clone(), name.clone()));
                }
            }
            if LEFT_TO_CALLERS.contains(&(&*place, &*name)) {
                continue;
            }
            for (_, starter) in LEFT_TO_CALLERS {
                if let Some((before, _)) = body.split_once(&format!("self.{starter}("))
                    && !looks(before)
                {
                    unguarded_calls.insert((place.clone(), name.clone(), starter));
                }
            }
        }
    }
    assert!(
        starters > 25,
        "only {starters} starters: is the scan still right?"
    );
    let listed: BTreeSet<_> = LEFT_TO_CALLERS
        .iter()
        .map(|(file, name)| ((*file).to_owned(), (*name).to_owned()))
        .collect();
    assert_eq!(
        unguarded, listed,
        "these take the slot without looking whether it is free: return early while it is \
         taken (saying so), or, if every caller does, add the function to LEFT_TO_CALLERS"
    );
    assert!(
        unguarded_calls.is_empty(),
        "these don't look whether the slot is free for the function they leave it to: \
         {unguarded_calls:?}"
    );
    Ok(())
}
