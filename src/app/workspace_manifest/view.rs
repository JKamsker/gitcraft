//! Drawing the two dialogs. Each returns whether it is to close.

use egui::{Label, RichText, ScrollArea, Ui};

use super::opening::{Opening, Row};
use super::pinning::Pinning;
use crate::across::manifest::{Found, LABELS, Pinned, Repository};
use crate::app::workspaces::repo_name;
use crate::i18n::{message, text};
use crate::repo::primary_button;
use crate::spinner::Spinner;
use crate::theme::{self, Tokens};

/// How many digits of a commit are shown.
const SHORT: usize = 10;

fn title(ui: &mut Ui, title: &str, intro: &str, t: &Tokens) {
    ui.label(RichText::new(title).font(theme::semibold(15.0)));
    ui.add_space(4.0);
    small(ui, intro, t.text_dim);
    ui.add_space(8.0);
}

fn small(ui: &mut Ui, line: &str, color: egui::Color32) {
    ui.add(Label::new(RichText::new(line).color(color).small()).wrap());
}

/// The rows, scrolled when there are many.
fn rows(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let max = (ui.ctx().content_rect().height() - 320.0).max(160.0);
    ScrollArea::vertical().max_height(max).show(ui, add);
}

/// A repository's name with its commit, and the branch that was on.
fn heading(ui: &mut Ui, name: &str, repository: Option<&Repository>, t: &Tokens) {
    ui.horizontal(|ui| {
        ui.add(Label::new(RichText::new(name).font(theme::semibold(12.5))).truncate());
        let Some(repository) = repository else {
            return;
        };
        let commit = repository.commit.get(..SHORT).unwrap_or_default();
        ui.label(RichText::new(commit).monospace().small())
            .on_hover_text(&repository.commit);
        if let Some(branch) = &repository.branch {
            ui.add(Label::new(RichText::new(branch).color(t.text_faint).small()).truncate())
                .on_hover_text(text("workspace-manifest-branch-tip"));
        }
    });
}

pub(super) fn label_text(label: &str) -> &str {
    match label {
        "known-working" => text("workspace-manifest-label-known-working"),
        "customer-reproduction" => text("workspace-manifest-label-customer-reproduction"),
        other => other,
    }
}

pub(super) fn pin(ui: &mut Ui, pinning: &mut Pinning, t: &Tokens) -> bool {
    let named = [("name", pinning.name.as_str().into())];
    let line = message("workspace-manifest-pin-title", &named);
    title(ui, &line, text("workspace-manifest-pin-intro"), t);
    rows(ui, |ui| {
        for (repo, seen) in pinning.repos.iter().zip(&pinning.seen) {
            let read = seen.as_ref().and_then(|seen| seen.as_ref().ok());
            heading(ui, &repo_name(repo), read.map(|p| &p.repository), t);
            match seen {
                None => {
                    ui.add(Spinner::new().size(12.0));
                }
                Some(Err(e)) => small(ui, &crate::across::display_error(e), t.danger),
                Some(Ok(pinned)) => left_out(ui, pinned, t),
            }
            ui.add_space(6.0);
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.label(text("workspace-manifest-label"));
        let before = pinning.label;
        ui.selectable_value(
            &mut pinning.label,
            None,
            text("workspace-manifest-label-none"),
        );
        for label in LABELS {
            ui.selectable_value(&mut pinning.label, Some(label), label_text(label));
        }
        if pinning.label != before {
            // What was saved has the other one.
            pinning.said = None;
        }
    });
    if !pinning.is_reading() && pinning.seen.iter().any(|s| matches!(s, Some(Err(_)))) {
        small(ui, text("workspace-manifest-unreadable"), t.danger);
    }
    if let Some((said, failed)) = &pinning.said {
        let color = if *failed { t.danger } else { t.text };
        ui.add(Label::new(RichText::new(said).color(color)).wrap());
    }
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let can = pinning.manifest().is_some();
        if primary_button(ui, text("workspace-manifest-save"), can, 100.0).clicked() {
            pinning.browse();
        }
        let again = ui.add_enabled(
            !pinning.is_reading(),
            egui::Button::new(text("workspace-manifest-again")),
        );
        if again.clicked() {
            pinning.read(ui.ctx());
        }
        ui.button(text("workspace-manifest-close")).clicked()
    })
    .inner
}

/// What someone opening the manifest wouldn't get of this repository.
fn left_out(ui: &mut Ui, pinned: &Pinned, t: &Tokens) {
    if pinned.uncommitted > 0 {
        let count = [("count", pinned.uncommitted.into())];
        small(
            ui,
            &message("workspace-manifest-uncommitted", &count),
            t.warning,
        );
    }
    if pinned.repository.remotes.is_empty() {
        small(ui, text("workspace-manifest-no-remote"), t.warning);
    } else if pinned.unpublished {
        small(ui, text("workspace-manifest-unpublished"), t.warning);
    }
    if !pinned.unpublished_submodules.is_empty() {
        let args = [
            ("count", pinned.unpublished_submodules.len().into()),
            ("paths", pinned.unpublished_submodules.join(", ").into()),
        ];
        let line = message("workspace-manifest-submodules-unpublished", &args);
        small(ui, &line, t.warning);
    }
    let submodules = pinned.repository.submodules.len();
    if submodules > 0 {
        let count = [("count", submodules.into())];
        small(
            ui,
            &message("workspace-manifest-submodules", &count),
            t.text_faint,
        );
    }
}

/// What was clicked beside a repository of the manifest.
enum Ask {
    Choose(usize),
    Browse,
    Again,
    Create,
}

