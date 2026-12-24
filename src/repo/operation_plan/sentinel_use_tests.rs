//! Only the typed model names a step's marker (#193). Producers build steps with
//! `OperationPlan` and everything else asks `Plan::decode` (or the questions in
//! `model_saved.rs`): a marker compared or written by hand elsewhere can disagree with both.
use super::scan;
use super::table::Sentinel;
use super::{INVENTORY, Role};
use crate::repo::operations::EXPECT_HTTPS_ROUTE;
use std::collections::BTreeSet;
use std::path::Path;

/// The files that may name any marker: the constants of the plan's own checks, the encoder, the
/// decoder and what they are built on.
const MODEL: [&str; 6] = [
    "src/repo/operation_plan/dispatch.rs",
    "src/repo/operation_plan/expectations.rs",
    "src/repo/operation_plan/model_decode.rs",
    "src/repo/operation_plan/model_encode.rs",
    "src/repo/operation_plan/model_encode_step.rs",
    "src/repo/operation_plan/model_saved.rs",
];

/// The files that look for a NUL-prefixed first word in something else than a step: a graph
/// row's stand-in hash.
const STAND_IN_HASHES: [&str; 3] = [
    "src/repo/graph_view/row/paint.rs",
    "src/repo/navigate.rs",
    "src/repo/palette/selection.rs",
];

/// Parts of `operation_plan/tests.rs`, whose names don't say that they are tests.
const TEST_PARTS: [&str; 2] = [
    "src/repo/operation_plan/routes.rs",
    "src/repo/operation_plan/short_rebase.rs",
];

const HOW_TO: &str = "Build the step with OperationPlan (src/repo/operation_plan/model_encode.rs), \
or ask what a saved step is with Plan::decode or a question of \
src/repo/operation_plan/model_saved.rs, instead of naming its marker here.";

/// `code` without its string literals and line comment: words in them name nothing.
fn code_only(line: &str) -> String {
    let mut out = String::new();
    let (mut chars, mut quoted) = (line.chars().peekable(), false);
    while let Some(c) = chars.next() {
        match c {
            '\\' if quoted => {
                chars.next();
            }
            '"' => quoted = !quoted,
            '/' if !quoted && chars.peek() == Some(&'/') => break,
            c if !quoted => out.push(c),
            _ => {}
        }
    }
    out
}

fn steps() -> impl Iterator<Item = &'static Sentinel> {
    INVENTORY.iter().filter(|s| s.role == Role::Step)
}

fn names<'a>(code: &'a str, constants: &BTreeSet<&str>) -> Option<&'a str> {
    code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .find(|word| constants.contains(word))
}

#[test]
fn only_the_typed_model_names_a_step_marker() -> Result<(), String> {
    let markers: BTreeSet<_> = steps().map(|s| s.constant).collect();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let values: BTreeSet<_> = steps().map(|s| s.value).collect();
    let mut wrong: Vec<_> = scan::scan(root)?
        .into_iter()
        .filter(|found| found.constant.is_none() && values.contains(found.value.as_str()))
        .filter(|found| !MODEL.contains(&found.file.as_str()))
        .map(|found| format!("  {}:{} {:?}", found.file, found.line, found.value))
        .collect();
    for (file, lines) in scan::production(root)? {
        let file = file.as_str();
        if MODEL.contains(&file) || TEST_PARTS.contains(&file) {
            continue;
        }
        // A file's own constant, a marker's declaration included, is its own to use.
        let own: BTreeSet<_> = lines
            .iter()
            .filter_map(|(_, line)| scan::constant_name(line.trim_start()))
            .collect();
        for (at, line) in &lines {
            let code = code_only(line);
            let marker = names(&code, &markers).filter(|name| !own.contains(*name));
            let nul = [r"('\0')", r"('\u{0}')", r#"("\0")"#, r#"("\u{0}")"#]
                .iter()
                .any(|nul| line.contains(&format!("starts_with{nul}")));
            // The one marker without a NUL, which that scan can't see.
            let route = line.contains(&format!("\"{EXPECT_HTTPS_ROUTE}\""))
                && scan::constant_name(line.trim_start()).is_none();
            if marker.is_some() || route || (nul && !STAND_IN_HASHES.contains(&file)) {
                wrong.push(format!("  {file}:{at} {}", line.trim()));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "A step marker is read or written by hand:\n{}\n{HOW_TO}",
        wrong.join("\n")
    );
    Ok(())
}

#[test]
fn every_exception_is_still_a_file() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    for file in [&MODEL[..], &STAND_IN_HASHES, &TEST_PARTS].concat() {
        assert!(root.join(file).is_file(), "{file} is gone: drop it here");
    }
}

#[test]
fn literals_and_comments_name_no_marker() {
    let markers = BTreeSet::from(["APPROVED"]);
    for (line, found) in [
        (r#""APPROVED" => "approved","#, false),
        ("// opaque APPROVED evidence", false),
        (r#"let a = "\"APPROVED"; // APPROVED"#, false),
        ("NOT_APPROVED == x", false),
        ("s == crate::push_preflight::APPROVED", true),
        (r#"vec!["x", APPROVED]"#, true),
    ] {
        assert_eq!(names(&code_only(line), &markers).is_some(), found, "{line}");
    }
}
