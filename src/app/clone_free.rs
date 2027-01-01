//! The tabs of pull requests reviewed without a clone (see [`crate::repo::pr_view::clone_free`]): how a
//! link gets one, and how a clone is made of one when it is asked for.

use super::panels::Toast;
use super::{App, Tab};
use crate::forge::Hosting;
use crate::forge::clone_free::Source;
use crate::launch::link::{ForgeLink, Target, parse_web_url};
use crate::launch::open_link;
use crate::repo::pr_view::clone_free::{CloneFreeReview, Intent};

/// Whether `link` looks like a pull request on GitHub, whose pages alone are laid out this way.
/// Which forge its host really is takes git's config, read once it is opened.
pub(super) fn reviewable(link: &ForgeLink) -> bool {
    matches!(link.target, Target::PullRequest(_)) && link.url.contains("/pull/")
}

impl App {
    /// Opens the pull request `link` names without a clone, also when there is one.
    pub(super) fn review_link(&mut self, link: ForgeLink, ctx: &egui::Context) {
        self.resolve_launch(ctx, move || open_link::review(&link));
    }

    /// Shows pull request `number` of `hosting` in a tab: the one it has, else a new one.
    pub(super) fn open_review(&mut self, hosting: Hosting, number: u64, ctx: &egui::Context) {
        let is_it = |tab: &Tab| matches!(tab, Tab::Review(r) if r.is_of(&hosting.host, &hosting.path, number));
        if let Some(i) = self.tabs.iter().position(is_it) {
            self.active = i;
            return;
        }
        if self.focus_tab_elsewhere(is_it, ctx) {
            return;
        }
        let host = hosting.host.clone();
        let Some(source) = Source::new(hosting, number) else {
            let host = &[("host", host.into())];
            self.report(crate::i18n::message("clone-free-github-only", host));
            return;
        };
        self.error = None;
        // One closed while something was on its way still has it.
        let hosting = &source.hosting;
        let closed = self
            .closed_reviews
            .iter()
            .position(|r| r.is_of(&hosting.host, &hosting.path, number));
        let tab = Tab::Review(Box::new(match closed {
            Some(i) => self.closed_reviews.remove(i),
            None => CloneFreeReview::open(source),
        }));
        if matches!(self.tabs.get(self.active), Some(Tab::Home)) {
            self.tabs[self.active] = tab;
        } else {
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
        }
    }

    /// Takes in what became of what was sent from the reviews: also from tabs that don't show,
    /// and from closed ones, whose text was kept for the case that it didn't arrive.
    pub(super) fn poll_reviews(&mut self, ctx: &egui::Context) {
        let mut said = Vec::new();
        for tab in self
            .tabs
            .iter_mut()
            .chain(self.windows.parked.values_mut().flat_map(|w| &mut w.tabs))
        {
            if let Tab::Review(review) = tab {
                said.extend(review.poll(ctx));
            }
        }
        self.closed_reviews.retain_mut(|review| {
            said.extend(review.poll(ctx));
            if !review.is_sending() {
                super::draft_saving::save_review(review);
            }
            review.is_sending()
        });
        let toasts = said
            .into_iter()
            .map(|(text, error)| Toast::new(text, error));
        self.toasts.extend(toasts);
    }

    pub(super) fn review_intent(&mut self, intent: Intent, ctx: &egui::Context) {
        match intent {
            // The accounts are part of the profile.
            Intent::Settings => {
                crate::settings::show_page(ctx, crate::settings::Page::Profile);
                self.open_settings();
            }
            Intent::CheckOut { urls, https, ssh } => {
                let links: Result<Vec<_>, _> = urls.iter().map(|url| parse_web_url(url)).collect();
                match links {
                    Ok(links) => {
                        let clones = self.known_clones();
                        self.resolve_launch(ctx, move || {
                            open_link::check_out(&links, &clones, https, ssh)
                        });
                    }
                    Err(error) => self.report(error),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