pub(super) fn open(ui: &mut Ui, opening: &mut Opening, t: &Tokens) -> bool {
    let manifest = match &opening.manifest {
        Ok(manifest) => manifest,
        Err(e) => {
            let file = opening.file.display().to_string();
            title(ui, text("workspace-manifest-open-title"), &file, t);
            ui.add(Label::new(RichText::new(e).color(t.danger)).wrap());
            ui.add_space(10.0);
            return ui.button(text("workspace-manifest-close")).clicked();
        }
    };
    let named = [("name", manifest.name.as_str().into())];
    let line = message("workspace-manifest-open-named", &named);
    title(ui, &line, text("workspace-manifest-open-intro"), t);
    if let Some(label) = &manifest.label {
        ui.add(Label::new(RichText::new(label_text(label)).color(t.accent).small()).truncate());
        ui.add_space(4.0);
    }
    let busy = opening.busy();
    let mut ask = None;
    rows(ui, |ui| {
        for (i, (wanted, row)) in manifest.repositories.iter().zip(&opening.rows).enumerate() {
            ui.push_id(i, |ui| {
                heading(ui, &wanted.name, Some(wanted), t);
                if stands(ui, wanted, row, busy, t) {
                    ask = Some(Ask::Choose(i));
                }
            });
            ui.add_space(6.0);
        }
    });
    let ready = opening.ready();
    ui.horizontal(|ui| {
        let label = ui.label(text("workspace-manifest-folder"));
        let field = egui::TextEdit::singleline(&mut opening.folder).desired_width(360.0);
        ui.add_enabled(!busy, field).labelled_by(label.id);
        let browse = egui::Button::new(text("workspace-manifest-browse"));
        if ui.add_enabled(!busy, browse).clicked() {
            ask = Some(Ask::Browse);
        }
    });
    let folder = std::path::Path::new(opening.folder.trim());
    let absolute = folder.is_absolute() && !crate::remote::is_remote(folder);
    if !opening.folder.is_empty() && !absolute {
        small(ui, text("workspace-manifest-folder-whole"), t.danger);
    }
    if let Some(name) = &opening.workspace {
        let named = [("name", name.as_str().into())];
        ui.add(Label::new(message("workspace-manifest-kept", &named)).wrap());
    }
    ui.add_space(10.0);
    let close = ui
        .horizontal(|ui| {
            let count = [("count", ready.into())];
            let label = message("workspace-manifest-create", &count);
            let can = ready > 0 && absolute && !busy;
            if primary_button(ui, &label, can, 100.0).clicked() {
                ask = Some(Ask::Create);
            }
            let again = egui::Button::new(text("workspace-manifest-again"));
            if ui.add_enabled(!busy, again).clicked() {
                ask = Some(Ask::Again);
            }
            let close = egui::Button::new(text("workspace-manifest-close"));
            let close = ui.add(close).clicked();
            if busy {
                ui.add(Spinner::new().size(14.0));
            }
            close
        })
        .inner;
    match ask {
        Some(Ask::Choose(i)) => {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                opening.choose(i, folder, ui.ctx());
            }
        }
        Some(Ask::Browse) => {
            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                opening.folder = folder.to_string_lossy().into_owned();
            }
        }
        Some(Ask::Again) => opening.resolve(ui.ctx()),
        Some(Ask::Create) => opening.create(ui.ctx()),
        None => {}
    }
    close
}

/// How a repository of the manifest stands here; whether another folder is to be chosen for it.
fn stands(ui: &mut Ui, wanted: &Repository, row: &Row, busy: bool, t: &Tokens) -> bool {
    match &row.made {
        Some(Ok(folder)) => {
            let path = [("path", folder.display().to_string().into())];
            small(ui, &message("workspace-manifest-made", &path), t.success);
            if let Some(complaint) = &row.complaint {
                let detail = [("detail", complaint.as_str().into())];
                small(ui, &message("workspace-manifest-hook", &detail), t.warning);
            }
            if !wanted.submodules.is_empty() {
                let count = [("count", wanted.submodules.len().into())];
                let line = message("workspace-manifest-submodules-empty", &count);
                small(ui, &line, t.text_faint);
            }
            return false;
        }
        Some(Err(e)) => small(ui, e, t.danger),
        None => {}
    }
    let at = |repo: &std::path::Path| [("path", crate::remote::display(repo).into())];
    match &row.found {
        None => {
            ui.add(Spinner::new().size(12.0));
            return false;
        }
        Some(Found::Ready { repo }) => {
            small(
                ui,
                &message("workspace-manifest-ready", &at(repo)),
                t.text_dim,
            );
        }
        Some(Found::NoCommit { repo }) => {
            small(
                ui,
                &message("workspace-manifest-lacks", &at(repo)),
                t.warning,
            );
        }
        Some(Found::OtherSubmodule { repo, path }) => {
            let [at] = at(repo);
            let args = [at, ("submodule", path.as_str().into())];
            small(
                ui,
                &message("workspace-manifest-other-submodule", &args),
                t.danger,
            );
        }
        Some(Found::NoRepository) => {
            small(ui, text("workspace-manifest-no-repository"), t.warning);
        }
        Some(Found::Failed { repo, why }) => {
            let [at] = at(repo);
            let args = [at, ("detail", why.as_str().into())];
            small(ui, &message("workspace-manifest-failed", &args), t.danger);
        }
    }
    if !matches!(row.found, Some(Found::Ready { .. })) {
        for remote in &wanted.remotes {
            let line = format!("{}: {}", remote.name, remote.url);
            small(ui, &line, t.text_faint);
        }
    }
    let choose = egui::Button::new(text("workspace-manifest-choose")).small();
    ui.add_enabled(!busy, choose).clicked()
}
