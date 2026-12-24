//! Which file of the commit each file of a report is. CI writes names of its own machine
//! (`/home/runner/work/app/app/src/lib.rs`), and a name's end can fit several files
//! (`src/lib.rs` is also the end of `crates/a/src/lib.rs`), so the names are settled together:
//! the folder the report was made in is the one under which most of them are files of the
//! commit. A name that is none under it is left out, so its lines are unknown.

use std::collections::{BTreeMap, HashMap, HashSet};

use super::super::{Report, normal};

/// The files of the commit, looked up by their whole path and by their last name.
pub(super) struct Tracked<'a> {
    paths: HashSet<&'a str>,
    by_name: HashMap<&'a str, Vec<&'a str>>,
}

impl<'a> Tracked<'a> {
    pub fn new(paths: &'a [String]) -> Self {
        let mut by_name = HashMap::<&str, Vec<&str>>::new();
        for path in paths {
            by_name.entry(last(path)).or_default().push(path);
        }
        Self {
            paths: paths.iter().map(String::as_str).collect(),
            by_name,
        }
    }
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Where a report was made, against the commit's top folder.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Place {
    /// Its absolute names start with this path of the top folder on that machine.
    Top(String),
    /// Its relative names are from this folder of the commit (`""`: the top).
    Folder(String),
}

fn is_absolute(name: &str) -> bool {
    name.starts_with('/') || name.get(1..2) == Some(":")
}

/// The names `path` may stand for: joined to each of the report's sources, or as it is.
fn names(path: &str, sources: &[String]) -> Vec<String> {
    let path = normal(path);
    let sources: Vec<String> = sources
        .iter()
        .map(|s| normal(s).trim_end_matches('/').to_owned())
        .filter(|s| !s.is_empty() && s != ".")
        .collect();
    if sources.is_empty() || is_absolute(&path) {
        return vec![path];
    }
    sources.iter().map(|s| format!("{s}/{path}")).collect()
}

/// Every place `name` would be a file of the commit from.
fn places(name: &str, tracked: &Tracked<'_>) -> Vec<Place> {
    let fits = tracked.by_name.get(last(name)).into_iter().flatten();
    fits.filter_map(|path| {
        if is_absolute(name) {
            let top = name.strip_suffix(path)?.strip_suffix('/')?;
            Some(Place::Top(top.to_owned()))
        } else {
            let folder = path.strip_suffix(name)?;
            (folder.is_empty() || folder.ends_with('/')).then(|| Place::Folder(folder.to_owned()))
        }
    })
    .collect()
}

/// The place most names fit. Between absolute ones that fit as many, the shortest: the longer
/// end of the names matches there. Between relative ones, the top, or none when that isn't one.
fn best(votes: &HashMap<Place, usize>, absolute: bool) -> Option<&Place> {
    let of_kind = || {
        votes
            .iter()
            .filter(|(p, _)| matches!(p, Place::Top(_)) == absolute)
    };
    let most = of_kind().map(|(_, n)| *n).max()?;
    let mut tied = of_kind().filter(|(_, n)| **n == most).map(|(p, _)| p);
    if absolute {
        return tied.min_by_key(|p| match p {
            Place::Top(top) => top.len(),
            Place::Folder(_) => usize::MAX,
        });
    }
    let tied: Vec<&Place> = tied.by_ref().collect();
    let top = Place::Folder(String::new());
    match tied.as_slice() {
        [one] => Some(one),
        many => many.iter().find(|p| ***p == top).copied(),
    }
}

