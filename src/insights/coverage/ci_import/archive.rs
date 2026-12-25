//! The coverage reports in an artifact's archive, picked by their file names. Nothing is
//! unpacked to a path the archive names: members are read into memory, within a budget.

use std::io::{Cursor, Read};

use super::super::read::read_sidecar;
use super::super::{Format, MAX_REPORT, SIDECAR, parse};

/// At most so many reports of one archive are taken (one per test project).
const MAX_REPORTS: usize = 64;
/// More `<source>` folders than any project has; each is tried for each file.
const MAX_SOURCES: usize = 64;
/// A `.sha` holds a line or two.
const MAX_SIDECAR: u64 = 4096;

/// A report of the archive.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    /// Its name in the archive.
    pub name: String,
    pub text: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Unpacked {
    /// All of one format.
    pub reports: Vec<Entry>,
    /// The commit the `.sha` files beside them record: another one than asked about, or, when
    /// each report has one that says so, that one.
    pub recorded: Option<String>,
    /// A `.sha` is there but names no commit, so nothing is known of its report.
    pub unusable: bool,
}

/// The format a file named so is taken for, if it looks like a coverage report.
fn format_of(name: &str) -> Option<Format> {
    let base = name.rsplit(['/', '\\']).next()?.to_ascii_lowercase();
    if base.ends_with(".lcov")
        || base.ends_with(".info") && (base.contains("lcov") || base.contains("coverage"))
    {
        return Some(Format::Lcov);
    }
    let xml = matches!(base.as_str(), "coverage.xml" | "cobertura.xml")
        || base.ends_with(".xml") && base.contains("cobertura");
    xml.then_some(Format::Cobertura)
}

/// The reports in the archive `bytes`: every lcov one, or without any every Cobertura one (the
/// two usually say the same, so they aren't added up). Files that don't read as a report, or
/// have no file in them, are left out.
pub(super) fn reports(bytes: &[u8], sha: &str) -> Result<Unpacked, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
    let mut names: Vec<String> = zip
        .file_names()
        .filter(|n| format_of(n).is_some())
        .map(str::to_owned)
        .collect();
    names.sort();
    let mut left = MAX_REPORT;
    let mut out = Unpacked::default();
    for format in [Format::Lcov, Format::Cobertura] {
        for name in names.iter().filter(|n| format_of(n) == Some(format)) {
            if out.reports.len() == MAX_REPORTS {
                return Err(format!("more than {MAX_REPORTS} coverage reports"));
            }
            let text = member(&mut zip, name, left)?;
            left -= text.len() as u64;
            let text = String::from_utf8_lossy(&text).into_owned();
            let Ok(report) = parse(name, &text) else {
                continue;
            };
            if report.sources.len() > MAX_SOURCES {
                return Err(format!("{name}: more than {MAX_SOURCES} source folders"));
            }
            if report.files.is_empty() {
                continue;
            }
            out.reports.push(Entry {
                name: name.clone(),
                text,
            });
        }
        if !out.reports.is_empty() {
            break;
        }
    }
    let mut recorded = Vec::new();
    for report in &out.reports {
        let name = format!("{}{SIDECAR}", report.name);
        if zip.index_for_name(&name).is_none() {
            continue;
        }
        let text = member(&mut zip, &name, MAX_SIDECAR).unwrap_or_default();
        match read_sidecar(&String::from_utf8_lossy(&text)) {
            Some(id) => recorded.push(id),
            None => out.unusable = true,
        }
    }
    // One that vouches for its own report says nothing of the others.
    let all = !out.unusable && recorded.len() == out.reports.len();
    let other = recorded.iter().find(|r| !sha.starts_with(r.as_str()));
    out.recorded = other.or(recorded.first().filter(|_| all)).cloned();
    Ok(out)
}

/// The member `name`, inflated, refused past `max` bytes whatever its header claims.
fn member(
    zip: &mut zip::ZipArchive<Cursor<&[u8]>>,
    name: &str,
    max: u64,
) -> Result<Vec<u8>, String> {
    let file = zip.by_name(name).map_err(|e| format!("{name}: {e}"))?;
    let mut bytes = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{name}: {e}"))?;
    if bytes.len() as u64 > max {
        return Err(format!("{name}: too big to read"));
    }
    Ok(bytes)
}
