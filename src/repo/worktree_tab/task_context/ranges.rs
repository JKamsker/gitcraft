//! A task context's pinned commit ranges (`main..topic`): the commits an investigation is
//! about. What is typed is resolved once, when the context is saved, so the pin stays on those
//! commits when the branches it was named by move or are rewritten. Opening the context says
//! how many commits it has, and whether they are still in the branch's history.

use std::path::Path;

use egui::Ui;
use serde::{Deserialize, Serialize};

use super::Window;
use super::store::Saved;
use super::view::Tone;
use crate::git;
use crate::repo::Action;

/// At most this many ranges are kept: each is checked with Git when the context is read.
const MAX_RANGES: usize = 20;

/// A pinned range.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Range {
    /// As it was typed, such as `main..topic`.
    pub spec: String,
    /// The full hashes of both ends when it was saved; empty until then.
    #[serde(default)]
    pub from: String,
    #[serde(default)]
    pub to: String,
    /// Whether the branch's history had its end then: only such a range can leave it.
    #[serde(default)]
    pub on_branch: bool,
}

impl Range {
    /// `typed` as a range not resolved yet: two names with `..` between them. None when it
    /// isn't one, or when Git could read it as something else (an option, `a...b`).
    pub fn typed(typed: &str) -> Option<Range> {
        let spec = typed.trim();
        let (from, to) = spec.split_once("..")?;
        let name = |n: &str| {
            !n.is_empty()
                && !n.starts_with(['-', '.', '^'])
                && !n.contains("..")
                && !n.chars().any(|c| c.is_whitespace() || c.is_control())
        };
        (name(from) && name(to)).then(|| Range {
            spec: spec.to_owned(),
            ..Range::default()
        })
    }

    fn resolved(&self) -> bool {
        let hash = |h: &str| h.len() >= 40 && h.bytes().all(|b| b.is_ascii_hexdigit());
        hash(&self.from) && hash(&self.to)
    }

    /// The commits it stands for, short; none until it is saved.
    fn ends(&self) -> Option<String> {
        let short = |hash: &str| hash.chars().take(8).collect::<String>();
        (self.resolved()).then(|| format!("{}..{}", short(&self.from), short(&self.to)))
    }

    /// Its names and the commits they stand for, on one line.
    pub fn line(&self) -> String {
        match self.ends() {
            Some(ends) => format!("{} ({ends})", self.spec),
            None => self.spec.clone(),
        }
    }

    /// The comparison its button opens: what its end has on top of its start.
    fn compare(&self) -> Option<Action> {
        let (from, to) = self.spec.split_once("..")?;
        self.resolved().then(|| Action::Compare {
            base: self.from.clone(),
            base_label: from.to_owned(),
            target: Some(self.to.clone()),
            target_label: to.to_owned(),
            captions: [None, None],
            since_fork: true,
        })
    }
}

/// How a pinned range stands in the repository now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum State {
    /// It has this many commits. `left`: the branch's history had its end when it was saved
    /// and no longer does.
    Commits { count: u64, left: bool },
    /// Its commits are no longer in the repository.
    Missing,
}

/// The ranges to keep: each once, no more than are checked.
pub(super) fn tidy(ranges: &[Range]) -> Vec<Range> {
    let mut kept: Vec<Range> = Vec::new();
    for range in ranges {
        if kept.len() < MAX_RANGES && !kept.iter().any(|k| k.spec == range.spec) {
            kept.push(range.clone());
        }
    }
    kept
}

/// `name` as Git is asked for it: `HEAD`, `@` and a lone `@{…}` are the context's branch,
/// whichever is checked out where the window is open. Not `@{-1}`, the one checked out before.
fn on_branch_of(name: &str, refname: &str) -> String {
    let rest = match (name.strip_prefix("HEAD"), name.strip_prefix('@')) {
        (Some(rest), _)
            if rest.is_empty() || rest.starts_with(['~', '^']) || rest.starts_with("@{") =>
        {
            rest
        }
        (_, Some(rest)) if rest.is_empty() || rest.starts_with(['~', '^']) => rest,
        (_, Some(rest)) if rest.starts_with('{') && !rest.starts_with("{-") => name,
        _ => return name.to_owned(),
    };
    match refname.strip_prefix("refs/heads/") {
        Some(short) if asks_upstream(rest) => format!("{short}{rest}"),
        _ => format!("{refname}{rest}"),
    }
}

/// Whether `rest`, what follows a branch's name, asks for its upstream: Git knows that of the
/// short name alone (`topic@{u}`), and takes it for the branch's whatever tags there are.
fn asks_upstream(rest: &str) -> bool {
    let rest = rest.to_ascii_lowercase();
    ["@{u}", "@{upstream}", "@{push}"]
        .iter()
        .any(|t| rest.starts_with(t))
}

