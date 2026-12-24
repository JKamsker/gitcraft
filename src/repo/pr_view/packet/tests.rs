//! The packet's page: compared whole with `page.html`, and that nothing a pull request says
//! can become markup, a request or a hidden character in it.

use super::discussion::items;
use super::document::{Packet, html};
use super::read::{FilePatch, Omitted, Prepared};
use super::scan::{Finding, findings};
use super::text;
use super::*;
use crate::git::ChangedFile;
use crate::pr_threads::{PrExtras, Thread, ThreadComment};
use crate::pull_request::{Check, CheckState, DiffSide, Entry, EntryKind, PrCommit};

const PAGE: &str = include_str!("page.html");

fn comment(author: &str, body: &str) -> ThreadComment {
    ThreadComment {
        id: format!("{author}-{body}"),
        author: author.into(),
        at: 1_700_000_300,
        body: body.into(),
        ..Default::default()
    }
}

fn thread(id: &str, path: &str, side: DiffSide, line: u64) -> Thread {
    Thread {
        id: id.into(),
        path: path.into(),
        line: Some(line),
        start_line: None,
        side,
        outdated: false,
        resolved: false,
        can_resolve: true,
        can_unresolve: true,
        can_reply: true,
        comments: vec![comment("bo", &format!("About {id}"))],
        starts_left: false,
        more_comments: false,
    }
}

fn details() -> PrDetails {
    let check = |name: &str, state, at| Check {
        name: name.into(),
        state,
        detail: "CI".into(),
        url: format!("https://ci.example/{name}"),
        at,
    };
    PrDetails {
        number: 12,
        title: "Read <headers> & trailers".into(),
        body: "Adds **trailers**.\n\n- [x] tests".into(),
        state: "OPEN".into(),
        author: "ana".into(),
        url: "https://github.com/o/r/pull/12".into(),
        base_branch: "main".into(),
        base_oid: "b".repeat(40),
        head_branch: "feat/trailers".into(),
        head_oid: "c".repeat(40),
        created_at: 1_700_000_000,
        updated_at: 1_700_000_600,
        labels: vec!["bug".into()],
        checks: vec![
            check("test", CheckState::Passed, Some(1_700_000_400)),
            check("lint", CheckState::Failed, None),
        ],
        commits: vec![PrCommit {
            oid: "c".repeat(40),
            headline: "feat: trailers".into(),
            author: "ana".into(),
        }],
        timeline: vec![Entry {
            kind: EntryKind::Review("approved"),
            author: "cy".into(),
            at: 1_700_000_500,
            body: "Nice".into(),
            url: String::new(),
            review_id: None,
        }],
        extras: PrExtras {
            threads: vec![
                thread("added", "src/new.rs", DiffSide::Right, 2),
                thread("removed", "src/new.rs", DiffSide::Left, 2),
            ],
            ..Default::default()
        },
        ..Default::default()
    }
}

fn file(status: char, path: &str) -> ChangedFile {
    ChangedFile {
        status,
        path: path.into(),
        old_path: None,
        added: Some(1),
        removed: Some(1),
    }
}

fn patch(file: ChangedFile, patch: &str) -> FilePatch {
    FilePatch {
        file,
        mode: None,
        lines: crate::repo::diff::parse(patch),
        omitted: None,
    }
}

const PATCH: &str = "@@ -1,3 +1,3 @@ fn read()\n let a = 1;\n-\tlet b = \"<old>\";\n+\tlet b = \"<new>\";\n done();\n";

fn patches() -> Vec<FilePatch> {
    let renamed = ChangedFile {
        old_path: Some("src/old.rs".into()),
        ..file('R', "src/new.rs")
    };
    let binary = ChangedFile {
        added: None,
        removed: None,
        ..file('A', "logo.png")
    };
    vec![
        patch(renamed, PATCH),
        FilePatch {
            omitted: Some(Omitted::Binary),
            ..patch(binary, "")
        },
    ]
}