/// The file of the commit each name in `report` is; those not here are none.
pub(super) fn located(report: &Report, tracked: &Tracked<'_>) -> BTreeMap<String, String> {
    let names: Vec<(&str, Vec<String>)> = report
        .files
        .iter()
        .map(|f| (f.path.as_str(), names(&f.path, &report.sources)))
        .collect();
    let mut votes = HashMap::<Place, usize>::new();
    for name in names.iter().flat_map(|(_, names)| names) {
        for place in places(name, tracked) {
            *votes.entry(place).or_default() += 1;
        }
    }
    let (top, folder) = (best(&votes, true), best(&votes, false));
    let path_of = |name: &String| {
        let path = if is_absolute(name) {
            let Some(Place::Top(top)) = top else {
                return None;
            };
            name.strip_prefix(top.as_str())?
                .strip_prefix('/')?
                .to_owned()
        } else {
            let Some(Place::Folder(folder)) = folder else {
                return None;
            };
            format!("{folder}{name}")
        };
        tracked.paths.contains(path.as_str()).then_some(path)
    };
    names
        .iter()
        .filter_map(|(raw, names)| {
            let mut paths: Vec<String> = names.iter().filter_map(path_of).collect();
            paths.sort();
            paths.dedup();
            // Two sources with a file of that name: it can't be told which was meant.
            let path = paths.pop().filter(|_| paths.is_empty())?;
            Some(((*raw).to_owned(), path))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::super::parse;
    use super::*;

    fn of(report: &str, tracked: &[&str]) -> Result<Vec<(String, String)>, String> {
        let tracked: Vec<String> = tracked.iter().map(|&t| t.to_owned()).collect();
        let report = parse(
            if report.starts_with('<') {
                "a.xml"
            } else {
                "a.info"
            },
            report,
        )?;
        Ok(located(&report, &Tracked::new(&tracked))
            .into_iter()
            .collect())
    }

    fn lcov(names: &[&str]) -> String {
        let one = |n: &&str| format!("SF:{n}\nDA:1,1\nend_of_record\n");
        names.iter().map(one).collect()
    }

    fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        let own = |(a, b): &(&str, &str)| ((*a).to_owned(), (*b).to_owned());
        expected.iter().map(own).collect()
    }

    #[test]
    fn a_name_that_ends_like_another_file_is_not_taken_for_it() -> Result<(), String> {
        let files = ["src/lib.rs", "crates/a/src/lib.rs", "src/main.rs"];
        let (inner, root) = ("/ci/r/r/crates/a/src/lib.rs", "/ci/r/r/src/lib.rs");
        assert_eq!(
            of(&lcov(&[inner, root]), &files)?,
            pairs(&[(inner, "crates/a/src/lib.rs"), (root, "src/lib.rs")])
        );
        // Alone, it is still the file it names in full; `src/lib.rs` has no coverage.
        assert_eq!(
            of(&lcov(&[inner]), &files)?,
            pairs(&[(inner, "crates/a/src/lib.rs")])
        );
        // Files that aren't the commit's (a dependency, a generated one) are left out.
        let windows = r"D:\a\r\r\src\main.rs";
        let other = "/cargo/registry/src/lib.rs";
        assert_eq!(
            of(&lcov(&[root, "/ci/r/r/src/main.rs", other]), &files)?,
            pairs(&[(root, "src/lib.rs"), ("/ci/r/r/src/main.rs", "src/main.rs")])
        );
        assert_eq!(
            of(&lcov(&[windows]), &files)?,
            pairs(&[(windows, "src/main.rs")])
        );
        Ok(())
    }

    #[test]
    fn relative_names_are_of_the_folder_that_explains_most_of_them() -> Result<(), String> {
        let files = [
            "src/i.ts",
            "a/src/i.ts",
            "a/src/x.ts",
            "b/src/i.ts",
            "b/src/y.ts",
        ];
        assert_eq!(
            of(&lcov(&["src/i.ts"]), &files)?,
            pairs(&[("src/i.ts", "src/i.ts")])
        );
        assert_eq!(
            of(&lcov(&["src/i.ts", "src/x.ts"]), &files)?,
            pairs(&[("src/i.ts", "a/src/i.ts"), ("src/x.ts", "a/src/x.ts")])
        );
        // Two packages fit as well: neither is taken.
        assert_eq!(of(&lcov(&["src/i.ts"]), &files[1..])?, pairs(&[]));
        Ok(())
    }

    #[test]
    fn a_cobertura_reports_sources_are_joined_to_its_names() -> Result<(), String> {
        let xml = |sources: &str| {
            format!(
                "<coverage><sources>{sources}</sources><packages><package><classes>\
                 <class filename=\"m.py\"><lines><line number=\"1\" hits=\"2\"/></lines></class>\
                 </classes></package></packages></coverage>"
            )
        };
        let files = ["app/m.py", "lib/m.py"];
        assert_eq!(
            of(&xml("<source>/ci/r/app</source>"), &files)?,
            pairs(&[("m.py", "app/m.py")])
        );
        let both = xml("<source>/ci/r/app</source><source>/ci/r/lib</source>");
        assert_eq!(of(&both, &files)?, pairs(&[]), "either may be meant");
        Ok(())
    }
}
