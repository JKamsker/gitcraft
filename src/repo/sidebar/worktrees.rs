//! The repository's worktrees.

use crate::repo::terminals::TerminalAct;
use egui::{Align2, Rect, Response, Ui, pos2, vec2};

use super::menu_plans::{prune_worktrees, remove_worktree, toggle_worktree_lock};
use crate::a11y::labels;
use crate::git::Worktree;
use crate::icons;
use crate::menu_item::MenuItem;
use crate::repo::pinned_sections::{Button, Header, Sections};
use crate::repo::{Action, Dialog, Refresh, RepoTab, widgets, worktree_tab};
use crate::settings::Settings;
use crate::theme::{self, Tokens};

impl RepoTab {
    pub(super) fn worktree_section(
        &self,
        ui: &mut Ui,
        acts: &mut Vec<Action>,
        idle: bool,
        sections: &mut Sections,
    ) {
        let open = sections.add(
            ui,
            Header {
                key: "worktrees",
                icon: "folder-tree",
                title: crate::i18n::text("repo-core-3562"),
                count: self.worktrees.len(),
                default_open: true,
                button: Some(Button {
                    icon: "plus",
                    tooltip: crate::i18n::text("repo-core-3563"),
                    action: idle.then(|| {
                        Action::Dialog(Dialog::add_worktree(&self.path, None, &self.refs.head))
                    }),
                }),
            },
        );
        if !open {
            return;
        }
        let same_tab = Settings::get(ui.ctx()).worktrees_in_same_tab;
        let any_prunable = self.worktrees.iter().any(|w| w.prunable.is_some());
        for wt in &self.worktrees {
            let fenced = self.fence.violations(&wt.path);
            let mut tip = worktree_tip(wt, same_tab);
            if !fenced.is_empty() {
                tip.push_str(&crate::i18n::message(
                    "repo-core-3564",
                    &[(
                        "fenced",
                        crate::repo::fence_view::list_violations(fenced)
                            .to_string()
                            .into(),
                    )],
                ));
            } else if let Some(e) = self.fence.error(&wt.path) {
                tip.push_str(&crate::i18n::message(
                    "repo-core-3565",
                    &[("e", e.to_string().into())],
                ));
            }
            let r = worktree_row(ui, wt, self.fence.red(&wt.path)).on_hover_text(tip);
            let can_open = !wt.current && wt.prunable.is_none();
            if r.double_clicked() && can_open {
                acts.push(Action::OpenWorktree(wt.path.clone()));
            } else if r.clicked() && !wt.head.is_empty() {
                acts.push(Action::SelectHash(wt.head.clone()));
            }
            crate::menu_item::context(&r)
                .style(crate::theme::menu_style)
                .show(|ui| {
                    worktree_menu_items(ui, acts, wt, idle, same_tab, can_open, any_prunable);
                });
        }
    }
}

