//! The changed files of a packet: their diffs, with the threads on the lines they are about.

use std::collections::HashMap;

use crate::git::ChangedFile;
use crate::pr_threads::Thread;
use crate::pull_request::DiffSide;
use crate::repo::diff::{DiffLine, Kind};

use super::discussion::{self, Item};
use super::document::{self, Packet, say, say_with};
use super::read::{FilePatch, Omitted};
use super::text::escape;

/// A longer line is cut: no reader wants a minified file's, and browsers choke on them.
const MAX_LINE: usize = 2_000;

/// A thread, by its place among the packet's discussions (which names it on the page).
type Numbered<'a> = (usize, &'a Thread);

pub(super) fn file_id(index: usize) -> String {
    format!("file-{}", index + 1)
}

pub(super) fn thread_id(index: usize) -> String {
    format!("thread-{}", index + 1)
}

pub(super) fn section(out: &mut String, packet: &Packet) {
    let patches = &packet.prepared.patches;
    let title = say_with("review-packet-files", &[("count", patches.len().into())]);
    document::section(out, "changes", &title);
    let (mut by_file, elsewhere) = threads_by_file(packet);
    for (i, patch) in patches.iter().enumerate() {
        let threads = by_file.remove(&i).unwrap_or_default();
        file(out, packet, i, patch, threads);
    }
    if !elsewhere.is_empty() {
        out.push_str(&format!(
            "<h3>{}</h3>\n",
            say("review-packet-threads-elsewhere")
        ));
        loose_threads(out, &elsewhere);
    }
    out.push_str("</section>\n");
}

/// The threads of the packet by the file they are on, and those on none it changes (any more).
fn threads_by_file<'a>(
    packet: &Packet<'a>,
) -> (HashMap<usize, Vec<Numbered<'a>>>, Vec<Numbered<'a>>) {
    let mut files: HashMap<&str, usize> = HashMap::new();
    for (i, patch) in packet.prepared.patches.iter().enumerate() {
        files.insert(&patch.file.path, i);
    }
    for (i, patch) in packet.prepared.patches.iter().enumerate() {
        if let Some(old) = &patch.file.old_path {
            files.entry(old).or_insert(i);
        }
    }
    let mut by_file: HashMap<usize, Vec<Numbered>> = HashMap::new();
    let mut elsewhere = Vec::new();
    for (i, item) in packet.items().enumerate() {
        let Item::Thread(thread) = item else {
            continue;
        };
        match files.get(thread.path.as_str()) {
            Some(file) => by_file.entry(*file).or_default().push((i, thread)),
            None => elsewhere.push((i, thread)),
        }
    }
    (by_file, elsewhere)
}

/// `+12 −3`, or nothing for a file without lines.
pub(super) fn counts(file: &ChangedFile) -> String {
    match (file.added, file.removed) {
        (Some(added), Some(removed)) => format!(
            "<span class=\"added\">+{added}</span> <span class=\"removed\">−{removed}</span>"
        ),
        _ => String::new(),
    }
}

fn file(
    out: &mut String,
    packet: &Packet,
    index: usize,
    patch: &FilePatch,
    mut threads: Vec<Numbered>,
) {
    let status = say_with(
        "review-packet-file-status",
        &[("status", patch.file.status.to_string().into())],
    );
    out.push_str(&format!(
        "<details class=\"file\" id=\"{}\" open>\n<summary><h3>{}</h3> \
         <span class=\"dim\">{status}</span> {}</summary>\n",
        file_id(index),
        escape(&patch.file.path),
        counts(&patch.file),
    ));
    if let Some(old) = &patch.file.old_path {
        let from = say_with("review-packet-file-from", &[("path", old.clone().into())]);
        out.push_str(&format!("<p class=\"none\">{from}</p>\n"));
    }
    if let Some((old, new)) = &patch.mode {
        let mode = say_with(
            "review-packet-file-mode",
            &[("old", old.clone().into()), ("new", new.clone().into())],
        );
        out.push_str(&format!("<p class=\"none\">{mode}</p>\n"));
    }
    match patch.omitted {
        Some(Omitted::Binary) => {
            out.push_str(&format!(
                "<p class=\"none\">{}</p>\n",
                say("review-packet-file-binary")
            ));
        }
        Some(Omitted::Unread) => {
            out.push_str(&format!(
                "<p class=\"warn\">{}</p>\n",
                say("review-packet-file-unread")
            ));
        }
        Some(Omitted::TooLong) => too_long(out, packet, patch),
        None if patch.lines.is_empty() => {}
        None => {
            out.push_str("<table class=\"diff\">\n<tbody>\n");
            for line in &patch.lines {
                row(out, line);
                let (here, others) = threads.into_iter().partition(|(_, t)| is_on(t, line));
                threads = others;
                in_diff(out, here);
            }
            out.push_str("</tbody>\n</table>\n");
        }
    }
    if !threads.is_empty() {
        out.push_str(&format!(
            "<p class=\"none\">{}</p>\n",
            say("review-packet-threads-loose")
        ));
        loose_threads(out, &threads);
    }
    out.push_str("</details>\n");
}

