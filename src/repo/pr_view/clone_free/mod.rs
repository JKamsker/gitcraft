//! A pull request reviewed without a clone of its repository: a tab of the window, beside those
//! of repositories. Everything in it is asked of the forge ([`crate::forge::clone_free`]), each
//! file only once it is looked at. What the user says on it goes there too ([`speak`]); nothing
//! is written here but what was typed and not sent, and a clone is made only when asked for.

mod arrive;
mod file;
mod files;
mod page;
mod recent;
mod say;
mod speak;
#[cfg(test)]
mod tests;
mod view;
mod work;

use std::collections::HashMap;

use egui_commonmark::CommonMarkCache;

use crate::forge::clone_free::{ReadError, Source};
use crate::git::ChangedFile;
use crate::keymap::Scope;
use crate::pull_request::{Block, DiffSide, PrDetails, PrFiles};
use crate::repo::diff::DiffData;
use crate::repo::find::Find;
use crate::repo::pr_review::{LineTarget, PrDraft};
use recent::Recent;
#[cfg(all(test, unix))]
use work::run_held;
use work::{Limits, Pending, Whole};

/// What the tab asks of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Intent {
    /// The connection settings.
    Settings,
    /// Work on the pull request on this machine: in a clone that is here already, else in a new
    /// one, made from one of the addresses. A renamed repository's clone may still have its old
    /// name, so there is one of `urls` for each.
    CheckOut {
        urls: Vec<String>,
        https: String,
        ssh: String,
    },
}

/// Which text of the file open is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pane {
    Changes,
    Whole(DiffSide),
}

/// The version of the pull request whose files are listed.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Version {
    base_branch: String,
    base: String,
    head: String,
}

pub(crate) struct CloneFreeReview {
    /// Tells the tabs of reviews apart: two links can turn out to be of the same one.
    id: u64,
    source: Source,
    /// The repository's path as it was opened, if it has been renamed since.
    renamed: Option<String>,
    pending: Vec<Pending>,
    limits: Limits,
    /// The pull request: first without what was said on it, then in full.
    details: Option<PrDetails>,
    error: Option<ReadError>,
    version: Option<Version>,
    /// What was said on it, its checks and its commits are in `details`.
    talk: bool,
    talk_error: Option<ReadError>,
    body: Vec<Block>,
    entries: Vec<Vec<Block>>,
    thread_bodies: HashMap<String, Vec<Block>>,
    /// The files listed so far. `from` stays empty until the merge base was needed.
    files: PrFiles,
    /// The patch of each file the forge sent one of.
    patches: HashMap<String, String>,
    /// The page of files to ask for next.
    next: Option<u32>,
    files_error: Option<ReadError>,
    /// The file open, by its path; it may be on a page still to come.
    open: Option<String>,
    pane: Pane,
    /// The line to scroll to once the file is there.
    goto: Option<LineTarget>,
    drawn: Recent<String, Result<DiffData, ReadError>>,
    contents: Recent<(String, DiffSide), Result<Whole, ReadError>>,
    /// The row of the list the keyboard goes to next, and how far it is scrolled.
    list_keys: Option<usize>,
    list_scroll: f32,
    /// The colours `drawn` and `contents` were made for.
    dark: bool,
    find: Find,
    markdown: CommonMarkCache,
    /// What is typed and not sent, and what it is kept under on disk.
    draft: PrDraft,
    kept_as: std::path::PathBuf,
    sending: Option<speak::Sending>,
    /// Something was sent, and what was said on the pull request wasn't read again since.
    stale: bool,
    /// To be said by the window, and whether it is an error.
    notice: Option<(String, bool)>,
}

impl CloneFreeReview {
    pub(crate) fn new(source: Source) -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        Self {
            id: NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            kept_as: speak::key(&source),
            source,
            renamed: None,
            pending: Vec::new(),
            limits: Limits::default(),
            details: None,
            error: None,
            version: None,
            talk: false,
            talk_error: None,
            body: Vec::new(),
            entries: Vec::new(),
            thread_bodies: HashMap::new(),
            files: no_files(String::new()),
            patches: HashMap::new(),
            next: Some(1),
            files_error: None,
            open: None,
            pane: Pane::Changes,
            goto: None,
            drawn: Recent::default(),
            contents: Recent::default(),
            list_keys: None,
            list_scroll: 0.0,
            dark: false,
            find: Find::default(),
            markdown: CommonMarkCache::default(),
            draft: PrDraft::default(),
            sending: None,
            stale: false,
            notice: None,
        }
    }

    /// Whether this is the review of pull request `number` of `path` at `host`.
    pub(crate) fn is_of(&self, host: &str, path: &str, number: u64) -> bool {
        let hosting = &self.source.hosting;
        self.source.number == number
            && hosting.host.eq_ignore_ascii_case(host)
            && self.paths().any(|known| known.eq_ignore_ascii_case(path))
    }

    /// The repository's path, and the one it was opened by.
    fn paths(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.source.hosting.path.as_str()).chain(self.renamed.as_deref())
    }

    /// What its tab and all in it are told apart from others' by.
    pub(crate) fn id(&self) -> egui::Id {
        egui::Id::new(("tab-review", self.id))
    }

    /// The keys that do something here: lines are picked and copied in a whole file.
    pub(crate) fn key_scopes(&self) -> Vec<Scope> {
        let mut scopes = vec![Scope::Window];
        if self.open.is_some() && matches!(self.pane, Pane::Whole(_)) {
            scopes.push(Scope::Selection);
        }
        scopes
    }

    /// What the tab is called: the repository's name and the number.
    pub(crate) fn name(&self) -> String {
        let path = &self.source.hosting.path;
        let name = path.rsplit('/').next().unwrap_or(path);
        format!("{name} #{}", self.source.number)
    }

    /// The whole of it, for the tab's tooltip: the title once it is known, and the address.
    pub(crate) fn about(&self) -> String {
        let url = self.source.web_url();
        match &self.details {
            Some(details) => format!("{}\n{url}", details.title),
            None => url,
        }
    }

    fn check_out(&self) -> Intent {
        let (https, ssh) = self.source.clone_urls();
        Intent::CheckOut {
            urls: self
                .paths()
                .map(|path| self.source.web_url_at(path))
                .collect(),
            https,
            ssh,
        }
    }

    /// Opens the file at `path`, at `line` if one is given.
    fn open_file(&mut self, path: &str, line: Option<LineTarget>) {
        if self.open.as_deref() != Some(path) || line.is_some() {
            self.pane = Pane::Changes;
        }
        self.open = Some(path.to_owned());
        self.goto = line;
    }

    /// The file open, if it is listed.
    fn opened(&self) -> Option<&ChangedFile> {
        let open = self.open.as_deref()?;
        self.files.files.iter().find(|file| file.path == open)
    }
}

fn no_files(head: String) -> PrFiles {
    PrFiles {
        from: String::new(),
        to: head,
        files: Vec::new(),
    }
}

/// The path `file` has on `side`, if it is there at all.
fn path_on(file: &ChangedFile, side: DiffSide) -> Option<&str> {
    match (side, file.status) {
        (DiffSide::Left, 'A') | (DiffSide::Right, 'D') => None,
        (DiffSide::Left, _) => Some(file.old_path.as_deref().unwrap_or(&file.path)),
        (DiffSide::Right, _) => Some(&file.path),
    }
}
