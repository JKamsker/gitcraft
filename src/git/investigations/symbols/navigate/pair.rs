//! What a definition is at the other revision: the same, changed, moved, not there, or one of
//! several that can't be told apart.
use super::{Definition, Kind};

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
    let there = |path: &str| match renamed {
        Some((here, there)) if here == path => there.to_owned(),
        _ => path.to_owned(),
    };
    ours.iter()
        .map(|own| {
            let path = there(&own.path);
            // One that another of ours is, is not this one.
            let free = |d: &&Definition| {
                !ours
                    .iter()
                    .any(|o| o.qualified == d.qualified && there(&o.path) == d.path)
            };
            let same = |d: &&Definition| alike(d.kind, own.kind) && d.qualified == own.qualified;
            let here: Vec<&Definition> = theirs
                .iter()
                .filter(same)
                .filter(|d| d.path == path)
                .collect();
            let named: Vec<&Definition> = theirs.iter().filter(same).filter(free).collect();
            // In the same file; else moved to another one; else in the same file under another
            // type or module, whose name changed.
            let candidates = if !here.is_empty() {
                here
            } else if !named.is_empty() {
                named
            } else {
                theirs
                    .iter()
                    .filter(|d| alike(d.kind, own.kind) && d.path == path)
                    .filter(free)
                    .collect()
            };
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