/// Says that the file's changes aren't here, and how to see them in a clone.
fn too_long(out: &mut String, packet: &Packet, patch: &FilePatch) {
    let command = format!(
        "git diff {} {} -- {}",
        packet.files.from,
        packet.files.to,
        crate::remote::sh_quote(&patch.file.path)
    );
    out.push_str(&format!(
        "<p class=\"warn\">{} <code>{}</code></p>\n",
        say("review-packet-file-too-long"),
        escape(&command),
    ));
}

/// Whether `thread` is about `line`. An outdated one isn't about any line there is now.
fn is_on(thread: &Thread, line: &DiffLine) -> bool {
    if thread.outdated || matches!(line.kind, Kind::Hunk | Kind::Meta | Kind::Fold) {
        return false;
    }
    let number = match thread.side {
        DiffSide::Left => line.old,
        DiffSide::Right => line.new,
    };
    number.is_some() && number.map(u64::from) == thread.line
}

fn row(out: &mut String, line: &DiffLine) {
    let (class, mark) = match line.kind {
        Kind::Hunk | Kind::Meta | Kind::Fold => {
            out.push_str(&format!(
                "<tr class=\"hunk\"><td colspan=\"4\">{}</td></tr>\n",
                escape(&cut(&line.text))
            ));
            return;
        }
        Kind::Add => ("add", "+"),
        Kind::Del => ("del", "−"),
        Kind::Context => ("same", ""),
    };
    let number = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
    // As the file has it: `text` has its tabs expanded.
    let text = line.raw.get(1..).unwrap_or_default().trim_end_matches('\r');
    out.push_str(&format!(
        "<tr class=\"{class}\"><td class=\"n\">{}</td><td class=\"n\">{}</td>\
         <td class=\"m\">{mark}</td><td class=\"c\">{}</td></tr>\n",
        number(line.old),
        number(line.new),
        escape(&cut(text)),
    ));
}

/// `text`, or its start and how much more there is.
fn cut(text: &str) -> std::borrow::Cow<'_, str> {
    match text.char_indices().nth(MAX_LINE) {
        None => text.into(),
        Some((at, _)) => {
            let rest = text[at..].chars().count();
            let more = crate::i18n::message("review-packet-line-cut", &[("count", rest.into())]);
            format!("{} {more}", &text[..at]).into()
        }
    }
}

/// The threads on the line above, as a row of the diff.
fn in_diff(out: &mut String, threads: Vec<Numbered>) {
    for (i, t) in threads {
        out.push_str("<tr class=\"thread\"><td colspan=\"4\">");
        thread(out, i, t);
        out.push_str("</td></tr>\n");
    }
}

fn loose_threads(out: &mut String, threads: &[Numbered]) {
    for (i, t) in threads {
        thread(out, *i, t);
    }
}

fn thread(out: &mut String, index: usize, thread: &Thread) {
    out.push_str(&format!(
        "<div class=\"thread\" id=\"{}\">\n<p class=\"by\"><code>{}</code>{}</p>\n",
        thread_id(index),
        escape(&discussion::place(thread)),
        thread_state(thread),
    ));
    let commented = crate::i18n::text("repo-workflows-r1-commented");
    for comment in discussion::sent(thread) {
        out.push_str(&document::comment(
            &comment.author,
            commented,
            comment.at,
            &comment.body,
        ));
    }
    if thread.more_comments {
        out.push_str(&format!(
            "<p class=\"warn\">{}</p>\n",
            say("review-packet-thread-more")
        ));
    }
    out.push_str("</div>\n");
}

/// What has become of `thread`: chips after its place.
pub(super) fn thread_state(thread: &Thread) -> String {
    let mut out = String::new();
    // On the old version of the file, its line number is that one's.
    let old = thread.side == DiffSide::Left && thread.line.is_some();
    for (is, id) in [
        (old, "review-packet-thread-old"),
        (thread.resolved, "review-packet-thread-resolved"),
        (thread.outdated, "review-packet-thread-outdated"),
    ] {
        if is {
            out.push_str(&format!(" <span class=\"chip\">{}</span>", say(id)));
        }
    }
    out
}
