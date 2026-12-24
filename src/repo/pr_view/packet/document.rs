//! The packet itself: one HTML page that needs nothing else. No script, and a policy that
//! refuses any, along with every request; the style is the only thing it lets in, by its hash.

use std::collections::HashSet;

use base64::Engine;
use sha2::Digest;

use crate::i18n;
use crate::pull_request::{self as pr, Check, CheckState, Entry, PrDetails, PrFiles};

use super::changes;
use super::discussion::{self, Item};
use super::read::Prepared;
use super::text::{escape, link, markdown, time};

const STYLE: &str = include_str!("style.css");

/// All that goes into a packet.
pub(super) struct Packet<'a> {
    pub details: &'a PrDetails,
    pub files: &'a PrFiles,
    pub prepared: &'a Prepared,
    /// The discussions not to put in, by [`Item::key`].
    pub left_out: &'a HashSet<String>,
    /// When the forge was asked for what the packet holds.
    pub read_at: i64,
    pub saved_at: i64,
}

impl<'a> Packet<'a> {
    /// The discussions it holds.
    pub fn items(&self) -> impl Iterator<Item = Item<'a>> {
        discussion::items(self.details).filter(|item| !self.left_out.contains(&item.key()))
    }
}

/// A text of the catalogs, escaped.
pub(super) fn say(id: &'static str) -> String {
    escape(i18n::text(id))
}

/// A message of the catalogs with `args`, escaped.
pub(super) fn say_with(id: &'static str, args: &[(&'static str, i18n::Value<'_>)]) -> String {
    escape(&i18n::message(id, args))
}

pub(super) fn html(packet: &Packet) -> String {
    let d = packet.details;
    // As a browser reads it, which takes a line end of any kind for `\n` before it hashes.
    let style = STYLE.replace("\r\n", "\n");
    let hash = base64::engine::general_purpose::STANDARD.encode(sha2::Sha256::digest(&style));
    let title = escape(&format!("{} #{}", d.title, d.number));
    let mut out = format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; \
         style-src 'sha256-{hash}'; base-uri 'none'; form-action 'none'\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <meta name=\"referrer\" content=\"no-referrer\">\n\
         <meta http-equiv=\"x-dns-prefetch-control\" content=\"off\">\n\
         <meta name=\"robots\" content=\"noindex\">\n\
         <title>{title}</title>\n<style>{style}</style>\n</head>\n<body>\n",
        lang = i18n::language().tag(),
    );
    freshness(&mut out, packet);
    header(&mut out, packet);
    out.push_str("<div class=\"columns\">\n");
    contents(&mut out, packet);
    out.push_str("<main>\n");
    section(&mut out, "description", &say("review-packet-description"));
    match markdown(&d.body).trim() {
        "" => empty(&mut out, "review-packet-no-description"),
        body => out.push_str(&format!("<div class=\"said\">{body}</div>\n")),
    }
    out.push_str("</section>\n");
    checks(&mut out, packet);
    conversation(&mut out, packet);
    commits(&mut out, d);
    changes::section(&mut out, packet);
    out.push_str("</main>\n</div>\n</body>\n</html>\n");
    out
}

/// Opens a section (`title` is escaped already); its closing tag is the caller's.
pub(super) fn section(out: &mut String, id: &str, title: &str) {
    out.push_str(&format!("<section id=\"{id}\">\n<h2>{title}</h2>\n"));
}

fn empty(out: &mut String, id: &'static str) {
    out.push_str(&format!("<p class=\"none\">{}</p>\n", say(id)));
}

/// What the page is as of, before anything else on it.
fn freshness(out: &mut String, packet: &Packet) {
    let d = packet.details;
    out.push_str(&format!(
        "<div class=\"snapshot\" role=\"note\"><strong>{}</strong> {} {}<dl>",
        say("review-packet-snapshot"),
        say("review-packet-snapshot-means"),
        link(&d.url, i18n::text("review-packet-open-live")),
    ));
    for (label, value) in [
        ("review-packet-read-at", time(packet.read_at)),
        ("review-packet-saved-at", time(packet.saved_at)),
    ] {
        out.push_str(&format!("<dt>{}</dt><dd>{value}</dd>", say(label)));
    }
    out.push_str("</dl></div>\n");
}