/// A worktree: its icon (a dot for uncommitted changes), name, branch and what is wrong with it;
/// red when it touched the agent fence (`fenced`).
fn worktree_row(ui: &mut Ui, wt: &Worktree, fenced: bool) -> Response {
    let t = Tokens::get(ui.ctx());
    // Known by its folder, not its place: one added or removed in the terminal shifts the rows,
    // and a menu left open (Lock, Prune…) must stay this worktree's.
    let (rect, r) = widgets::keyed_row(ui, 36.0, ("worktree-row", &wt.path));
    widgets::a11y(&r, egui::WidgetType::Button, || {
        let notes = [
            (wt.current, crate::i18n::text("repo-core-3567")),
            (wt.locked.is_some(), crate::i18n::text("repo-core-3568")),
            (wt.prunable.is_some(), crate::i18n::text("repo-core-3569")),
        ];
        let path = crate::remote::display(&wt.path);
        labels::worktree(&path, wt.branch.as_deref(), wt.changes, &notes)
    });
    let painter = ui.painter_at(rect);
    if wt.current {
        painter.rect_filled(rect, 0.0, t.accent.gamma_multiply(0.14));
    }
    if fenced {
        painter.rect_filled(rect, 0.0, t.danger.gamma_multiply(0.16));
        painter.rect_filled(
            Rect::from_min_size(rect.min, vec2(3.0, rect.height())),
            0.0,
            t.danger,
        );
    }
    if r.hovered() {
        painter.rect_filled(rect, 0.0, t.hover);
    }
    let y = rect.center().y;
    let icon_at = pos2(rect.left() + 34.0, y);
    if worktree_tab::changes_elsewhere(wt).is_some() {
        worktree_tab::paint_dirty(&painter, &t, icon_at);
    } else {
        let icon = if wt.current { "check" } else { "folder-git-2" };
        icons::paint(
            ui,
            Rect::from_center_size(icon_at, vec2(16.0, 16.0)),
            icon,
            14.0,
            if wt.current { t.accent } else { t.text_faint },
        );
    }
    let font = if wt.current {
        theme::semibold(12.5)
    } else {
        egui::FontId::proportional(12.5)
    };
    let mut right = rect.right() - 8.0;
    for (on, label, color) in [
        (fenced, "fence", t.danger),
        (
            wt.prunable.is_some(),
            crate::i18n::text("repo-core-3571"),
            t.danger,
        ),
        (
            wt.locked.is_some(),
            crate::i18n::text("repo-core-3568"),
            t.warning,
        ),
        (wt.main, "main", t.text_faint),
    ] {
        if on {
            let r = painter.text(
                pos2(right, y),
                Align2::RIGHT_CENTER,
                label,
                theme::medium(10.5),
                color,
            );
            right = r.left() - 6.0;
        }
    }
    let clip = painter.with_clip_rect(Rect::from_min_max(rect.min, pos2(right, rect.bottom())));
    clip.text(
        pos2(rect.left() + 48.0, y - 7.0),
        Align2::LEFT_CENTER,
        wt.name(),
        font,
        t.text,
    );
    let sub = match (&wt.branch, wt.bare) {
        (_, true) => crate::i18n::text("repo-core-3572").to_owned(),
        (Some(branch), _) => branch.clone(),
        (None, _) => crate::i18n::message(
            "repo-core-3573",
            &[(
                "head",
                wt.head.get(..8).unwrap_or(&wt.head).to_string().into(),
            )],
        ),
    };
    clip.text(
        pos2(rect.left() + 48.0, y + 8.0),
        Align2::LEFT_CENTER,
        sub,
        egui::FontId::proportional(11.0),
        t.text_faint,
    );
    r
}

/// The hover text of a worktree: where it is, what is going on in it, how to open it.
fn worktree_tip(wt: &Worktree, same_tab: bool) -> String {
    let mut tip = wt.path.display().to_string();
    if let Some(line) = worktree_tab::changes_line(wt) {
        tip.push_str(&format!("\n{line}"));
    }
    if let Some(reason) = wt.locked.as_deref().filter(|r| !r.is_empty()) {
        tip.push_str(&crate::i18n::message(
            "repo-core-3575",
            &[("reason", reason.to_string().into())],
        ));
    }
    if let Some(reason) = &wt.prunable {
        tip.push_str(&crate::i18n::message(
            "repo-core-3576",
            &[("reason", reason.to_string().into())],
        ));
    }
    if !wt.current {
        tip.push_str(if same_tab {
            crate::i18n::text("repo-core-3577")
        } else {
            crate::i18n::text("repo-core-3535")
        });
    }
    tip
}

