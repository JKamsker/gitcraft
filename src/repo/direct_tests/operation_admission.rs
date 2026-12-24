//! One operation at a time in a tab: whatever takes the slot (`RepoTab::busy_op`) first looks
//! whether it is free (#195). A starter that doesn't would run over the operation under way, and
//! its end would let go of a slot that isn't its own.

use std::collections::BTreeSet;
use std::path::Path;

/// Where the slot is taken by a function that leaves the look at it to those that call it: the
/// file, the function, and what does look, in which file.
const LEFT_TO_CALLERS: [(&str, &str, &str, &str); 3] = [
    ("bundles.rs", "bundle_job", "bundles.rs", "export_bundle"),
    (
        "forks/completion.rs",
        "approve_runs",
        "forks/mod.rs",
        "fork_act",
    ),
    (
        "partial_stash/mod.rs",
        "stash_job",
        "partial_stash/mod.rs",
        "stash",
    ),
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
        if name.contains("test") || ["palette_snapshot.rs", "lifetime_checks.rs"].contains(&&*name)
        {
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
    let mut starters = 0;
    let mut unguarded = BTreeSet::new();
    let mut looked = BTreeSet::new();
    for file in &files {
        let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
        let place = file.strip_prefix(&root).map_err(|e| e.to_string())?;
        let place = place.to_string_lossy().replace('\\', "/");
        for (name, body) in functions(&text) {
            let looks = |text: &str| LOOKS.iter().any(|look| text.contains(look));
            if looks(&body) {
                looked.insert((place.clone(), name.clone()));
            }
            if let Some((before, _)) = body.split_once("busy_op = Some(") {
                starters += 1;
                if !looks(before) {
                    unguarded.insert((place.clone(), name));
                }
            }
        }
    }
    assert!(
        starters > 25,
        "only {starters} starters: is the scan still right?"
    );
    let owned = |file: &str, name: &str| (file.to_owned(), name.to_owned());
    let listed: BTreeSet<_> = LEFT_TO_CALLERS
        .iter()
        .map(|(file, name, ..)| owned(file, name))
        .collect();
    assert_eq!(
        unguarded, listed,
        "these take `busy_op` without looking whether it is free: return early while it is \
         taken (saying so), or, if every caller does, add the function to LEFT_TO_CALLERS"
    );
    for (_, name, file, caller) in LEFT_TO_CALLERS {
        assert!(
            looked.contains(&owned(file, caller)),
            "{caller} ({file}) no longer looks at the slot for {name}"
        );
    }
    Ok(())
}
