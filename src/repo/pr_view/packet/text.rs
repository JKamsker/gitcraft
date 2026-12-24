//! Text put into the page: escaped, with the characters that hide or reorder text shown by
//! their codes; Markdown as HTML without any HTML, image or address of its author's choosing
//! but links to the web; times in UTC, as readers may be anywhere.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::pull_request as pr;

/// `text` for an element's content or a quoted attribute.
pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if hides(c) => out.push_str(&code_point(c)),
            c => out.push(c),
        }
    }
    out
}

/// Control characters, and those that reorder the text around them or show nothing: code can
/// read differently from what it does with them. (Not the joiners emoji and scripts need.)
fn hides(c: char) -> bool {
    (c.is_control() && !matches!(c, '\n' | '\t'))
        || matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}' | '\u{200e}' | '\u{200f}'
            | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
}

fn code_point(c: char) -> String {
    format!("[U+{:04X}]", u32::from(c))
}

/// A Markdown text of the pull request as HTML.
pub(super) fn markdown(body: &str) -> String {
    let body = body.replace("\r\n", "\n");
    // No HTML comments or tags, and every image a link: opening the page contacts nobody.
    let (safe, _) = pr::safe_local_markdown(&body, &mut |_| None);
    let shown: String = safe
        .chars()
        .map(|c| {
            if hides(c) {
                code_point(c)
            } else {
                c.to_string()
            }
        })
        .collect();
    // Without footnotes: they'd bring ids of their own into the page.
    let options = pr::markdown_options() - Options::ENABLE_FOOTNOTES;
    let mut links = Vec::new();
    let events = Parser::new_ext(&shown, options).filter_map(|event| plain(event, &mut links));
    let mut out = String::new();
    pulldown_cmark::html::push_html(&mut out, events);
    out
}

/// `event` as the page takes it. `links` holds, for each link open, whether it is one here.
fn plain<'a>(event: Event<'a>, links: &mut Vec<bool>) -> Option<Event<'a>> {
    Some(match event {
        Event::Html(html) | Event::InlineHtml(html) => Event::Text(html),
        Event::Start(Tag::HtmlBlock | Tag::Image { .. })
        | Event::End(TagEnd::HtmlBlock | TagEnd::Image) => return None,
        Event::Start(Tag::Link { ref dest_url, .. }) => {
            let web = pr::is_web_url(dest_url);
            links.push(web);
            return web.then_some(event);
        }
        Event::End(TagEnd::Link) => return links.pop()?.then_some(event),
        // Under the page's own headings.
        Event::Start(Tag::Heading { level, .. }) => Event::Start(Tag::Heading {
            level: lower(level),
            id: None,
            classes: Vec::new(),
            attrs: Vec::new(),
        }),
        Event::End(TagEnd::Heading(level)) => Event::End(TagEnd::Heading(lower(level))),
        // An aligned column is a style attribute, which the page's policy refuses.
        Event::Start(Tag::Table(columns)) => Event::Start(Tag::Table(vec![
            pulldown_cmark::Alignment::None;
            columns.len()
        ])),
        event => event,
    })
}

fn lower(level: HeadingLevel) -> HeadingLevel {
    match level {
        HeadingLevel::H1 => HeadingLevel::H4,
        HeadingLevel::H2 => HeadingLevel::H5,
        _ => HeadingLevel::H6,
    }
}

/// `text`, linking to `url` when that is a web address.
pub(super) fn link(url: &str, text: &str) -> String {
    if pr::is_web_url(url) {
        format!("<a href=\"{}\">{}</a>", escape(url.trim()), escape(text))
    } else {
        escape(text)
    }
}

/// `2026-12-24 12:29 UTC`; nothing for a time the forge didn't give.
pub(super) fn utc(at: i64) -> String {
    if at <= 0 {
        return String::new();
    }
    let (y, m, d) = crate::repo::issue_work::link::civil_date(at.div_euclid(86_400));
    let minutes = at.rem_euclid(86_400) / 60;
    let (hour, minute) = (minutes / 60, minutes % 60);
    format!("{y:04}-{m:02}-{d:02} {hour:02}:{minute:02} UTC")
}

/// `<time>` of [`utc`], or nothing.
pub(super) fn time(at: i64) -> String {
    match utc(at).as_str() {
        "" => String::new(),
        text => {
            let machine = text.replacen(' ', "T", 1).replace(" UTC", "Z");
            format!("<time datetime=\"{machine}\">{text}</time>")
        }
    }
}