fn page_of(details: &PrDetails, patches: Vec<FilePatch>, left_out: &HashSet<String>) -> String {
    let files = PrFiles {
        from: "a".repeat(40),
        to: "c".repeat(40),
        files: Vec::new(),
    };
    let prepared = Prepared {
        findings: findings(details, &patches),
        patches,
    };
    html(&Packet {
        details,
        files: &files,
        prepared: &prepared,
        left_out,
        read_at: 1_700_000_700,
        saved_at: 1_700_000_760,
    })
}

fn page(details: &PrDetails) -> String {
    page_of(details, patches(), &HashSet::new())
}

/// To take a change of the page on purpose, write what it is now over `page.html`: set
/// `GITCRAFT_WRITE_PACKET_PAGE` for this test.
#[test]
fn the_page_is_as_recorded() -> Result<(), String> {
    let page = page(&details());
    if std::env::var_os("GITCRAFT_WRITE_PACKET_PAGE").is_some() {
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/repo/pr_view/packet/page.html"
        );
        std::fs::write(file, &page).map_err(|e| e.to_string())?;
        return Ok(());
    }
    assert_eq!(page, PAGE);
    Ok(())
}

#[test]
fn nothing_said_becomes_markup_or_a_request() {
    let evil = "<script>alert(1)</script><img src=x onerror=alert(1)>\"'>";
    let markdown = "<script>alert(1)</script>\n\n<svg onload=x>\n\n\
        ![shot](https://evil.example/a.png) <img src=\"https://evil.example/b.png\">\n\n\
        [run](javascript:alert(1)) [open](file:///etc/passwd) [web](https://ok.example/?a=1&b=\"2)\n\n\
        ```\"><script>x\n<script>\n```\n\n[^1]\n\n[^1]: <iframe src=x>";
    let mut d = details();
    d.title = evil.into();
    d.author = evil.into();
    d.head_branch = evil.into();
    d.labels = vec![evil.into()];
    d.url = "javascript:alert(1)".into();
    d.body = markdown.into();
    d.checks[0].name = evil.into();
    d.checks[0].detail = evil.into();
    d.checks[0].url = "javascript:alert(1)".into();
    d.commits[0].headline = evil.into();
    d.timeline[0].author = evil.into();
    d.timeline[0].body = markdown.into();
    d.extras.threads[0].path = evil.into();
    d.extras.threads[1].comments[0].body = markdown.into();
    let mut patches = patches();
    patches.push(patch(
        file('M', evil),
        &format!("@@ -1 +1 @@ {evil}\n+{evil}\n"),
    ));
    patches[1].file.old_path = Some(evil.into());
    patches[0].mode = Some((evil.into(), evil.into()));
    patches[0].omitted = Some(Omitted::TooLong);
    patches[0].file.path = evil.into();
    let page = page_of(&d, patches, &HashSet::new());
    let lower = page.to_lowercase();
    for tag in [
        "<script", "<img", "<svg", "<iframe", "<object", "<link", "<base", "<form",
    ] {
        assert!(!lower.contains(tag), "{tag}");
    }
    for tag in page.split('<').skip(1).filter_map(|t| t.split('>').next()) {
        assert!(!tag.contains("onerror") && !tag.contains("onload"), "{tag}");
        assert!(!tag.contains("style="), "{tag}");
        for address in ["src=", "javascript:", "file:"] {
            assert!(!tag.contains(address), "{tag}");
        }
    }
    // What is linked is only what a click opens.
    assert!(page.contains("<a href=\"https://evil.example/a.png\">shot</a>"));
    assert!(page.contains("https://ok.example/"));
}

#[test]
fn hidden_characters_are_shown_by_their_codes() {
    let mut d = details();
    d.body = "safe\u{202e}txt.exe".into();
    let hidden = "@@ -1 +1 @@\n+if a\u{2066} == b\u{200b} {\u{1b}[0m\n";
    let page = page_of(&d, vec![patch(file('M', "a.rs"), hidden)], &HashSet::new());
    assert!(page.contains("safe[U+202E]txt.exe"));
    assert!(page.contains("if a[U+2066] == b[U+200B] {[U+001B][0m"));
    assert_eq!(
        text::escape("a\u{ad}\u{61c}\u{e0041}"),
        "a[U+00AD][U+061C][U+E0041]"
    );
    // An emoji's joiner is no trick.
    assert_eq!(text::escape("👩\u{200d}💻"), "👩\u{200d}💻");
}

