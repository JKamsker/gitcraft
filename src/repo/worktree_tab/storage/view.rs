//! The _Worktree storage_ window: a box per linked worktree with what was found in it, and the
//! hibernated ones below.

use std::path::{Path, PathBuf};

use egui::{RichText, Ui};

use super::jobs::why;
use super::{Final, Found, Seen, StorageAct, Window};
use crate::git::worktree_cleanup::Blocker;
use crate::git::worktree_cleanup::build_output::Plan;
use crate::git::worktree_cleanup::hibernation::{Back, Detached, Listed, Look};
use crate::i18n::{message, text};
use crate::repo::{Action, RepoTab};
use crate::theme::{self, Tokens};

/// A linked worktree as the window names it.
struct Linked {
    path: PathBuf,
    name: String,
    next_step: Option<String>,
}

impl RepoTab {
    pub(in crate::repo) fn worktree_storage_window(
        &mut self,
        ctx: &egui::Context,
        acts: &mut Vec<Action>,
    ) {
        let Some(first) = (self.worktree_storage.window.as_ref()).map(|w| w.first.clone()) else {
            return;
        };
        let mut linked: Vec<Linked> = (self.worktrees.iter())
            // The main one only when it was asked about: what keeps it is said then.
            .filter(|w| !w.bare && (!w.main || Some(&w.path) == first.as_ref()))
            .map(|w| Linked {
                path: w.path.clone(),
                name: w.branch.clone().unwrap_or_else(|| w.name()),
                next_step: (w.branch.as_deref())
                    .and_then(|b| self.task_next_step(b))
                    .filter(|step| !step.is_empty())
                    .map(str::to_owned),
            })
            .collect();
        linked.sort_by_key(|w| Some(&w.path) != first.as_ref());
        let steps: Vec<Option<String>> = self.hibernated_next_steps();
        let idle = self.busy_op.is_none();
        let id = self.worktree_storage_window_id();
        let Some(window) = &mut self.worktree_storage.window else {
            return;
        };
        let mut open = true;
        let mut asked = Vec::new();
        egui::Window::new(text("worktree-storage-title"))
            .id(id)
            .open(&mut open)
            .default_size([620.0, 520.0])
            .show(ctx, |ui| {
                // Above what scrolls: the entry asked about can be far down.
                standing(ui, window);
                egui::ScrollArea::vertical()
                    .max_height(620.0)
                    .show(ui, |ui| body(ui, window, &linked, &steps, idle, &mut asked));
            });
        if !open {
            asked.push(StorageAct::Close);
        }
        acts.extend(asked.into_iter().map(Action::WorktreeStorage));
    }

    pub(in crate::repo) fn worktree_storage_window_id(&self) -> egui::Id {
        egui::Id::new(("worktree-storage", &self.path))
    }

    /// Closes the window for Esc (one in which something runs stays); whether it is open.
    pub(in crate::repo) fn escape_worktree_storage(&self, acts: &mut Vec<Action>) -> bool {
        let open = self.worktree_storage.window.is_some();
        acts.extend(open.then_some(Action::WorktreeStorage(StorageAct::Close)));
        open
    }

    /// The next step saved for each hibernated worktree's branch.
    fn hibernated_next_steps(&self) -> Vec<Option<String>> {
        let window = self.worktree_storage.window.as_ref();
        let listed = window.and_then(|w| w.hibernated.as_ref()?.as_ref().ok());
        (listed.into_iter().flatten())
            .map(|h| self.task_next_step(&h.record.branch))
            .map(|step| step.filter(|s| !s.is_empty()).map(str::to_owned))
            .collect()
    }
}

fn dim(ui: &mut Ui, line: &str) {
    let color = Tokens::get(ui.ctx()).text_dim;
    ui.add(egui::Label::new(RichText::new(line).color(color).small()).wrap());
}

/// What the last step said, and that one runs.
fn standing(ui: &mut Ui, window: &Window) {
    let t = Tokens::get(ui.ctx());
    if let Some((said, failed)) = &window.said {
        let color = if *failed { t.danger } else { t.text };
        ui.add(egui::Label::new(RichText::new(said).color(color)).wrap());
    }
    if window.running {
        ui.add(crate::spinner::Spinner::new());
    }
}

