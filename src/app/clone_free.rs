//! The tabs of pull requests reviewed without a clone (see [`crate::repo::pr_view::clone_free`]): how a
//! link gets one, and how a clone is made of one when it is asked for.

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
    pub(super) fn open_review(&mut self, hosting: Hosting, number: u64) {
        let there = self.tabs.iter().position(
            |tab| matches!(tab, Tab::Review(r) if r.is_of(&hosting.host, &hosting.path, number)),
        );
        if let Some(i) = there {
            self.active = i;
            return;
        }
        let Some(source) = Source::new(hosting, number) else {
            self.report(crate::i18n::text("clone-free-github-only").to_owned());
            return;
        };
        self.error = None;
        let tab = Tab::Review(Box::new(CloneFreeReview::new(source)));
        if matches!(self.tabs.get(self.active), Some(Tab::Home)) {
            self.tabs[self.active] = tab;
        } else {
            self.tabs.push(tab);
            self.active = self.tabs.len() - 1;
        }
    }

    pub(super) fn review_intent(&mut self, intent: Intent, ctx: &egui::Context) {
        match intent {
            Intent::Settings => self.open_settings(),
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
