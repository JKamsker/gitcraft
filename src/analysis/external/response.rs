//! What an analyzer answered: read strictly, since it decides what is said of which line.
//! Fields it doesn't know are ignored, so later minor additions don't break older gitcrafts;
//! anything else out of order refuses the whole answer.

use serde::Deserialize;

use super::{Annotation, Failure, PROTOCOL, Report, Revisions, Severity, Side, Summary, VERSION};

const MAX_ANNOTATIONS: usize = 5000;
const MAX_SUMMARIES: usize = 20;
/// Longer texts are cut, in characters.
const MAX_MESSAGE: usize = 2000;
const MAX_TEXT: usize = 8000;
const MAX_NAME: usize = 200;

#[derive(Deserialize)]
struct Response {
    /// Asked for even when `null`, so that leaving it out isn't taken for a root commit.
    #[serde(deserialize_with = "Option::deserialize")]
    base: Option<String>,
    head: String,
    status: Status,
    /// Why, for the statuses but `ok`.
    #[serde(default)]
    message: String,
    #[serde(default)]
    tool: Option<Tool>,
    #[serde(default)]
    summaries: Vec<RawSummary>,
    #[serde(default)]
    annotations: Vec<RawAnnotation>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Status {
    Ok,
    Unsupported,
    Error,
}

#[derive(Deserialize)]
struct Tool {
    name: String,
    #[serde(default)]
    version: String,
}

#[derive(Deserialize)]
struct RawSummary {
    title: String,
    #[serde(default)]
    text: String,
}

#[derive(Deserialize)]
struct RawAnnotation {
    path: String,
    #[serde(default)]
    side: Side,
    line: u32,
    #[serde(default)]
    end_line: Option<u32>,
    severity: Severity,
    #[serde(default)]
    rule: Option<String>,
    message: String,
    #[serde(default)]
    link: Option<String>,
}

/// The version is read first and by itself: another version's answer may have another shape.
#[derive(Deserialize)]
struct Envelope {
    protocol: String,
    version: u32,
}

/// A character that isn't shown, or changes how those around it are (a control character, one
/// without width, a change of the writing direction).
pub(super) fn unshown(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{2060}'..='\u{206f}' | '\u{feff}' | '\u{202a}'..='\u{202e}' | '\u{61c}' | '\u{180e}' | '\u{e0000}'..='\u{e007f}')
}

/// `text` as it may be shown: lines kept, unshown characters gone, at most `max` characters.
pub(super) fn shown(text: &str, max: usize) -> String {
    let mut kept = text
        .trim()
        .chars()
        .map(|c| if c == '\t' { ' ' } else { c })
        .filter(|&c| c == '\n' || !unshown(c));
    let mut out: String = kept.by_ref().take(max).collect();
    if kept.next().is_some() {
        out.push('…');
    }
    out
}

/// `text` in one line, as it may be shown.
pub(super) fn one_line(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    shown(&words.join(" "), MAX_NAME)
}

fn malformed(why: impl Into<String>) -> Failure {
    Failure::Malformed(shown(&why.into(), MAX_MESSAGE))
}

/// Whether `path` names a file inside a repository the way git does.
fn inside(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\0')
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

fn annotation(raw: RawAnnotation, i: usize) -> Result<Annotation, Failure> {
    let bad = |what: &str| Err(malformed(format!("annotations[{i}]: {what}")));
    if !inside(&raw.path) {
        return bad("path is not a path relative to the top of the repository");
    }
    let end_line = raw.end_line.unwrap_or(raw.line);
    if raw.line == 0 || end_line < raw.line {
        return bad("line must be 1 or more, and end_line not before it");
    }
    let message = shown(&raw.message, MAX_MESSAGE);
    if message.is_empty() {
        return bad("message is empty");
    }
    if let Some(link) = &raw.link
        && (!(link.starts_with("https://") || link.starts_with("http://"))
            || link.chars().any(|c| unshown(c) || c.is_whitespace()))
    {
        return bad("link is not a web address");
    }
    Ok(Annotation {
        path: raw.path,
        side: raw.side,
        line: raw.line,
        end_line,
        severity: raw.severity,
        rule: raw.rule.map(|r| one_line(&r)).filter(|r| !r.is_empty()),
        message,
        link: raw.link,
    })
}

/// The report in `out`, an analyzer's whole output, when it is an answer about `revisions`.
pub(super) fn read(out: &[u8], revisions: &Revisions) -> Result<Report, Failure> {
    let json = |e: serde_json::Error| malformed(e.to_string());
    if out.iter().all(u8::is_ascii_whitespace) {
        return Err(malformed("nothing was written to the output"));
    }
    let envelope: Envelope = serde_json::from_slice(out).map_err(json)?;
    if envelope.protocol != PROTOCOL {
        return Err(malformed(format!("protocol is not {PROTOCOL}")));
    }
    if envelope.version != VERSION {
        return Err(malformed(format!(
            "version is {}, not {VERSION}",
            envelope.version
        )));
    }
    let response: Response = serde_json::from_slice(out).map_err(json)?;
    if response.base != revisions.base || response.head != revisions.head {
        return Err(malformed("base and head are not the revisions asked about"));
    }
    match response.status {
        Status::Ok => {}
        Status::Unsupported => {
            return Err(Failure::Unsupported(shown(&response.message, MAX_MESSAGE)));
        }
        Status::Error => return Err(Failure::Error(shown(&response.message, MAX_MESSAGE))),
    }
    if response.annotations.len() > MAX_ANNOTATIONS {
        return Err(malformed(format!(
            "more than {MAX_ANNOTATIONS} annotations"
        )));
    }
    if response.summaries.len() > MAX_SUMMARIES {
        return Err(malformed(format!("more than {MAX_SUMMARIES} summaries")));
    }
    let mut annotations = response
        .annotations
        .into_iter()
        .enumerate()
        .map(|(i, raw)| annotation(raw, i))
        .collect::<Result<Vec<_>, _>>()?;
    annotations.sort();
    annotations.dedup();
    let summaries = response
        .summaries
        .into_iter()
        .map(|s| Summary {
            title: one_line(&s.title),
            text: shown(&s.text, MAX_TEXT),
        })
        .collect();
    let tool = response
        .tool
        .map(|t| one_line(&format!("{} {}", t.name, t.version)))
        .filter(|t| !t.is_empty());
    Ok(Report {
        tool,
        summaries,
        annotations,
    })
}
