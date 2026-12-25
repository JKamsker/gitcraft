//! The task context's background writes: saving and removing the window's context, and taking
//! over or removing one whose branch is gone. Each holds the contexts while it lets them follow
//! the branches renamed meanwhile, makes sure that what it replaces or removes is what the user
//! was shown, and writes.

use std::path::Path;

use super::follow::{self, Followed};
use super::held::hold;
use super::leftovers::whole;
use super::store::{self, Saved};
use super::{Draft, Stored, check, now, ranges, refname, same_save, short_name};
use crate::repo::RepoTab;

/// The contexts, held, for a write.
struct Place<'a> {
    repo: &'a Path,
    folder: &'a Path,
    /// The window's branch and the contexts now.
    followed: &'a Followed,
}

/// What a write is about, and what it means for the window's draft.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The draft was saved.
    Save,
    /// The context and the draft go.
    Remove,
    /// Another branch's context came: the draft is filled in from it.
    Adopt,
    /// Another branch's context went: nothing to do with the draft, nor with what is saved
    /// for the window's branch.
    Discard,
}

/// What came of a write.
enum Outcome {
    /// Done: what is saved for the window's branch now.
    Done(Followed, Option<Saved>),
    /// Not done: something else is saved for the branch than the user was shown.
    Changed(Followed, Stored),
}

impl RepoTab {
    /// Saves what the window holds (removes the context when it holds nothing).
    pub(super) fn save_task_context(&mut self, ctx: &egui::Context) {
        let Some(window) = &mut self.task_context.window else {
            return;
        };
        if window.pending.is_some() || window.unavailable {
            return;
        }
        let mut task = window.draft.task();
        // A range typed and not pinned yet is meant too. It stays in its field, and what is
        // pinned as it is, until it is saved: its names may be wrong.
        if let Err(why) = ranges::pin_typed(&mut task.ranges, &window.new_range) {
            let text = crate::i18n::message("task-context-range-refused", &[("why", why.into())]);
            window.said = Some((text, true));
            return;
        }
        let here = self.path.clone();
        let done = crate::i18n::text("task-context-saved").to_owned();
        self.write_task_context(ctx, done, Kind::Save, move |place| {
            let name = &place.followed.name;
            let tip = check::tip(place.repo, name);
            ranges::resolve(place.repo, name, tip.as_deref(), &mut task.ranges)?;
            store::save(place.folder, name, tip, &here, task, now())
        });
    }

    /// Removes the window's context, and what is typed with it.
    pub(super) fn delete_task_context(&mut self, ctx: &egui::Context) {
        let done = crate::i18n::text("task-context-removed").to_owned();
        self.write_task_context(ctx, done, Kind::Remove, move |place| {
            store::delete(place.folder, &place.followed.name)?;
            Ok(None)
        });
    }

    /// Makes the context of `from`, a branch that is gone, the one of the window's branch.
    pub(super) fn adopt_task_context(&mut self, from: &str, ctx: &egui::Context) {
        let window = self.task_context.window.as_ref();
        let Some(saved) = window.filter(|w| w.adopts()).and_then(|w| w.leftover(from)) else {
            return;
        };
        let done = crate::i18n::text("task-context-adopted").to_owned();
        self.write_task_context(ctx, done, Kind::Adopt, move |place| {
            place.still_left_over(&saved)?;
            if place.followed.gone {
                return Err(crate::i18n::text("task-context-gone-none").to_owned());
            }
            let occupied = || crate::i18n::text("task-context-adopt-occupied").to_owned();
            store::rename(place.folder, &saved, &place.followed.name, now())?
                .ok_or_else(occupied)
                .map(Some)
        });
    }

    /// Removes the context of `from`, a branch that is gone.
    pub(super) fn discard_task_context(&mut self, from: &str, ctx: &egui::Context) {
        let window = self.task_context.window.as_ref();
        let Some(saved) = window.and_then(|w| w.leftover(from)) else {
            return;
        };
        let args = [("branch", short_name(from).to_owned().into())];
        let done = crate::i18n::message("task-context-discarded", &args);
        self.write_task_context(ctx, done, Kind::Discard, move |place| {
            place.still_left_over(&saved)?;
            store::delete(place.folder, &saved.refname)?;
            Ok(None)
        });
    }

