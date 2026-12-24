//! A task context's pinned commit ranges (`main..topic`): the commits an investigation is
//! about. What is typed is resolved once, when the context is saved, so the pin stays on those
//! commits when the branches it was named by move or are rewritten. Opening the context says
//! how many commits it has, and whether they are still in the branch's history.

use std::path::Path;

use egui::Ui;
use serde::{Deserialize, Serialize};

use super::Window;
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
}

impl Range {
    /// `typed` as a range not resolved yet: two names with `..` between them. None when it
    /// isn't one, or when Git could read it as something else (an option, `a...b`).
    pub fn typed(typed: &str) -> Option<Range> {
        let spec = typed.trim();
        let (from, to) = spec.split_once("..")?;
        let name = |n: &str| {
            !n.is_empty()
                && !n.starts_with(['-', '.'])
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
    /// It has this many commits. `on_branch`: the branch's history still has its end; not
    /// known (none) while the branch is gone.
    Commits { count: u64, on_branch: Option<bool> },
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

/// Resolves those of `ranges` that aren't yet, against the repository as it is now. The error
/// names the range whose ends aren't commits here.
pub(super) fn resolve(repo: &Path, ranges: &mut [Range]) -> Result<(), String> {
    for range in ranges.iter_mut().filter(|r| !r.resolved()) {
        let ends = (range.spec.split_once(".."))
            .and_then(|(from, to)| super::check::tip(repo, from).zip(super::check::tip(repo, to)));
        let Some((from, to)) = ends else {
            return Err(crate::i18n::message(
                "task-context-range-unknown",
                &[("range", range.spec.clone().into())],
            ));
        };
        (range.from, range.to) = (from, to);
    }
    Ok(())
}

/// Gives the ranges of a draft the ends they were saved with, once they are.
pub(super) fn adopt(draft: &mut [Range], saved: &[Range]) {
    for range in draft.iter_mut().filter(|r| !r.resolved()) {
        if let Some(saved) = saved.iter().find(|s| s.spec == range.spec) {
            *range = saved.clone();
        }
    }
}

/// How each of `ranges` stands, the branch being at `tip` (none: it is gone).
pub(super) fn check(repo: &Path, ranges: &[Range], tip: Option<&str>) -> Vec<(String, State)> {
    (ranges.iter().take(MAX_RANGES))
        .map(|range| (range.spec.clone(), state(repo, range, tip)))
        .collect()
}

fn state(repo: &Path, range: &Range, tip: Option<&str>) -> State {
    if !range.resolved() {
        return State::Missing;
    }
    let commits = format!("{}..{}", range.from, range.to);
    let count = git::run(Some(repo), &["rev-list", "--count", &commits])
        .ok()
        .and_then(|out| out.trim().parse().ok());
    let Some(count) = count else {
        return State::Missing;
    };
    let on_branch = tip.map(|tip| {
        let args = ["merge-base", "--is-ancestor", &range.to, tip];
        git::run_ok_codes(Some(repo), &args, &[0]).is_ok()
    });
    State::Commits { count, on_branch }
}

/// What the window says about a pinned range.
pub(super) fn note(state: &State) -> (String, Tone) {
    match state {
        State::Commits { count, on_branch } => {
            let count = [("count", (*count).into())];
            if *on_branch == Some(false) {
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
    states: &[(String, State)],
    acts: &mut Vec<Action>,
    say: &dyn Fn(&mut Ui, &str, Tone),
) {
    ui.label(crate::i18n::text("task-context-ranges"));
    let mut remove = None;
    for (i, range) in window.draft.ranges.iter().enumerate() {
        let state = (states.iter().find(|(spec, _)| *spec == range.spec)).map(|(_, state)| state);
        ui.horizontal(|ui| {
            ui.monospace(&range.spec);
            if matches!(state, Some(State::Commits { .. }))
                && let Some(compare) = range.compare()
                && ui
                    .small_button(crate::i18n::text("task-context-range-compare"))
                    .clicked()
            {
                acts.push(compare);
            }
            if ui
                .small_button(crate::i18n::text("task-context-pin-remove"))
                .clicked()
            {
                remove = Some(i);
            }
        });
        if let Some((text, tone)) = state.map(note) {
            say(ui, &text, tone);
        }
    }
    if let Some(i) = remove {
        window.draft.ranges.remove(i);
    }
    ui.horizontal(|ui| {
        let field = ui.add(
            egui::TextEdit::singleline(&mut window.new_range)
                .hint_text(crate::i18n::text("task-context-range-hint"))
                .desired_width(280.0),
        );
        let entered = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let range = Range::typed(&window.new_range);
        let room = window.draft.ranges.len() < MAX_RANGES;
        let add = ui
            .push_id("range", |ui| {
                ui.add_enabled(
                    range.is_some() && room,
                    egui::Button::new(crate::i18n::text("task-context-pin-add")),
                )
            })
            .inner;
        if let Some(range) = range
            && room
            && (add.clicked() || entered)
        {
            if !window.draft.ranges.iter().any(|r| r.spec == range.spec) {
                window.draft.ranges.push(range);
            }
            window.new_range.clear();
        }
    });
}
