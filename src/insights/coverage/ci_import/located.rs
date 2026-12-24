//! Which file of the commit each file of a report is. CI writes names of its own machine
//! (`/home/runner/work/app/app/src/lib.rs`), and a name's end can fit several files
//! (`src/lib.rs` is also the end of `crates/a/src/lib.rs`), so the names are settled together:
//! the folder the report was made in is the one under which most of them are files of the
//! commit. When several are, it takes the runner's usual checkout or the report's own folder to
//! tell. A name that isn't settled is left out, and what files it could have been is kept: what
//! another report of the same artifact says of them isn't all there is.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::super::{Report, normal};

/// The files of the commit, looked up by their whole path and by its end.
pub(super) struct Tracked<'a> {
    paths: HashSet<&'a str>,
    /// In the order of their letters from the last to the first.
    by_end: Vec<&'a str>,
    /// The most folders one is in.
    depth: usize,
}

impl<'a> Tracked<'a> {
    pub fn new(paths: &'a [String]) -> Self {
        let mut by_end: Vec<&str> = paths.iter().map(String::as_str).collect();
        by_end.sort_unstable_by(|a, b| a.bytes().rev().cmp(b.bytes().rev()));
        Self {
            paths: by_end.iter().copied().collect(),
            depth: paths
                .iter()
                .map(|p| p.matches('/').count())
                .max()
                .unwrap_or(0),
            by_end,
        }
    }

    /// The files whose path is `name`, or ends in it after a `/`.
    fn ending(&self, name: &str) -> impl Iterator<Item = &'a str> {
        let from = self
            .by_end
            .partition_point(|p| p.bytes().rev().lt(name.bytes().rev()));
        let (all, name) = (self.by_end.get(from..).unwrap_or_default(), name.to_owned());
        all.iter()
            .copied()
            .take_while({
                let name = name.clone();
                move |p| p.ends_with(&name)
            })
            .filter(move |p| {
                p.strip_suffix(&name)
                    .is_some_and(|f| f.is_empty() || f.ends_with('/'))
            })
    }
}

/// What is known of a report's names.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Located {
    /// The file of the commit each name is; those not here are none.
    pub files: BTreeMap<String, String>,
    /// The files of the commit a name that isn't settled could be.
    pub doubtful: BTreeSet<String>,
}

/// Where a report was made, against the commit's top folder.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    if sources.is_empty() || is_absolute(&path) {
        return vec![path];
    }
    sources.iter().map(|s| format!("{s}/{path}")).collect()
}