fn header(out: &mut String, packet: &Packet) {
    let d = packet.details;
    let state = match (d.state.as_str(), d.draft) {
        ("MERGED", _) => "repo-workflows-pr_view-header-bd0a0620",
        ("CLOSED", _) => "repo-workflows-pr_view-header-c21ead06",
        (_, true) => "repo-workflows-pr_view-header-ebf12ef4",
        _ => "repo-workflows-pr_view-header-ed077f3d",
    };
    out.push_str(&format!(
        "<header>\n<h1>{} <span class=\"number\">#{}</span></h1>\n<p><span class=\"chip\">{}</span>",
        escape(&d.title),
        d.number,
        say(state),
    ));
    let reviews = pr::reviews_label(&d.review_decision, d.state == "OPEN", &d.timeline);
    let reviews = escape(crate::repo::pr_view::page::reviews_text(reviews));
    out.push_str(&format!(" <span class=\"chip\">{reviews}</span>"));
    for label in &d.labels {
        out.push_str(&format!(" <span class=\"chip\">{}</span>", escape(label)));
    }
    out.push_str("</p>\n<dl>");
    let repository = pr::repo_of_url(&d.url)
        .map(|(host, path)| format!("{host}/{path}"))
        .unwrap_or_default();
    let commit = |branch: &str, oid: Option<&str>| {
        let oid = oid.map(|oid| format!(" <code>{}</code>", escape(oid)));
        escape(branch) + &oid.unwrap_or_default()
    };
    // GitLab and Azure give the merge base alone: that isn't where the branch is now.
    let base = Some(d.base_oid.as_str()).filter(|oid| *oid != packet.files.from);
    for (label, value) in [
        ("review-packet-repository", escape(&repository)),
        ("review-packet-author", escape(&d.author)),
        (
            "review-packet-head",
            commit(&d.head_branch, Some(&packet.files.to)),
        ),
        ("review-packet-base", commit(&d.base_branch, base)),
        (
            "review-packet-merge-base",
            commit("", Some(&packet.files.from)),
        ),
        ("review-packet-created", time(d.created_at)),
        ("review-packet-updated", time(d.updated_at)),
    ] {
        if !value.is_empty() {
            out.push_str(&format!("<dt>{}</dt><dd>{value}</dd>", say(label)));
        }
    }
    out.push_str("</dl>\n</header>\n");
}

/// The page's own links to its parts and files.
fn contents(out: &mut String, packet: &Packet) {
    out.push_str(&format!(
        "<nav aria-label=\"{}\">\n<ul>\n",
        say("review-packet-contents")
    ));
    for (id, title) in [
        ("description", "review-packet-description"),
        ("checks", "review-packet-checks"),
        ("conversation", "review-packet-conversation"),
        ("commits", "review-packet-commits"),
        ("changes", "review-packet-changes"),
    ] {
        out.push_str(&format!("<li><a href=\"#{id}\">{}</a></li>\n", say(title)));
    }
    out.push_str("</ul>\n<ol>\n");
    for (i, patch) in packet.prepared.patches.iter().enumerate() {
        out.push_str(&format!(
            "<li><a href=\"#{}\">{}</a> {}</li>\n",
            changes::file_id(i),
            escape(&patch.file.path),
            changes::counts(&patch.file),
        ));
    }
    out.push_str("</ol>\n</nav>\n");
}