    /// Runs `write` in the background unless something is under way, then says how it went
    /// (`done` when it did), reads the context again and lets the switcher's list be read
    /// again. `write` answers with what is saved for the window's branch then. All but
    /// [`Kind::Discard`] are refused when that isn't what the user was shown before.
    fn write_task_context(
        &mut self,
        ctx: &egui::Context,
        done: String,
        kind: Kind,
        write: impl FnOnce(Place<'_>) -> Result<Option<Saved>, String> + Send + 'static,
    ) {
        let repo = self.path.clone();
        let Some(window) = &mut self.task_context.window else {
            return;
        };
        if window.pending.is_some() || window.unavailable {
            return;
        }
        self.task_context.requests += 1;
        let request = self.task_context.requests;
        (window.pending, window.saving) = (Some(request), kind == Kind::Save);
        let (name, since) = (refname(&window.branch), window.since);
        let base = (kind != Kind::Discard).then(|| window.base.clone());
        let (typed, typed_range) = (window.draft.clone(), window.new_range.clone());
        let work = move || run(&repo, &name, since, base.as_ref(), write);
        self.then_or(ctx, false, Err, work, move |tab, result, ctx| {
            tab.task_context.index_read = None;
            let Some(window) = tab.asking_task_context(request) else {
                return;
            };
            (window.pending, window.saving) = (None, false);
            window.said = Some(match result {
                Ok(Outcome::Done(followed, saved)) => {
                    window.known_as(&followed);
                    match kind {
                        Kind::Save => {
                            window.ranges_were_saved(&typed_range, saved.as_ref());
                            window.base = Ok(saved);
                        }
                        Kind::Remove => {
                            if window.draft == typed {
                                window.draft = Draft::default();
                            }
                            if window.new_range == typed_range {
                                window.new_range.clear();
                            }
                            window.base = Ok(saved);
                        }
                        // What was typed meanwhile stays, and a save of it is refused first.
                        Kind::Adopt => window.take_in(&Ok(saved)),
                        Kind::Discard => {}
                    }
                    (done, false)
                }
                Ok(Outcome::Changed(followed, stored)) => {
                    window.known_as(&followed);
                    let text = changed_line(&window.branch, &stored);
                    // Shown now, in the fields or the text: doing it again replaces it.
                    window.take_in(&stored);
                    window.base = stored;
                    (text, true)
                }
                Err(e) => (e, true),
            });
            tab.settle_left_task_contexts();
            let idle = |w: &super::Window| w.pending.is_none();
            if tab.task_context.window.as_ref().is_some_and(idle) {
                tab.read_task_context(ctx);
            }
        });
    }
}

impl Place<'_> {
    /// Refuses when `saved` isn't the context of a branch that is gone any more, or another
    /// than the one shown.
    fn still_left_over(&self, saved: &Saved) -> Result<(), String> {
        if self.followed.leftovers.contains(saved) {
            return Ok(());
        }
        Err(crate::i18n::text("task-context-leftover-changed").to_owned())
    }
}

/// Runs `write` for the branch that was called `name` at the time `since`, unless what is saved
/// for it isn't `base`.
fn run(
    repo: &Path,
    name: &str,
    since: i64,
    base: Option<&Stored>,
    write: impl FnOnce(Place<'_>) -> Result<Option<Saved>, String>,
) -> Result<Outcome, String> {
    let folder = store::folder(repo)?;
    let held = hold(&folder)?;
    let followed = match follow::follow(repo, &folder, name, since, &held) {
        Ok(followed) => followed,
        // The reflogs can't be read (a damaged branch is enough): a branch that is there keeps
        // its name, unless its own reflog says that it was made since.
        Err(_)
            if check::tip(repo, name).is_some()
                && follow::oldest(repo, name).is_none_or(|at| at <= since) =>
        {
            Followed {
                name: name.to_owned(),
                since,
                ..Followed::default()
            }
        }
        Err(e) => {
            let args = [("error", e.into())];
            return Err(crate::i18n::message("task-context-renames-unknown", &args));
        }
    };
    let stored = store::load(&folder, &followed.name);
    if base.is_some_and(|base| !same_save(base, &stored)) {
        return Ok(Outcome::Changed(followed, stored));
    }
    let place = Place {
        repo,
        folder: &folder,
        followed: &followed,
    };
    let saved = write(place)?;
    Ok(Outcome::Done(followed, saved))
}

/// What the window says when something else than it showed is saved for `branch`.
fn changed_line(branch: &str, stored: &Stored) -> String {
    let branch = ("branch", branch.to_owned().into());
    match stored {
        Ok(Some(saved)) => {
            let args = [branch, ("text", whole(saved).into())];
            crate::i18n::message("task-context-changed", &args)
        }
        Ok(None) => crate::i18n::message("task-context-changed-none", &[branch]),
        Err(_) => crate::i18n::message("task-context-changed-unreadable", &[branch]),
    }
}
