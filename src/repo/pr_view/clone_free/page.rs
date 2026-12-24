//! The pull request itself: its description, checks, what was said on it, and its commits.

use egui::{RichText, Ui};

use super::work::Ask;
use super::{CloneFreeReview, Intent, say};
use crate::i18n::text;
use crate::repo::pr_view::blocks;
use crate::repo::pr_view::page::sections::{checks, chips, commits, section, title};
use crate::repo::pr_view::timeline::timeline;
use crate::spinner::Spinner;
use crate::theme::Tokens;

const CONTENT_W: f32 = 900.0;
const MARGIN_X: f32 = 24.0;

impl CloneFreeReview {
    pub(super) fn page(&mut self, ui: &mut Ui, intent: &mut Option<Intent>) {
        if self.details.is_none() {
            self.nothing_yet(ui, intent);
            return;
        }
        let ctx = ui.ctx().clone();
        let mut acts = Vec::new();
        let mut remedy = None;
        let width = (ui.available_width() - 2.0 * MARGIN_X).min(CONTENT_W);
        egui::ScrollArea::both()
            .id_salt("clone-free-page")
            .auto_shrink(false)
            .show(ui, |ui| {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(MARGIN_X as i8, 18))
                    .show(ui, |ui| {
                        ui.set_max_width(width);
                        remedy = self.sections(ui, width, intent, &mut acts);
                    });
            });
        match remedy {
            Some(say::Remedy::Again) => {
                self.talk = None;
                self.ask(Ask::Conversation, &ctx);
            }
            Some(say::Remedy::Reload) => self.reload(&ctx),
            None => {}
        }
        self.act(&ctx, acts);
    }

    /// A spinner, or why the pull request couldn't be read.
    fn nothing_yet(&mut self, ui: &mut Ui, intent: &mut Option<Intent>) {
        ui.add_space(40.0);
        let Some(error) = &self.error else {
            ui.vertical_centered(|ui| ui.add(Spinner::new()));
            return;
        };
        let mut again = false;
        ui.horizontal(|ui| {
            ui.add_space(MARGIN_X);
            ui.vertical(|ui| again = say::show(ui, error, intent).is_some());
        });
        if again {
            self.reload(ui.ctx());
        }
    }

    fn sections(
        &mut self,
        ui: &mut Ui,
        width: f32,
        intent: &mut Option<Intent>,
        acts: &mut Vec<crate::repo::Action>,
    ) -> Option<say::Remedy> {
        let t = Tokens::get(ui.ctx());
        let details = self.details.as_ref()?;
        title(ui, details);
        ui.add_space(6.0);
        if self.talk == Some(Ok(())) {
            ui.horizontal_wrapped(|ui| chips(ui, details));
        }
        ui.add_space(6.0);
        ui.label(
            RichText::new(text("clone-free-read-only"))
                .color(t.text_faint)
                .small(),
        );
        section(ui, text("repo-workflows-pr_view-page-9cc35840"));
        if self.body.is_empty() {
            ui.label(
                RichText::new(text("repo-workflows-pr_view-page-06a69482"))
                    .color(t.text_faint)
                    .italics(),
            );
        }
        blocks(ui, &mut self.markdown, "body", &self.body, width);
        match &self.talk {
            None => {
                ui.add_space(22.0);
                ui.add(Spinner::new());
                return None;
            }
            Some(Err(error)) => {
                section(ui, text("clone-free-conversation"));
                return say::show(ui, error, intent);
            }
            Some(Ok(())) => {}
        }
        section(ui, text("repo-workflows-pr_view-page-7503c27e"));
        checks(ui, details, acts);
        section(
            ui,
            &crate::i18n::message(
                "repo-workflows-pr_view-page-607d89a5",
                &[("details-timeline-len-1", details.timeline.len().into())],
            ),
        );
        timeline(
            ui,
            details,
            Some(&self.files),
            &self.entries,
            &mut self.markdown,
            &mut self.draft,
            width,
            acts,
        );
        section(
            ui,
            &crate::i18n::message(
                "repo-workflows-pr_view-page-878ee775",
                &[("details-commits-len-1", details.commits.len().into())],
            ),
        );
        commits(ui, details, None);
        None
    }
}