#[test]
fn threads_show_on_their_lines_and_none_is_lost() -> Result<(), String> {
    let mut d = details();
    let mut outdated = thread("outdated", "src/new.rs", DiffSide::Right, 2);
    outdated.outdated = true;
    d.extras.threads.extend([
        outdated,
        thread("far", "src/new.rs", DiffSide::Right, 900),
        thread("gone", "src/gone.rs", DiffSide::Right, 1),
        thread("renamed", "src/old.rs", DiffSide::Right, 1),
    ]);
    let page = page(&d);
    let at = |text: &str| page.find(text).ok_or_else(|| format!("no {text}"));
    let row = |text: &str| at(&format!("<td class=\"c\">{text}"));
    let about = |id: &str| at(&format!("<p>About {id}</p>"));
    assert!(
        row("let a")? < about("renamed")? && about("renamed")? < row("\tlet b = &quot;&lt;old")?
    );
    assert!(row("\tlet b = &quot;&lt;old")? < about("removed")?);
    assert!(about("removed")? < row("\tlet b = &quot;&lt;new")?);
    assert!(row("\tlet b = &quot;&lt;new")? < about("added")? && about("added")? < row("done")?);
    let loose = at("Discussions on lines that aren")?;
    assert!(row("done")? < loose && loose < about("outdated")? && loose < about("far")?);
    assert!(at("Discussions on files that aren")? < about("gone")?);
    for i in 1..=6 {
        // Each is linked to from the conversation; the review before them has the first number.
        let id = format!("thread-{}", i + 1);
        assert_eq!(page.matches(&format!("href=\"#{id}\"")).count(), 1, "{id}");
        assert_eq!(page.matches(&format!("id=\"{id}\"")).count(), 1, "{id}");
    }
    Ok(())
}

#[test]
fn pending_comments_never_go_in_and_what_is_left_out_is_counted() {
    let mut d = details();
    let mut mine = comment("me", "Not sent yet");
    mine.pending = true;
    let mut pending = thread("mine", "src/new.rs", DiffSide::Right, 1);
    pending.comments = vec![mine.clone()];
    d.extras.threads.push(pending);
    d.extras.threads[0].comments.push(mine);
    assert_eq!(items(&d).count(), 3);
    let all = page(&d);
    assert!(!all.contains("Not sent yet"));
    assert!(all.contains("About added"));
    assert!(!all.contains("left out when"));
    let left_out = items(&d).skip(1).map(|item| item.key()).take(1).collect();
    let some = page_of(&d, patches(), &left_out);
    assert!(!some.contains("About added"));
    assert!(some.contains("About removed"));
    assert!(some.contains("1 discussion was left out"));
}

#[test]
fn what_could_not_be_read_is_said_to_be_missing_without_why() {
    let mut d = details();
    d.checks_error = Some("/home/ana/.config/gh refused".into());
    d.inline_error = Some("/home/ana/.config/gh refused".into());
    let page = page(&d);
    assert!(page.contains("how they stand is unknown"));
    assert!(page.contains("so they are missing here"));
    assert!(!page.contains("/home/ana"));
}

