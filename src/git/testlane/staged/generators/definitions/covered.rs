//! Which of the repository's files a consent covers: the scripts listed, and what the commands
//! run. A file they only read (a schema changes all the time) or write isn't covered. A shell's
//! text can't be read for certain, so whatever else they name is told to the user.

mod named;
mod operands;

use super::{Generator, Index, invalid, within};
use named::Named;
use std::collections::BTreeSet;

/// Extensions of files taken for data when a command names them without running them.
const DATA: [&str; 32] = [
    "avdl", "avsc", "capnp", "css", "csv", "fbs", "ftl", "g4", "gql", "graphql", "graphqls",
    "html", "idl", "json", "json5", "md", "mdx", "png", "po", "proto", "raml", "smithy", "sql",
    "svg", "thrift", "tsv", "txt", "webidl", "wsdl", "xsd", "yaml", "yml",
];

#[derive(Default)]
pub(super) struct Covered {
    pub files: BTreeSet<String>,
    /// The files and folders (with a `/` at their end) that the commands name and that aren't
    /// covered.
    pub open: BTreeSet<String>,
}

pub(super) fn covered(generators: &[Generator], index: &Index) -> Result<Covered, String> {
    let mut covered = Covered::default();
    let mut named = Named::default();
    for g in generators {
        for script in &g.scripts {
            let from = index.range(script.clone()..).map(|(path, _)| path);
            let same = from.take_while(|path| path.starts_with(script.as_str()));
            let mut files = same.filter(|path| within(path, script)).peekable();
            if files.peek().is_none() {
                return Err(invalid(&g.name, "generators-script-missing", script));
            }
            covered.files.extend(files.cloned());
        }
        named.read(&g.command);
        named.read(g.tool.as_ref().map_or("", |tool| &tool.check));
    }
    let outputs: Vec<&String> = generators.iter().flat_map(|g| &g.outputs).collect();
    let written = |path: &str| outputs.iter().any(|output| within(path, output));
    for (path, (mode, _)) in index {
        // In whatever letter case a filesystem finds it.
        let folded = path.to_lowercase();
        let (stem, end) = split_extension(&folded);
        let program = mode == "100755" || !DATA.contains(&end);
        let called = named.words.file(&folded) || named.stems.file(stem);
        if named.run.file(&folded)
            || named.builds(&folded)
            || (program && (named.runs_in(&folded) || (called && !written(path))))
        {
            covered.files.insert(path.clone());
        } else if called || (program && named.words.folder(stem)) {
            covered.open.insert(path.clone());
        }
    }
    covered.open.retain(|path| !covered.files.contains(path));
    // The folders named, unless all in them is covered or they are the outputs, shown anyway.
    let rest = index.keys().filter(|path| !covered.files.contains(*path));
    for path in rest {
        for (at, _) in path.match_indices('/') {
            let folder = &path[..at];
            if named.words.folder(&folder.to_lowercase()) && !outputs.iter().any(|o| *o == folder) {
                covered.open.insert(format!("{folder}/"));
            }
        }
    }
    if named.root {
        covered.open.insert("./".to_owned());
    }
    Ok(covered)
}

/// `path` without its extension, and that.
fn split_extension(path: &str) -> (&str, &str) {
    let name = path.rfind('/').map_or(0, |at| at + 1);
    path.rfind('.')
        .filter(|at| *at > name)
        .map_or((path, ""), |at| (&path[..at], &path[at + 1..]))
}