/// Resolves those of `ranges` that aren't yet, against the repository as it is now, for the
/// context of the branch `refname`, at `tip`. The error names the range whose ends aren't
/// commits here.
pub(super) fn resolve(
    repo: &Path,
    refname: &str,
    tip: Option<&str>,
    ranges: &mut [Range],
) -> Result<(), String> {
    for range in ranges.iter_mut().filter(|r| !r.resolved()) {
        // Checked again: a saved file can hold anything.
        let typed = Range::typed(&range.spec);
        let ends = (typed.as_ref().and_then(|r| r.spec.split_once(".."))).and_then(|(from, to)| {
            let commit = |name| super::check::tip(repo, &named(repo, name, refname));
            // The contexts are held meanwhile: nothing is fetched for a name that isn't here.
            git::offline(|| commit(from).zip(commit(to)))
        });
        let Some((from, to)) = ends else {
            return Err(crate::i18n::message(
                "task-context-range-unknown",
                &[("range", range.spec.clone().into())],
            ));
        };
        range.on_branch = tip.is_some_and(|tip| contains(repo, tip, &to));
        (range.from, range.to) = (from, to);
    }
    Ok(())
}

/// Whether the history of `tip` has `commit`.
fn contains(repo: &Path, tip: &str, commit: &str) -> bool {
    let args = ["merge-base", "--is-ancestor", commit, tip];
    git::run_ok_codes(Some(repo), &args, &[0]).is_ok()
}

/// `name` as Git is asked for it: a branch before a tag of its name, which is what Git alone
/// would take.
fn named(repo: &Path, name: &str, refname: &str) -> String {
    let name = on_branch_of(name, refname);
    let end = (name.find(['~', '^']).into_iter().chain(name.find("@{"))).min();
    let (branch, rest) = name.split_at(end.unwrap_or(name.len()));
    if asks_upstream(rest) {
        return name;
    }
    // Asked for by itself: Git reads a longer name ending in `-g<hash>` as that commit.
    let full = format!("refs/heads/{branch}");
    let args = ["show-ref", "--verify", "--quiet", &full];
    match git::run_ok_codes(Some(repo), &args, &[0]) {
        Ok(_) => format!("{full}{rest}"),
        Err(_) => name,
    }
}

/// Pins `range` among `ranges`: one pinned under the same names moves to what they mean now,
/// once it is saved. False when there is no room.
pub(super) fn pin(ranges: &mut Vec<Range>, range: Range) -> bool {
    if let Some(same) = ranges.iter_mut().find(|r| r.spec == range.spec) {
        *same = range;
    } else if ranges.len() < MAX_RANGES {
        ranges.push(range);
    } else {
        return false;
    }
    true
}

/// Pins what is `typed` in the field among `ranges`; nothing typed is fine. The error says why
/// it can't be: it is no range, or there is no room.
pub(super) fn pin_typed(ranges: &mut Vec<Range>, typed: &str) -> Result<(), String> {
    if typed.trim().is_empty() {
        return Ok(());
    }
    let Some(range) = Range::typed(typed) else {
        return Err(crate::i18n::text("task-context-range-help").to_owned());
    };
    pin(ranges, range).then_some(()).ok_or_else(full)
}

/// Why no more can be pinned.
fn full() -> String {
    crate::i18n::message("task-context-range-full", &[("max", MAX_RANGES.into())])
}

impl Window {
    /// Pins the range typed. False when nothing was: it is no range, or there is no room.
    pub(super) fn pin_range(&mut self) -> bool {
        let pinned =
            Range::typed(&self.new_range).is_some_and(|range| pin(&mut self.draft.ranges, range));
        if pinned {
            self.new_range.clear();
        }
        pinned
    }

    /// The draft was saved as `saved`, with `typed` in the range's field: that range is pinned
    /// now, and leaves its field unless something else was typed there since.
    pub(super) fn ranges_were_saved(&mut self, typed: &str, saved: Option<&Saved>) {
        let saved = saved.map_or(&[][..], |saved| &saved.task.ranges);
        adopt(&mut self.draft.ranges, saved);
        let typed = Range::typed(typed);
        let range = typed.and_then(|t| saved.iter().find(|s| s.spec == t.spec));
        if let Some(range) = range
            && pin(&mut self.draft.ranges, range.clone())
            && self.new_range.trim() == range.spec
        {
            self.new_range.clear();
        }
    }
}

/// Gives the ranges of a draft the ends they were just saved with. Only after a save: a range
/// typed again after it was unpinned is to be resolved anew, not to get its old ends back.
fn adopt(draft: &mut [Range], saved: &[Range]) {
    for range in draft.iter_mut().filter(|r| !r.resolved()) {
        if let Some(saved) = saved.iter().find(|s| s.spec == range.spec) {
            *range = saved.clone();
        }
    }
}