#[test]
fn secrets_are_named_by_place_and_only_for_what_goes_in() {
    let token = format!("ghp_{}", "a".repeat(36));
    let mut d = details();
    d.extras.threads[0].comments[0].body = format!("try {token}");
    let text = format!("@@ -4,2 +4,2 @@\n-key {token}\n+key\n+api_key = \"{token}\"\n");
    let patches = vec![patch(file('M', "src/new.rs"), &text)];
    let found = findings(&d, &patches);
    let places: Vec<String> = found.iter().map(Finding::place).collect();
    assert_eq!(
        places,
        [
            "Discussion started by bo",
            "src/new.rs:4 (removed line)",
            "src/new.rs:5"
        ]
    );
    let left_out = items(&d).skip(1).map(|item| item.key()).collect();
    assert_eq!(found.iter().filter(|f| f.is_in(&left_out)).count(), 2);
    // Every text of the packet is looked at.
    for set in [
        (|d, t| d.title = t) as fn(&mut PrDetails, String),
        |d, t| d.body = t,
        |d, t| d.commits[0].headline = t,
        |d, t| d.checks[0].detail = t,
        |d, t| d.checks[0].url = t,
        |d, t| d.checks[0].name = t,
        |d, t| d.commits[0].author = t,
        |d, t| d.author = t,
        |d, t| d.head_branch = t,
        |d, t| d.base_branch = t,
        |d, t| d.labels[0] = t,
    ] {
        let mut d = details();
        set(&mut d, token.clone());
        assert_eq!(findings(&d, &[]), [Finding::About]);
    }
    for set in [
        (|d, t| d.timeline[0].author = t) as fn(&mut PrDetails, String),
        |d, t| d.extras.threads[0].path = t,
        |d, t| d.extras.threads[0].comments[0].author = t,
    ] {
        let mut d = details();
        set(&mut d, token.clone());
        assert!(matches!(&findings(&d, &[])[..], [Finding::Said { .. }]));
    }
}

#[test]
fn long_lines_and_files_say_what_is_missing() {
    let long = format!("@@ -1 +1 @@\n+{}\n", "é".repeat(2_345));
    let cut = page_of(
        &details(),
        vec![patch(file('M', "a.js"), &long)],
        &HashSet::new(),
    );
    assert!(cut.contains(&format!(
        "{} … (345 more characters left out)",
        "é".repeat(2_000)
    )));
    let too_long = FilePatch {
        omitted: Some(Omitted::TooLong),
        ..patch(file('M', "it's.txt"), "")
    };
    let page = page_of(&details(), vec![too_long], &HashSet::new());
    assert!(page.contains("Too long for this file"));
    assert!(page.contains(&format!(
        "git diff {} {} -- ",
        "a".repeat(40),
        "c".repeat(40)
    )));
}

#[test]
fn times_are_utc_and_only_given_when_known() {
    assert_eq!(text::utc(951_827_696), "2000-02-29 12:34 UTC");
    assert_eq!(text::utc(0), "");
    assert_eq!(
        text::time(1_700_000_000),
        "<time datetime=\"2023-11-14T22:13Z\">2023-11-14 22:13 UTC</time>"
    );
    assert!(page(&details()).contains("<td>not given</td>"));
}

#[test]
fn the_base_branch_has_no_commit_the_forge_did_not_give() {
    let mut d = details();
    assert!(page(&d).contains(&format!("main <code>{}</code>", "b".repeat(40))));
    // GitLab and Azure name the merge base in its place.
    d.base_oid = "a".repeat(40);
    assert!(!page(&d).contains("main <code>"));
}

#[test]
fn what_is_said_later_stays_out_once_something_is_left_out() {
    let keys = |keys: &[&str]| keys.iter().map(|k| (*k).to_owned()).collect::<HashSet<_>>();
    let mut state = State::default();
    state.offer(keys(&["a"]));
    state.offer(keys(&["a", "b"]));
    assert!(state.left_out.is_empty(), "nothing had been decided");
    state.left_out = keys(&["a"]);
    state.offer(keys(&["a", "b", "c"]));
    assert_eq!(state.left_out, keys(&["a", "c"]));
}

#[test]
fn the_page_speaks_the_language_of_the_window() {
    crate::i18n::set_language("de");
    let page = page(&details());
    crate::i18n::set_language("en-US");
    assert!(page.contains("<html lang=\"de\">"));
    assert!(page.contains("Offline-Momentaufnahme"));
}

#[test]
fn the_proposed_name_is_a_plain_one() {
    let mut d = details();
    assert_eq!(file_name(&d), "r-pr-12-cccccccc.html");
    d.url = "https://git.example/a/we%20ird..repo/pulls/12".into();
    assert_eq!(file_name(&d), "we20irdrepo-pr-12-cccccccc.html");
    d.url = String::new();
    assert_eq!(file_name(&d), "pr-12-cccccccc.html");
}
