//! What a definition is at the other revision: the same, changed, moved, not there, or one of
//! several that can't be told apart.
use super::{Definition, Kind};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Pair {
    /// The same text; it may be in another file or on another line.
    Same(Definition),
    Changed(Definition),
    /// No definition of this name and kind there.
    Missing,
    /// So many definitions there could be it.
    Ambiguous(usize),
}

/// Each of `ours` at the other revision. `renamed`: the path of a file here and there.
pub(super) fn pairs(
    ours: &[Definition],
    theirs: &[Definition],
    renamed: Option<(&str, &str)>,
) -> Vec<Pair> {
    let there = |path| match renamed {
        Some((here, there)) if here == path => there,
        _ => path,
    };
    let mut named: HashMap<&str, Vec<&Definition>> = HashMap::new();
    let mut in_file: HashMap<&str, Vec<&Definition>> = HashMap::new();
    // One that another of ours is, is not a second one's.
    let taken: HashSet<(&str, &str)> = ours
        .iter()
        .map(|own| (there(own.path.as_str()), own.qualified.as_str()))
        .collect();
    for d in theirs {
        named.entry(&d.qualified).or_default().push(d);
        in_file.entry(&d.path).or_default().push(d);
    }
    let free = |d: &&Definition| !taken.contains(&(d.path.as_str(), d.qualified.as_str()));
    ours.iter()
        .map(|own| {
            let path = there(own.path.as_str());
            let mut candidates = named
                .get(own.qualified.as_str())
                .cloned()
                .unwrap_or_default();
            candidates.retain(|d| alike(d.kind, own.kind));
            // In the same file; else moved to another one; else in the same file under another
            // type or module, whose name changed.
            if candidates.iter().any(|d| d.path == path) {
                candidates.retain(|d| d.path == path);
            } else {
                candidates.retain(free);
            }
            if candidates.is_empty() {
                candidates = in_file.get(path).cloned().unwrap_or_default();
                candidates.retain(|d| alike(d.kind, own.kind) && free(d));
            }
            choose(own, ours, &candidates)
        })
        .collect()
}

/// A function may lose its body or a variable become a constant and still be the same thing.
fn alike(a: Kind, b: Kind) -> bool {
    let class = |k| match k {
        Kind::Function | Kind::Declaration => 0,
        Kind::Type | Kind::Alias => 1,
        Kind::Constant | Kind::Variable => 2,
        Kind::Field => 3,
        Kind::Member => 4,
        Kind::Module => 5,
        Kind::Macro => 6,
        Kind::Local => 7,
    };
    class(a) == class(b)
}

fn choose(own: &Definition, ours: &[Definition], candidates: &[&Definition]) -> Pair {
    let paired = |d: &Definition| {
        if d.body == own.body {
            Pair::Same(d.clone())
        } else {
            Pair::Changed(d.clone())
        }
    };
    match candidates {
        [] => Pair::Missing,
        [only] => paired(only),
        // Overloads and `cfg` twins: the one with the same text, else by their order when none
        // was added or removed.
        several => {
            if let Some(same) = several.iter().find(|d| d.body == own.body) {
                return Pair::Same((*same).clone());
            }
            let twins: Vec<&Definition> = ours
                .iter()
                .filter(|o| {
                    o.path == own.path && o.qualified == own.qualified && alike(o.kind, own.kind)
                })
                .collect();
            let one_file = several.iter().all(|d| d.path == several[0].path);
            match twins.iter().position(|o| o.line == own.line) {
                Some(i) if one_file && twins.len() == several.len() => paired(several[i]),
                _ => Pair::Ambiguous(several.len()),
            }
        }
    }
}