fn body(
    ui: &mut Ui,
    window: &mut Window,
    linked: &[Linked],
    steps: &[Option<String>],
    idle: bool,
    asked: &mut Vec<StorageAct>,
) {
    let t = Tokens::get(ui.ctx());
    ui.set_min_width(420.0);
    if window.unavailable {
        dim(ui, text("worktree-storage-remote"));
        return;
    }
    dim(ui, text("worktree-storage-intro"));
    ui.add_space(6.0);
    let can = idle && !window.running;
    if linked.is_empty() {
        ui.label(text("worktree-storage-none"));
    }
    for worktree in linked {
        let seen = window.seen.get_mut(&worktree.path);
        framed(ui, &t, |ui| row(ui, worktree, seen, can, asked));
    }
    ui.add_space(8.0);
    ui.label(
        RichText::new(text("worktree-storage-hibernated-heading")).font(theme::semibold(12.5)),
    );
    match &window.hibernated {
        None => {
            ui.add(crate::spinner::Spinner::new());
        }
        Some(Err(e)) => {
            ui.colored_label(t.danger, e);
        }
        Some(Ok(all)) if all.is_empty() => dim(ui, text("worktree-storage-hibernated-none")),
        Some(Ok(all)) => {
            // Read again after a step: until then these may not be there any more.
            let can = can && window.listing.is_none();
            for (listed, step) in all.iter().zip(steps) {
                let armed = (window.armed.as_ref())
                    .filter(|(id, _)| *id == listed.record.id)
                    .map(|(_, step)| *step);
                framed(ui, &t, |ui| {
                    hibernated(ui, listed, step.as_deref(), armed, can, asked);
                });
            }
        }
    }
}

fn framed(ui: &mut Ui, t: &Tokens, contents: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .stroke(egui::Stroke::new(1.0, t.field_border))
        .corner_radius(t.radius_sm)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui);
        });
    ui.add_space(4.0);
}

fn heading(ui: &mut Ui, name: &str, path: &Path, step: Option<&str>) {
    let t = Tokens::get(ui.ctx());
    ui.add(egui::Label::new(RichText::new(name).font(theme::medium(12.5))).truncate());
    let folder = RichText::new(path.to_string_lossy())
        .font(theme::mono(11.0))
        .color(t.text_faint);
    ui.add(egui::Label::new(folder).wrap().selectable(true));
    if let Some(step) = step {
        let step = message(
            "task-context-menu-next",
            &[("step", step.to_owned().into())],
        );
        dim(ui, &step);
    }
}

fn row(
    ui: &mut Ui,
    worktree: &Linked,
    seen: Option<&mut Seen>,
    can: bool,
    asked: &mut Vec<StorageAct>,
) {
    let path = &worktree.path;
    heading(ui, &worktree.name, path, worktree.next_step.as_deref());
    let pending = seen.as_ref().is_some_and(|s| s.pending.is_some());
    let label = match &seen {
        Some(_) => "worktree-cleanup-look-again",
        None => "worktree-storage-look",
    };
    let button = egui::Button::new(text(label)).small();
    if ui.add_enabled(can && !pending, button).clicked() {
        asked.push(StorageAct::Look(path.clone()));
    }
    if pending {
        ui.add(crate::spinner::Spinner::new());
    }
    let Some(seen) = seen else {
        return;
    };
    match &seen.found {
        None => {}
        Some(Err(e)) => {
            ui.colored_label(Tokens::get(ui.ctx()).danger, e);
        }
        Some(Ok(Found { build, hibernation })) => {
            if build_output(ui, build, &mut seen.delete_build, can) {
                asked.push(StorageAct::DeleteBuild(path.clone()));
            }
            if hibernate(ui, hibernation, &mut seen.hibernate, can) {
                asked.push(StorageAct::Hibernate(path.clone()));
            }
        }
    }
}

/// What keeps something from being done, when anything does.
fn keeps(ui: &mut Ui, id: &str, blockers: &[Blocker]) -> bool {
    if !blockers.is_empty() {
        dim(ui, &message(id, &[("why", why(blockers).into())]));
    }
    !blockers.is_empty()
}

/// The box that agrees and the button it lets through; whether that was clicked.
fn agreed(
    ui: &mut Ui,
    agree: &mut bool,
    question: String,
    button: &'static str,
    can: bool,
) -> bool {
    ui.checkbox(agree, question);
    let danger = Tokens::get(ui.ctx()).danger;
    let button = egui::Button::new(RichText::new(text(button)).color(danger));
    ui.add_enabled(can && *agree, button).clicked()
}

fn build_output(ui: &mut Ui, plan: &Plan, agree: &mut bool, can: bool) -> bool {
    ui.separator();
    if keeps(ui, "worktree-storage-build-kept", &plan.blockers) {
        return false;
    }
    for scope in &plan.scopes {
        let line = message(
            "worktree-storage-build-scope",
            &[
                ("path", scope.folder.display().to_string().into()),
                ("count", scope.names.len().into()),
            ],
        );
        let names: Vec<_> = (scope.names.iter().take(40))
            .map(|n| n.to_string_lossy())
            .collect();
        let mut tip = names.join("\n");
        if scope.names.len() > names.len() {
            tip.push_str("\n…");
        }
        let line = RichText::new(line).font(theme::mono(11.0));
        ui.add(egui::Label::new(line).wrap()).on_hover_text(tip);
    }
    if plan.kept_count > 0 {
        let mut tip: Vec<_> = plan.kept.iter().map(|p| p.display().to_string()).collect();
        if plan.kept_count > tip.len() {
            tip.push("…".to_owned());
        }
        let left = message(
            "worktree-storage-build-left",
            &[("count", plan.kept_count.into())],
        );
        ui.label(RichText::new(left).small())
            .on_hover_text(tip.join("\n"));
    }
    let question = message(
        "worktree-storage-build-agree",
        &[("size", plan.size.describe().into())],
    );
    agreed(ui, agree, question, "worktree-storage-build-delete", can)
}

