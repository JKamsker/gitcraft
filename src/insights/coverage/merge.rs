//! Several reports of one run read as one (a .NET solution writes one Cobertura file per test
//! project): a line ran as often as all of them say together.

use super::{FileCov, Report, normal};

/// The names `path` may stand for in a report made in `sources`: joined to each, or as it is
/// when they say nothing.
fn names(path: &str, sources: &[String]) -> Vec<String> {
    let joined: Vec<String> = sources
        .iter()
        .map(|s| normal(s).trim_end_matches('/').to_owned())
        .filter(|s| !s.is_empty() && s != ".")
        .map(|s| format!("{s}/{}", normal(path)))
        .collect();
    if joined.is_empty() {
        vec![path.to_owned()]
    } else {
        joined
    }
}

/// `parts` as one report, with each file in it once. Each part's file names are first joined to its own `<source>`
/// folders, so a relative name of one part is never looked for in another part's folder.
pub(super) fn merged(mut parts: Vec<Report>) -> Report {
    if let [one] = parts.as_slice() {
        let paths: std::collections::HashSet<&str> =
            one.files.iter().map(|f| f.path.as_str()).collect();
        if paths.len() == one.files.len() {
            return parts.remove(0);
        }
    }
    let mut out = Report {
        format: parts.first().map(|p| p.format).unwrap_or_default(),
        ..Report::default()
    };
    let mut at = std::collections::HashMap::<String, usize>::new();
    let mut named = std::collections::HashMap::<String, usize>::new();
    for part in parts {
        let tests: Vec<usize> = part
            .tests
            .iter()
            .map(|name| {
                *named.entry(name.clone()).or_insert_with(|| {
                    out.tests.push(name.clone());
                    out.tests.len() - 1
                })
            })
            .collect();
        for file in &part.files {
            for path in names(&file.path, &part.sources) {
                let index = *at.entry(path.clone()).or_insert_with(|| {
                    out.files.push(FileCov {
                        path,
                        ..FileCov::default()
                    });
                    out.files.len() - 1
                });
                let into = &mut out.files[index];
                for (&line, &hits) in &file.lines {
                    let total = into.lines.entry(line).or_default();
                    *total = total.saturating_add(hits);
                }
                for (test, lines) in &file.tests {
                    if let Some(&test) = tests.get(*test) {
                        into.tests.entry(test).or_default().extend(lines);
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::parse;
    use super::*;

    #[test]
    fn a_line_any_part_ran_is_covered() -> Result<(), String> {
        let one = parse(
            "a.info",
            "TN:x\nSF:src/a.rs\nDA:1,0\nDA:2,1\nend_of_record\n",
        )?;
        let two = parse(
            "b.info",
            "TN:y\nSF:src/a.rs\nDA:1,2\nDA:3,0\nend_of_record\n",
        )?;
        let all = merged(vec![one, two]);
        let (file, _) = all.file("src/a.rs", "/repo").ok_or("not found")?;
        assert_eq!(
            file.lines.iter().map(|(&n, &h)| (n, h)).collect::<Vec<_>>(),
            [(1, 2), (2, 1), (3, 0)]
        );
        assert_eq!(all.tests, ["x", "y"]);
        assert_eq!(
            file.tests.get(&1).map(|t| t.iter().copied().collect()),
            Some(vec![1])
        );
        Ok(())
    }

    #[test]
    fn same_named_files_of_two_projects_stay_apart() -> Result<(), String> {
        let part = |source: &str, hits: u32| {
            parse(
                "coverage.cobertura.xml",
                &format!(
                    "<coverage><sources><source>{source}</source></sources><packages><package>\
                     <classes><class filename=\"Program.cs\"><lines><line number=\"1\" \
                     hits=\"{hits}\"/></lines></class></classes></package></packages></coverage>"
                ),
            )
        };
        let all = merged(vec![part("/ci/repo/A/", 1)?, part("/ci/repo/B", 0)?]);
        let hits = |path: &str| {
            all.file(path, "/here")
                .and_then(|(f, _)| f.lines.get(&1).copied())
        };
        assert_eq!(hits("A/Program.cs"), Some(1));
        assert_eq!(hits("B/Program.cs"), Some(0));
        Ok(())
    }
}
