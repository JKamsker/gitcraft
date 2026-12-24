//! Which file of the commit each file of a report is. CI writes names of its own machine
//! (`/home/runner/work/app/app/src/lib.rs`), and a name's end can fit several files
//! (`src/lib.rs` is also the end of `crates/a/src/lib.rs`), so the names are settled together:
//! the folder the report was made in is the one under which most of them are files of the
//! commit. When several are, it takes the runner's usual checkout or the report's own folder to
//! tell; without, none is taken. A name that is none under it is left out, so its lines are unknown.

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

/// The checkout GitHub's runners make, when `name` is in one: `…/work/<repo>/<repo>`
/// (`__w` in a container, `D:/a` on Windows).
fn checkout(name: &str) -> Option<&str> {
    let mut end = 0;
    let mut before = ["", "", ""];
    for part in name.split('/') {
        end += part.len();
        let [root, first, second] = before;
        if matches!(root, "work" | "_work" | "__w" | "a") && !first.is_empty() && first == second {
            return name.get(..end - part.len() - 1);
        }
        before = [first, second, part];
        end += 1;
    }
    None
}

/// The place most names fit. Between ones that fit as many, only one that something else speaks
/// for: `known`. Any other could give a file the coverage of another.
fn best(votes: &HashMap<Place, usize>, absolute: bool, known: &[Place]) -> Option<Place> {
    let of_kind = || {
        votes
            .iter()
            .filter(|(p, _)| matches!(p, Place::Top(_)) == absolute)
    };
    let most = of_kind().map(|(_, n)| *n).max()?;
    let tied: Vec<&Place> = of_kind()
        .filter(|(_, n)| **n == most)
        .map(|(p, _)| p)
        .collect();
    match tied.as_slice() {
        [one] => Some((*one).clone()),
        many => known.iter().find(|p| many.contains(p)).cloned(),
    }
}

/// The file of the commit each name in `report` is; those not here are none. `at` is the
/// report's own name in the archive, which can tell the package it is of.
pub(super) fn located(
    report: &Report,
    at: &str,
    tracked: &Tracked<'_>,
) -> BTreeMap<String, String> {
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
    let all = || names.iter().flat_map(|(_, names)| names);
    let tops: Vec<Place> = all()
        .find_map(|n| checkout(n))
        .map(|top| Place::Top(top.to_owned()))
        .into_iter()
        .collect();
    // The folders the report was in, the deepest first. That it is in the top one says nothing.
    let folders: Vec<Place> = at
        .rmatch_indices('/')
        .filter_map(|(end, _)| Some(Place::Folder(at.get(..=end)?.to_owned())))
        .collect();
    let (top, folder) = (best(&votes, true, &tops), best(&votes, false, &folders));
    let path_of = |name: &String| {
        let path = if is_absolute(name) {
            let Some(Place::Top(top)) = &top else {
                return None;
            };
            name.strip_prefix(top.as_str())?
                .strip_prefix('/')?
                .to_owned()
        } else {
            let Some(Place::Folder(folder)) = &folder else {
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
        at("coverage/lcov.info", report, tracked)
    }

    fn at(name: &str, report: &str, tracked: &[&str]) -> Result<Vec<(String, String)>, String> {
        let tracked: Vec<String> = tracked.iter().map(|&t| t.to_owned()).collect();
        let report = parse(
            if report.starts_with('<') {
                "a.xml"
            } else {
                "a.info"
            },
            report,
        )?;
        Ok(located(&report, name, &Tracked::new(&tracked))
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
        // Alone, it could be either, unless the runner's checkout is known.
        assert_eq!(of(&lcov(&[inner]), &files)?, pairs(&[]));
        for top in ["/home/runner/work/r/r", "/__w/r/r", r"D:\a\r\r"] {
            let name = format!("{top}/crates/a/src/lib.rs");
            assert_eq!(
                of(&lcov(&[&name]), &files)?,
                pairs(&[(&name, "crates/a/src/lib.rs")])
            );
        }
        // A folder named like the repository.
        let name = "/home/runner/work/app/app/src/m.py";
        let twins = ["src/m.py", "app/src/m.py"];
        assert_eq!(of(&lcov(&[name]), &twins)?, pairs(&[(name, "src/m.py")]));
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
        // Every package's fits: none is taken, unless the report was in one's folder.
        let one = lcov(&["src/i.ts"]);
        assert_eq!(of(&one, &files)?, pairs(&[]));
        assert_eq!(
            at("b/coverage/lcov.info", &one, &files)?,
            pairs(&[("src/i.ts", "b/src/i.ts")])
        );
        let root = lcov(&["src/i.ts", "src/r.ts"]);
        let mut more = files.to_vec();
        more.push("src/r.ts");
        assert_eq!(
            of(&root, &more)?,
            pairs(&[("src/i.ts", "src/i.ts"), ("src/r.ts", "src/r.ts")])
        );
        assert_eq!(
            of(&lcov(&["src/i.ts", "src/x.ts"]), &files)?,
            pairs(&[("src/i.ts", "a/src/i.ts"), ("src/x.ts", "a/src/x.ts")])
        );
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
