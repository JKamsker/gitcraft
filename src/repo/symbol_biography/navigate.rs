//! Following a name from a diff, a file or a blame at the revision shown (#173 item 7): its
//! definitions and references in the files of that commit, each definition compared with the
//! other side of the diff. The page shares the big area with the symbol biography; what it
//! reads is `git::investigations::symbols::navigate`, never the working tree.
mod menu;
#[cfg(test)]
mod tests;
mod view;

pub(in crate::repo) use menu::{Place, items, name_at, note, noted, point, pointed};

use crate::git::investigations::oid;
use crate::git::investigations::symbols::navigate::{Answer, Ask, Pair, find};
use crate::repo::diff::line_diff::{Edit, diff_lines};
use crate::repo::saved_views::reader::Reader;
use crate::repo::{Action, RepoTab, actions::PaletteContribution};

/// What the page shows first.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Tab {
    #[default]
    Definitions,
    References,
}

#[derive(Clone, Debug)]
pub(crate) enum SymbolAct {
    Find(Ask, Tab),
    /// The page as it was left, or to type a name in.
    Open,
    Close,
}

/// Lines of a definition's change, from the diff's old side to its new one.
type Change = Vec<(Edit, String)>;

#[derive(Default)]
pub(in crate::repo) struct Navigation {
    open: bool,
    /// What is typed in the page.
    rev: String,
    name: String,
    ask: Option<Ask>,
    /// `ask` as it was made: its revisions are then replaced by their commits.
    asked: Option<Ask>,
    tab: Tab,
    reader: Reader<(Answer, Vec<Change>)>,
    result: Option<Result<Answer, String>>,
    /// For each definition of the answer: empty when it reads the same or has no counterpart.
    changes: Vec<Change>,
    /// Which of the definitions is read.
    chosen: usize,
    /// Its text rather than its changes.
    whole: bool,
}

impl Navigation {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// The answer stays: it is of a commit, so it can't become stale, and opening one of its
    /// references closes the page.
    pub fn close(&mut self) {
        self.open = false;
        self.reader.cancel();
    }

    fn find(&mut self, repo: &std::path::Path, ask: Ask, tab: Tab) {
        self.rev.clone_from(&ask.rev);
        self.name.clone_from(&ask.name);
        self.tab = tab;
        self.chosen = 0;
        self.whole = false;
        // Another tab of what was read already. `HEAD` may be another commit by now.
        let pinned = |rev: &str| oid(rev.trim_end_matches('^'));
        let fixed = pinned(&ask.rev) && ask.other.as_ref().is_none_or(|(rev, _)| pinned(rev));
        let same = self.ask.as_ref() == Some(&ask) || fixed && self.asked.as_ref() == Some(&ask);
        if same && matches!(self.result, Some(Ok(_))) {
            return;
        }
        self.result = None;
        self.ask = Some(ask.clone());
        self.asked = Some(ask.clone());
        let repo = repo.to_path_buf();
        self.reader.queue(move |active| {
            let answer = find(&repo, &ask, active)?;
            let changes = changes(&answer, ask.old);
            Ok((answer, changes))
        });
    }

    pub fn poll(&mut self, ctx: &egui::Context, jobs: crate::tasks::Cancellation, shown: bool) {
        self.reader.bind(jobs);
        if !shown {
            // A tab in the background keeps what was asked, not what was read.
            self.result = None;
            self.changes = Vec::new();
        }
        if let Some(result) = self.reader.poll(ctx) {
            // Which revision the names are of, whatever "HEAD" is by now.
            if let (Ok((answer, _)), Some(ask)) = (&result, &mut self.ask) {
                // Unless something else is typed already.
                if self.rev == ask.rev {
                    self.rev.clone_from(&answer.rev);
                }
                ask.rev.clone_from(&answer.rev);
                if let (Some((rev, _)), Some(other)) = (&mut ask.other, &answer.other) {
                    rev.clone_from(&other.rev);
                }
            }
            self.result = Some(result.map(|(answer, changes)| {
                self.changes = changes;
                answer
            }));
        }
    }
}

/// Compared with the search, not while the page is drawn: long definitions take a while.
fn changes(answer: &Answer, old: bool) -> Vec<Change> {
    let pairs = answer.other.iter().flat_map(|other| &other.pairs);
    answer
        .definitions
        .iter()
        .zip(pairs)
        .map(|(own, pair)| {
            let Pair::Changed(theirs) = pair else {
                return Change::new();
            };
            let own: Vec<&str> = own.body.lines().collect();
            let theirs: Vec<&str> = theirs.body.lines().collect();
            let (before, after) = if old { (own, theirs) } else { (theirs, own) };
            diff_lines(&before, &after)
                .into_iter()
                .map(|(edit, line)| (edit, line.to_owned()))
                .collect()
        })
        .collect()
}

impl RepoTab {
    pub(in crate::repo) fn symbol_act(&mut self, act: SymbolAct, ctx: &egui::Context) {
        let (ask, tab) = match act {
            SymbolAct::Close => return self.symbols.close(),
            SymbolAct::Find(ask, tab) => (Some(ask), tab),
            SymbolAct::Open => {
                let page = &self.symbols.navigation;
                let again = page.ask.clone().filter(|_| page.result.is_none());
                (again, page.tab)
            }
        };
        self.dossier.close();
        self.symbols.close();
        self.symbols.open = true;
        let page = &mut self.symbols.navigation;
        page.open = true;
        if let Some(ask) = ask {
            page.find(&self.path, ask, tab);
        } else if page.rev.is_empty() {
            page.rev.clone_from(&self.refs.head);
        }
        ctx.request_repaint();
    }
}

/// Finding a name at a revision, by typing them.
pub(in crate::repo) fn palette() -> PaletteContribution {
    (
        crate::i18n::text("symbol-nav-palette").to_owned(),
        "go to definition find references callers function code".to_owned(),
        Action::Symbols(SymbolAct::Open),
    )
}
