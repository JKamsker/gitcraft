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
    let taken: HashSet<(&str, &str, u8)> = ours
        .iter()
        .map(|own| (there(&own.path), own.qualified.as_str(), class(own.kind)))
        .collect();
    for d in theirs {
        named.entry(&d.qualified).or_default().push(d);
        in_file.entry(&d.path).or_default().push(d);
    }
    let free =
        |d: &&Definition| !taken.contains(&(d.path.as_str(), d.qualified.as_str(), class(d.kind)));
    // Those that only their text or their order tells apart: overloads, `cfg` twins, and the
    // methods of several traits.
    let mut twins: HashMap<(&str, &str, u8), Vec<usize>> = HashMap::new();
    for (i, own) in ours.iter().enumerate() {
        let key = (own.path.as_str(), own.qualified.as_str(), class(own.kind));
        twins.entry(key).or_default().push(i);
    }
    let mut pairs = vec![Pair::Missing; ours.len()];
    for ((path, qualified, class_of), twins) in twins {
        let path = there(path);
        let alike = |d: &&Definition| class(d.kind) == class_of;
        let mut candidates = named.get(qualified).cloned().unwrap_or_default();
        candidates.retain(alike);
        // In the same file; else moved to another one; else in the same file under another
        // type or module, whose name changed.
        if candidates.iter().any(|d| d.path == path) {
            candidates.retain(|d| d.path == path);
        } else {
            candidates.retain(free);
        }
        if candidates.is_empty() {
            candidates = in_file.get(path).cloned().unwrap_or_default();
            candidates.retain(|d| alike(d) && free(d));
        }
        let own: Vec<_> = twins.iter().map(|i| &ours[*i]).collect();
        for (i, pair) in twins.into_iter().zip(choose(&own, &candidates)) {
            pairs[i] = pair;
        }
    }
    pairs
}

/// Of the same kind: a function may lose its body or a variable become a constant and still be
/// the same thing.
fn class(kind: Kind) -> u8 {
    match kind {
        Kind::Function | Kind::Declaration => 0,
        Kind::Type | Kind::Alias => 1,
        Kind::Constant | Kind::Variable => 2,
        Kind::Field => 3,
        Kind::Member => 4,
        Kind::Module => 5,
        Kind::Macro => 6,
        Kind::Local => 7,
    }
}

/// Each of the `twins` among the `candidates`: the one with the same text, else by their order
/// when as many of both are left, for then none was added or removed.
fn choose(twins: &[&Definition], candidates: &[&Definition]) -> Vec<Pair> {
    let mut same: HashMap<&str, Vec<&Definition>> = HashMap::new();
    for d in candidates {
        same.entry(&d.body).or_default().push(d);
    }
    let ours: HashSet<&str> = twins.iter().map(|own| own.body.as_str()).collect();
    let mut left = candidates.to_vec();
    left.retain(|d| !ours.contains(d.body.as_str()));
    let unmatched = twins
        .iter()
        .filter(|own| !same.contains_key(own.body.as_str()));
    let in_order = unmatched.count() == left.len() && left.iter().all(|d| d.path == left[0].path);
    let mut next = left.iter();
    let mut seen: HashMap<&str, usize> = HashMap::new();
    twins
        .iter()
        .map(|own| match same.get(own.body.as_str()) {
            // Copies in several files: it may have been any of them.
            Some(copies) if copies.iter().any(|d| d.path != copies[0].path) => {
                Pair::Ambiguous(copies.len())
            }
            Some(copies) => {
                let nth = seen.entry(&own.body).or_default();
                let copy = copies.get(*nth).unwrap_or(&copies[0]);
                *nth += 1;
                Pair::Same((*copy).clone())
            }
            None if left.is_empty() => Pair::Missing,
            None if in_order => next
                .next()
                .map_or(Pair::Missing, |d| Pair::Changed((*d).clone())),
            None => Pair::Ambiguous(left.len()),
        })
        .collect()
}