fn checks(out: &mut String, packet: &Packet) {
    let d = packet.details;
    section(out, "checks", &say("review-packet-checks"));
    let oid = d.head_oid.get(..12).unwrap_or(&d.head_oid);
    out.push_str(&format!(
        "<p class=\"asof\">{} {}</p>\n",
        say_with("review-packet-checks-as-of", &[("commit", oid.into())]),
        time(packet.read_at),
    ));
    if d.checks_error.is_some() {
        // Not why: that can name this machine's folders and accounts.
        empty(out, "review-packet-checks-unread");
    } else if d.checks.is_empty() {
        empty(out, "review-packet-no-checks");
    } else {
        out.push_str("<table class=\"checks\">\n<thead><tr>");
        for column in [
            "review-packet-check-state",
            "review-packet-check-name",
            "review-packet-check-detail",
            "review-packet-check-time",
        ] {
            out.push_str(&format!("<th scope=\"col\">{}</th>", say(column)));
        }
        out.push_str("</tr></thead>\n<tbody>\n");
        // What needs attention first.
        let mut sorted: Vec<&Check> = d.checks.iter().collect();
        sorted.sort_by_key(|check| rank(check.state));
        for check in sorted {
            check_row(out, check);
        }
        out.push_str("</tbody>\n</table>\n");
    }
    out.push_str("</section>\n");
}

fn rank(state: CheckState) -> u8 {
    match state {
        CheckState::Failed => 0,
        CheckState::Running => 1,
        CheckState::Passed => 2,
        CheckState::Skipped => 3,
    }
}

fn check_row(out: &mut String, check: &Check) {
    let class = match check.state {
        CheckState::Failed => "failed",
        CheckState::Running => "running",
        CheckState::Passed => "passed",
        CheckState::Skipped => "skipped",
    };
    let at = match check.at {
        Some(at) => time(at),
        None => say("review-packet-check-no-time"),
    };
    out.push_str(&format!(
        "<tr><td class=\"{class}\">{}</td><td>{}</td><td>{}</td><td>{at}</td></tr>\n",
        escape(crate::repo::ci_status::state_word(check.state)),
        link(&check.url, &check.name),
        escape(&check.detail),
    ));
}

fn conversation(out: &mut String, packet: &Packet) {
    let d = packet.details;
    section(out, "conversation", &say("review-packet-conversation"));
    if d.inline_error.is_some() {
        empty(out, "review-packet-threads-unread");
    }
    let everything = discussion::items(d).count();
    let shown = packet.items().count();
    if shown < everything {
        let count = say_with(
            "review-packet-left-out",
            &[("count", (everything - shown).into())],
        );
        out.push_str(&format!("<p class=\"none\">{count}</p>\n"));
    } else if shown == 0 {
        empty(out, "review-packet-no-conversation");
    }
    let mut threads = String::new();
    for (i, item) in packet.items().enumerate() {
        match item {
            Item::Entry(entry) => entry_card(out, entry),
            Item::Thread(thread) => threads.push_str(&format!(
                "<li><a href=\"#{}\">{}</a>{}</li>\n",
                changes::thread_id(i),
                escape(&item.label()),
                changes::thread_state(thread),
            )),
        }
    }
    if !threads.is_empty() {
        out.push_str(&format!(
            "<h3>{}</h3>\n<ul class=\"threads\">\n{threads}</ul>\n",
            say("review-packet-on-lines")
        ));
    }
    out.push_str("</section>\n");
}

fn entry_card(out: &mut String, entry: &Entry) {
    out.push_str(&comment(
        &entry.author,
        discussion::verb(&entry.kind),
        entry.at,
        &entry.body,
    ));
}

/// One thing said: who, what they did, when, and the text.
pub(super) fn comment(author: &str, verb: &str, at: i64, body: &str) -> String {
    format!(
        "<article class=\"said\"><p class=\"by\"><strong>{}</strong> {} {}</p>{}</article>\n",
        escape(author),
        escape(verb),
        time(at),
        markdown(body),
    )
}

fn commits(out: &mut String, d: &PrDetails) {
    section(out, "commits", &say("review-packet-commits"));
    out.push_str("<ul class=\"commits\">\n");
    for commit in &d.commits {
        out.push_str(&format!(
            "<li><code>{}</code> {} <span class=\"dim\">{}</span></li>\n",
            escape(&commit.oid),
            escape(&commit.headline),
            escape(&commit.author),
        ));
    }
    out.push_str("</ul>\n</section>\n");
}