fn worktree_menu_items(
    ui: &mut Ui,
    acts: &mut Vec<Action>,
    wt: &Worktree,
    idle: bool,
    same_tab: bool,
    can_open: bool,
    any_prunable: bool,
) {
    // As git (and a shell) on the worktree's machine names it.
    let path = crate::remote::git_path(&wt.path);
    if same_tab
        && crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3453"))
            .icon("eye")
            .refused((!can_open).then_some(if wt.current {
                crate::i18n::text("repo-core-3578")
            } else {
                crate::i18n::text("repo-core-3579")
            }))
            .show(ui)
            .clicked()
    {
        acts.push(Action::OpenWorktree(wt.path.clone()));
    }
    let new_tab = if same_tab {
        crate::i18n::text("repo-core-3521")
    } else {
        crate::i18n::text("repo-core-3580")
    };
    if crate::menu_item::MenuItem::new(new_tab)
        .icon("command")
        .refused((!can_open).then_some(if wt.current {
            crate::i18n::text("repo-core-3578")
        } else {
            crate::i18n::text("repo-core-3579")
        }))
        .show(ui)
        .clicked()
    {
        acts.push(Action::OpenTab(wt.path.clone()));
    }
    if crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3581"))
        .icon("square-terminal")
        .show(ui)
        .clicked()
    {
        acts.push(Action::Terminal(TerminalAct::New {
            shell: None,
            cwd: Some(wt.path.clone()),
        }));
    }
    let openable = crate::remote::openable_here(&wt.path).is_ok();
    if crate::menu_item::MenuItem::new(crate::repo::reveal_label())
        .icon("folder-open")
        .refused((!openable).then_some(crate::i18n::text("repo-core-3583")))
        .show(ui)
        .clicked()
    {
        let _ = crate::remote::open_here(wt.path.clone());
    }
    if crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3525"))
        .icon("copy")
        .show(ui)
        .clicked()
    {
        ui.ctx().copy_text(path.clone());
    }
    if crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3584"))
        .icon("command")
        .show(ui)
        .on_hover_text(crate::i18n::text("repo-core-3585"))
        .clicked()
    {
        acts.push(Action::OpenCollisions);
    }
    if crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3586"))
        .icon("command")
        .show(ui)
        .on_hover_text(crate::i18n::text("repo-core-3587"))
        .clicked()
    {
        acts.push(Action::OpenFence);
    }
    if !wt.main
        && crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3588"))
            .icon("command")
            .refused(
                wt.head
                    .is_empty()
                    .then_some(crate::i18n::text("repo-core-3589")),
            )
            .show(ui)
            .on_hover_text(crate::i18n::text("repo-core-3590"))
            .clicked()
    {
        acts.push(Action::OpenDrift(wt.path.clone()));
    }
    if !wt.main {
        crate::repo::RepoTab::worktree_storage_menu_item(ui, acts, &wt.path);
        ui.separator();
        let locked = wt.locked.is_some();
        let label = if locked { "Unlock" } else { "Lock" };
        if crate::menu_item::MenuItem::new(crate::repo::messages::display_operation(label))
            .icon("command")
            .enabled(idle)
            .show(ui)
            .clicked()
        {
            acts.push(Action::Ops {
                label: format!("{label} worktree {}", wt.name()),
                ops: toggle_worktree_lock(&path, locked),
                refresh: Refresh::All,
            });
        }
        if MenuItem::new(crate::i18n::text("repo-core-3499"))
            .icon("minus")
            .enabled(idle)
            .refused(wt.current.then_some(crate::i18n::text("repo-core-3596")))
            .show(ui)
            .clicked()
        {
            // Detached, no branch stays to hold the commits made there.
            let (asks, force) = if wt.branch.is_some() {
                ("repo-core-3598", "repo-core-3599")
            } else {
                (
                    "repo-worktree-remove-detached",
                    "repo-worktree-remove-detached-force",
                )
            };
            acts.push(Action::Dialog(Dialog::confirm(
                "Remove worktree",
                crate::i18n::message(asks, &[("path", path.to_string().into())]),
                crate::i18n::text("repo-core-0305"),
                remove_worktree(&path, false),
                Some((
                    crate::i18n::text(force).to_owned(),
                    remove_worktree(&path, true),
                )),
            )));
        }
    }
    if any_prunable {
        ui.separator();
        if crate::menu_item::MenuItem::new(crate::i18n::text("repo-core-3601"))
            .icon("minus")
            .enabled(idle)
            .show(ui)
            .clicked()
        {
            acts.push(Action::Ops {
                label: "Prune worktrees".into(),
                ops: prune_worktrees(),
                refresh: Refresh::All,
            });
        }
    }
}