/// How each of `ranges` stands, the branch being at `tip` (none: it is gone).
pub(super) fn check(repo: &Path, ranges: &[Range], tip: Option<&str>) -> Vec<(Range, State)> {
    (ranges.iter().take(MAX_RANGES))
        .map(|range| (range.clone(), state(repo, range, tip)))
        .collect()
}

fn state(repo: &Path, range: &Range, tip: Option<&str>) -> State {
    if !range.resolved() {
        return State::Missing;
    }
    let commits = format!("{}..{}", range.from, range.to);
    // Only what is here counts: a partial clone doesn't fetch commits for the window.
    let count = git::offline(|| git::run(Some(repo), &["rev-list", "--count", &commits]))
        .ok()
        .and_then(|out| out.trim().parse().ok());
    let Some(count) = count else {
        return State::Missing;
    };
    let left = range.on_branch && tip.is_some_and(|tip| !contains(repo, tip, &range.to));
    State::Commits { count, left }
}

/// What the window says about a pinned range.
pub(super) fn note(state: &State) -> (String, Tone) {
    match state {
        State::Commits { count, left } => {
            let count = [("count", (*count).into())];
            if *left {
                let text = crate::i18n::message("task-context-range-left", &count);
                (text, Tone::Warning)
            } else {
                let text = crate::i18n::message("task-context-range-commits", &count);
                (text, Tone::Plain)
            }
        }
        State::Missing => (
            crate::i18n::text("task-context-range-missing").into(),
            Tone::Danger,
        ),
    }
}

/// The pinned ranges, each with what became of it and what can be done with it, and a field to
/// pin another.
pub(super) fn show(
    ui: &mut Ui,
    window: &mut Window,
    states: &[(Range, State)],
    acts: &mut Vec<Action>,
    say: &dyn Fn(&mut Ui, &str, Tone),
) {
    ui.label(crate::i18n::text("task-context-ranges"));
    let mut remove = None;
    for (i, range) in window.draft.ranges.iter().enumerate() {
        // Nothing is known yet of one typed since, even if its names were pinned before.
        let state = (states.iter().find(|(read, _)| read == range)).map(|(_, state)| state);
        let (compare, unpin) = row(ui, range, matches!(state, Some(State::Commits { .. })));
        if let (true, Some(compare)) = (compare, range.compare()) {
            acts.push(compare);
            // It opens in the detail panel, which may be folded.
            crate::repo::layout::reveal_details(ui.ctx());
        }
        if unpin {
            remove = Some(i);
        }
        if !range.resolved() {
            say(ui, crate::i18n::text("task-context-range-new"), Tone::Plain);
        } else if let Some((text, tone)) = state.map(note) {
            say(ui, &text, tone);
        }
    }
    if let Some(i) = remove {
        window.draft.ranges.remove(i);
    }
    ui.horizontal(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(&mut window.new_range)
                .id_salt("task-context-range")
                .hint_text(crate::i18n::text("task-context-range-hint"))
                .desired_width(280.0),
        );
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let typed = Range::typed(&window.new_range);
        let known = |r: &Range| window.draft.ranges.iter().any(|k| k.spec == r.spec);
        let room = window.draft.ranges.len() < MAX_RANGES;
        let why_not = if typed.is_some() {
            full()
        } else {
            crate::i18n::text("task-context-range-help").to_owned()
        };
        let can = typed.as_ref().is_some_and(|r| room || known(r));
        let add = ui
            .push_id("range", |ui| {
                ui.add_enabled(
                    can,
                    egui::Button::new(crate::i18n::text("task-context-pin-add")),
                )
                .on_disabled_hover_text(why_not)
            })
            .inner;
        if (add.clicked() || entered) && window.pin_range() {
            // For the next one.
            field.request_focus();
        }
    });
}

/// One range: its names, as wide as there is room, and its buttons. Whether Compare and Unpin
/// were clicked.
fn row(ui: &mut Ui, range: &Range, comparable: bool) -> (bool, bool) {
    let right = egui::Layout::right_to_left(egui::Align::Center);
    ui.horizontal(|ui| {
        ui.with_layout(right, |ui| {
            let unpin = ui.small_button(crate::i18n::text("task-context-pin-remove"));
            let compare = comparable
                && ui
                    .small_button(crate::i18n::text("task-context-range-compare"))
                    .clicked();
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let names = egui::RichText::new(&range.spec).monospace();
                let label = ui.add(egui::Label::new(names).truncate());
                if let Some(ends) = range.ends() {
                    label.on_hover_text(format!("{}\n{ends}", range.spec));
                }
            });
            (compare, unpin.clicked())
        })
        .inner
    })
    .inner
}