/// A file of the report: its name there, the names that may stand for, and every file of the
/// commit those would be, with the place each would be so from.
struct Named<'r, 'a> {
    raw: &'r str,
    names: Vec<String>,
    fits: Vec<(Place, &'a str)>,
}

fn named<'r, 'a>(raw: &'r str, sources: &[String], tracked: &Tracked<'a>) -> Named<'r, 'a> {
    let names = names(raw, sources);
    let mut fits = Vec::new();
    for name in &names {
        if !is_absolute(name) {
            fits.extend(tracked.ending(name).filter_map(|path| {
                Some((
                    Place::Folder(path.strip_suffix(name.as_str())?.to_owned()),
                    path,
                ))
            }));
            continue;
        }
        for (at, _) in name.rmatch_indices('/').take(tracked.depth + 1) {
            if let Some(path) = tracked.paths.get(&name[at + 1..]) {
                fits.push((Place::Top(name[..at].to_owned()), *path));
            }
        }
    }
    Named { raw, names, fits }
}

impl Named<'_, '_> {
    /// Whether it lies under `place`, a file of the commit or not.
    fn under(&self, place: &Place) -> bool {
        self.names.iter().any(|n| match place {
            Place::Top(top) => n
                .strip_prefix(top.as_str())
                .is_some_and(|rest| rest.starts_with('/')),
            Place::Folder(_) => !is_absolute(n),
        })
    }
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

/// The place, an absolute one or not, most of `files` are files of the commit from. Between
/// ones that fit as many, only one that something else speaks for: `known`. One nothing speaks
/// for also has to explain most of what lies under it, or it is a coincidence (a file of an
/// installed package named like one of the commit).
fn best(files: &[Named<'_, '_>], absolute: bool, known: &[Place]) -> Option<Place> {
    let mut votes = HashMap::<&Place, usize>::new();
    for file in files {
        let places: HashSet<&Place> = file.fits.iter().map(|(p, _)| p).collect();
        let of_kind = |p: &&Place| matches!(p, Place::Top(_)) == absolute;
        for place in places.into_iter().filter(of_kind) {
            *votes.entry(place).or_default() += 1;
        }
    }
    let spoken_for = || known.iter().find(|p| votes.contains_key(p)).cloned();
    let most = *votes.values().max()?;
    let tied: Vec<&Place> = votes
        .iter()
        .filter(|(_, n)| **n == most)
        .map(|(p, _)| *p)
        .collect();
    match tied.as_slice() {
        [one] => {
            let under = files.iter().filter(|f| f.under(one)).count();
            if known.contains(one) || most * 2 > under {
                Some((*one).clone())
            } else {
                spoken_for()
            }
        }
        many => known.iter().find(|p| many.contains(p)).cloned(),
    }
}

/// Settles the names in `report`. `at` is its own name in the archive, which can tell the
/// package it is of.
pub(super) fn located(report: &Report, at: &str, tracked: &Tracked<'_>) -> Located {
    let sources: Vec<String> = report
        .sources
        .iter()
        .map(|s| normal(s))
        // The top of a file system is a folder like any other: `/` and a name is absolute.
        .filter(|s| s.starts_with('/') || !matches!(s.trim_end_matches('/'), "" | "."))
        .map(|s| s.trim_end_matches('/').to_owned())
        .collect();
    let files: Vec<Named<'_, '_>> = report
        .files
        .iter()
        .map(|f| named(&f.path, &sources, tracked))
        .collect();
    // A report can be of several machines' runs, each with a checkout of its own.
    let mut tops: Vec<Place> = files
        .iter()
        .flat_map(|f| &f.names)
        .filter_map(|n| Some(Place::Top(checkout(n)?.to_owned())))
        .collect();
    tops.sort_unstable();
    tops.dedup();
    // The folders the report was in, the deepest first. That it is in the top one says nothing.
    let folders: Vec<Place> = at
        .rmatch_indices('/')
        .filter_map(|(end, _)| Some(Place::Folder(at.get(..=end)?.to_owned())))
        .collect();
    let top = best(&files, true, &tops);
    let folder = best(&files, false, &folders);
    let chosen =
        |p: &Place| Some(p) == top.as_ref() || Some(p) == folder.as_ref() || tops.contains(p);
    let relative = |p: &Place| matches!(p, Place::Folder(_));
    // Reports of several folders put into one: a relative name could be of any.
    let mixed = folder.is_some()
        && files.iter().any(|f| {
            f.fits.iter().any(|(p, _)| relative(p)) && !f.fits.iter().any(|(p, _)| chosen(p))
        });
    let mut out = Located::default();
    for file in &files {
        let mut paths: Vec<&str> = file
            .fits
            .iter()
            .filter(|(p, _)| chosen(p))
            .map(|(_, path)| *path)
            .collect();
        paths.sort_unstable();
        paths.dedup();
        let of_any = (mixed || report.repeated.contains(file.raw))
            && file.fits.len() > 1
            && file.fits.iter().any(|(p, _)| relative(p));
        match paths.as_slice() {
            [path] if !of_any => {
                out.files.insert(file.raw.to_owned(), (*path).to_owned());
            }
            // Outside the checkout, or not a file of the commit.
            [] if top.is_some() && !file.fits.iter().any(|(p, _)| relative(p)) => {}
            // Two sources with a file of that name, several folders, or no telling.
            _ => out
                .doubtful
                .extend(file.fits.iter().map(|(_, path)| (*path).to_owned())),
        }
    }
    out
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
        let located = located(&report, name, &Tracked::new(&tracked));
        Ok(located.files.into_iter().collect())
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
        let top = xml("<source>/</source>");
        assert_eq!(of(&top, &files[..1])?, pairs(&[]), "it is /m.py");
        Ok(())
    }

