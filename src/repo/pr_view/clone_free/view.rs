//! The tab: its bar, the pull request or one of its files, and the files it changes.

use egui::Ui;

use super::{CloneFreeReview, Intent, say};
use crate::a11y::Named;
use crate::i18n::{message, text};
use crate::keymap::{self, Command};
use crate::pull_request as pr;
use crate::repo::pr_review::PrAct;
use crate::repo::pr_view::only_web_links;
use crate::repo::{Action, widgets};
use crate::theme::Tokens;
use crate::{icons, spinner};

impl CloneFreeReview {
    /// Draws the tab; what it returns is for the window to do.
    pub(crate) fn ui(&mut self, ui: &mut Ui) -> Option<Intent> {
        let ctx = ui.ctx().clone();
        self.update(&ctx);
        let t = Tokens::get(&ctx);
        let mut intent = None;
        self.bar(ui, &mut intent);
        if self.details.is_some() {
            egui::Panel::right("clone_free_files")
                .resizable(true)
                .default_size(320.0)
                .size_range(180.0..=640.0)
                .frame(egui::Frame::new().fill(t.card))
                .show(ui, |ui| self.file_list(ui, &mut intent));
        }
        if self.open.is_some() {
            self.file_pane(ui, &mut intent);
        } else {
            self.page(ui, &mut intent);
        }
        only_web_links(&ctx);
        // What was picked shows its spinner at once rather than on the next event.
        self.update(&ctx);
        intent.or_else(|| {
            self.notice
                .take()
                .map(|(text, error)| Intent::Say(text, error))
        })
    }

    fn bar(&mut self, ui: &mut Ui, intent: &mut Option<Intent>) {
        let title = message(
            "clone-free-title",
            &[
                ("repository", self.source.hosting.path.as_str().into()),
                ("number", self.source.number.to_string().into()),
            ],
        );
        widgets::panel_header(ui, &title, |ui| {
            if icons::small_button(ui, "external-link", text("clone-free-in-browser")).clicked() {
                open_url(ui.ctx(), &self.source.web_url());
            }
            if self.waits(|_| true) {
                ui.add(spinner::Spinner::new());
            } else {
                let tip = keymap::tip(ui.ctx(), text("clone-free-reload"), Command::Reload);
                if icons::small_button(ui, "refresh-cw", &tip)
                    .named(text("clone-free-reload"))
                    .clicked()
                {
                    self.reload(ui.ctx());
                }
            }
            if ui
                .small_button(text("clone-free-check-out"))
                .on_hover_text(text("clone-free-check-out-why"))
                .clicked()
            {
                *intent = Some(self.check_out());
            }
        });
        if self.details.is_some()
            && let Some(error) = &self.error
        {
            let again = egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(24, 8))
                .show(ui, |ui| say::show(ui, error, intent).is_some())
                .inner;
            if again {
                self.reload(ui.ctx());
            }
        }
    }

    /// Does what the page's sections, made for a repository's tab, ask for.
    pub(super) fn act(&mut self, ctx: &egui::Context, acts: Vec<Action>) {
        for act in acts {
            match act {
                Action::OpenUrl(url) => open_url(ctx, &url),
                Action::Pr(PrAct::OpenLine(line)) => {
                    let path = line.path.clone();
                    self.open_file(&path, Some(line.clone()));
                    self.speak(PrAct::OpenLine(line), ctx);
                }
                Action::Pr(act) => self.speak(act, ctx),
                // The diff that goes with the line above, and nothing else is offered here.
                _ => {}
            }
        }
    }
}

fn open_url(ctx: &egui::Context, url: &str) {
    if pr::is_web_url(url) {
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
}