fn hibernate(ui: &mut Ui, look: &Look, agree: &mut bool, can: bool) -> bool {
    ui.separator();
    if keeps(ui, "worktree-storage-hibernate-kept", &look.blockers) {
        return false;
    }
    let found = &look.found;
    let question = message(
        "worktree-storage-hibernate-agree",
        &[
            ("size", found.footprint.describe().into()),
            ("ignored", found.ignored.len().into()),
            ("ignored-size", found.ignored_size.describe().into()),
        ],
    );
    agreed(ui, agree, question, "worktree-storage-hibernate", can)
}

fn hibernated(
    ui: &mut Ui,
    listed: &Listed,
    step: Option<&str>,
    armed: Option<Final>,
    can: bool,
    asked: &mut Vec<StorageAct>,
) {
    let record = &listed.record;
    heading(ui, &record.branch, &record.path, step);
    dim(ui, &stands(listed, crate::git::now()));
    if listed.occupied {
        dim(ui, text("worktree-storage-occupied"));
    }
    if let Some(detached) = &listed.detached {
        dim(ui, &would_be_detached(detached));
    }
    let kept = listed.retained.is_some();
    if kept && !record.repositories.is_empty() {
        let paths = record.repositories.join(", ");
        dim(
            ui,
            &message("worktree-storage-repositories", &[("paths", paths.into())]),
        );
    }
    ui.horizontal_wrapped(|ui| {
        let restore = egui::Button::new(text("worktree-storage-restore")).small();
        if ui.add_enabled(can && !listed.occupied, restore).clicked() {
            asked.push(StorageAct::Restore(record.id.clone()));
        }
        ui.add_enabled_ui(can, |ui| {
            if kept {
                let sure = message(
                    "worktree-storage-purge-sure",
                    &[("ignored", record.ignored.into())],
                );
                let label = match armed {
                    Some(Final::Purge) => sure,
                    _ => text("worktree-storage-purge").to_owned(),
                };
                if ui.small_button(label).clicked() {
                    asked.push(StorageAct::Purge(record.id.clone()));
                }
            }
            let label = text(match armed {
                Some(Final::Forget) => "worktree-storage-forget-sure",
                _ => "worktree-storage-forget",
            });
            let forget = ui.add_enabled(!kept, egui::Button::new(label).small());
            if forget
                .on_hover_text(text("worktree-storage-forget-tip"))
                .on_disabled_hover_text(text("worktree-hibernate-still-kept"))
                .clicked()
            {
                asked.push(StorageAct::Forget(record.id.clone()));
            }
        });
    });
}

/// "Hibernated 3 days ago at 1a2b3c4; its folder is kept…".
fn stands(listed: &Listed, now: i64) -> String {
    let record = &listed.record;
    let id = match listed.retained {
        _ if listed.returned => "worktree-storage-returned",
        Some(_) => "worktree-storage-stands-kept",
        None => "worktree-storage-stands-purged",
    };
    let when = crate::git::relative_time(record.saved, now);
    message(
        id,
        &[
            ("when", when.into()),
            ("commit", short(&record.head).to_owned().into()),
        ],
    )
}

fn would_be_detached(why: &Detached) -> String {
    match why {
        Detached::Gone => text("worktree-storage-branch-gone").to_owned(),
        Detached::Moved(to) => message(
            "worktree-storage-branch-moved",
            &[("to", short(to).to_owned().into())],
        ),
        Detached::Elsewhere(path) => message(
            "worktree-storage-branch-elsewhere",
            &[("path", path.display().to_string().into())],
        ),
    }
}

/// What restoring says.
pub(super) fn came_back(back: &Back) -> String {
    let mut said = text(if back.whole {
        "worktree-storage-back-whole"
    } else {
        "worktree-storage-back-new"
    })
    .to_owned();
    if let Some(why) = &back.detached {
        said.push(' ');
        said.push_str(&would_be_detached(why));
    }
    if let Some(detail) = &back.complaint {
        said.push(' ');
        said.push_str(&crate::i18n::message(
            "workspace-manifest-hook",
            &[("detail", detail.clone().into())],
        ));
    }
    said
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}