    #[test]
    fn reports_of_several_folders_put_together_settle_only_what_is_one_s() -> Result<(), String> {
        let files: Vec<String> = [
            "a/src/index.ts",
            "a/src/x.ts",
            "a/src/z.ts",
            "b/src/index.ts",
            "b/src/y.ts",
        ]
        .map(str::to_owned)
        .to_vec();
        let of = |names: &[&str]| -> Result<Located, String> {
            let report = parse("a.info", &lcov(names))?;
            Ok(located(&report, "lcov.info", &Tracked::new(&files)))
        };
        let both = of(&["src/index.ts", "src/x.ts", "src/z.ts", "src/y.ts"])?;
        let settled: Vec<&String> = both.files.values().collect();
        assert_eq!(settled, ["a/src/x.ts", "a/src/z.ts"]);
        let doubtful: Vec<&String> = both.doubtful.iter().collect();
        assert_eq!(doubtful, ["a/src/index.ts", "b/src/index.ts", "b/src/y.ts"]);
        // The smaller package's names are all the bigger one's too.
        let within = of(&["src/index.ts", "src/x.ts", "src/index.ts"])?;
        let settled: Vec<&String> = within.files.values().collect();
        assert_eq!(settled, ["a/src/x.ts"]);
        assert_eq!(within.doubtful.len(), 2);
        // Nothing tells which it is of: both may have more than another report says.
        let one = of(&["src/index.ts"])?;
        assert!(one.files.is_empty());
        assert_eq!(one.doubtful.len(), 2);
        Ok(())
    }

    #[test]
    fn a_file_two_packages_of_a_cobertura_report_name_could_be_of_either() -> Result<(), String> {
        let class = |file: &str, hits: u32| {
            format!(
                "<class filename=\"{file}\"><lines><line number=\"1\" hits=\"{hits}\"/></lines></class>"
            )
        };
        let xml = |packages: [String; 2]| {
            let packages = packages.map(|p| format!("<package><classes>{p}</classes></package>"));
            format!(
                "<coverage><packages>{}</packages></coverage>",
                packages.concat()
            )
        };
        let files = ["a/src/i.ts", "a/src/x.ts", "b/src/i.ts"];
        let (zero, x) = (class("src/i.ts", 0), class("src/x.ts", 1));
        let of_two = xml([zero.clone() + &x, class("src/i.ts", 1)]);
        assert_eq!(of(&of_two, &files)?, pairs(&[("src/x.ts", "a/src/x.ts")]));
        // Two classes of one package are of one file.
        let of_one = xml([zero.clone() + &x + &zero, String::new()]);
        assert_eq!(of(&of_one, &files)?.len(), 2);
        Ok(())
    }

    #[test]
    fn a_coincidence_is_not_the_checkout() -> Result<(), String> {
        let files = [
            "utils.py",
            "src/pkg/utils.py",
            "src/pkg/cli.py",
            "src/pkg/core.py",
        ];
        let installed = "/home/runner/work/r/r/.tox/py/site-packages/pkg";
        let names = ["utils.py", "cli.py", "core.py"].map(|n| format!("{installed}/{n}"));
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        assert_eq!(of(&lcov(&names), &files)?, pairs(&[]));
        // Nor of names that aren't.
        assert_eq!(
            of(&lcov(&["utils.py", "a.py", "b.py"]), &files[..1])?,
            pairs(&[])
        );
        // A file of the checkout itself still is one.
        let real = "/home/runner/work/r/r/src/pkg/cli.py";
        let names = [&names[..], &[real]].concat();
        assert_eq!(
            of(&lcov(&names), &files)?,
            pairs(&[(real, "src/pkg/cli.py")])
        );
        Ok(())
    }
}
