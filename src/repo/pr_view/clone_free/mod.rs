//! A pull request reviewed without a clone of its repository: a tab of the window, beside those
//! of repositories. Everything in it is asked of the forge ([`crate::forge::clone_free`]), each
//! file only once it is looked at. It reads and never writes; a clone is made only when asked for.

mod file;
mod files;
mod page;
mod recent;
mod say;
#[cfg(test)]
mod tests;
mod view;
mod work;

use std::collections::HashMap;

use egui_commonmark::CommonMarkCache;

use crate::forge::clone_free::{ReadError, Source};
use crate::git::ChangedFile;
use crate::pull_request::{Block, DiffSide, PrDetails, PrFiles};
use crate::repo::diff::DiffData;
use crate::repo::file_text::FileText;
use crate::repo::find::Find;
use crate::repo::pr_review::{LineTarget, PrDraft};
use recent::Recent;
#[cfg(test)]
pub(crate) use work::run_held;
use work::{Limits, Pending};

/// What the tab asks of the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Intent {
    /// The connection settings.
    Settings,
    /// Work on the pull request at `url` on this machine: in a clone that is here already, else
    /// in a new one, made from one of the addresses.
    CheckOut {
        url: String,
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

pub(crate) struct CloneFreeReview {
    source: Source,
    pending: Vec<Pending>,
    limits: Limits,
    /// The pull request: first without what was said on it, then in full.
    details: Option<PrDetails>,
    error: Option<ReadError>,
    /// Whether what was said on it, its checks and its commits are there; `None`: not yet.
    talk: Option<Result<(), ReadError>>,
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
    contents: Recent<(String, DiffSide), Result<FileText, ReadError>>,
    /// The colours `drawn` and `contents` were made for.
    dark: bool,
    find: Find,
    markdown: CommonMarkCache,
    /// The page's cards take one; nothing is ever typed into it.
    draft: PrDraft,
}

impl CloneFreeReview {
    pub(crate) fn new(source: Source) -> Self {
        Self {
            source,
            pending: Vec::new(),
            limits: Limits::default(),
            details: None,
            error: None,
            talk: None,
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
            dark: false,
            find: Find::default(),
            markdown: CommonMarkCache::default(),
            draft: PrDraft::default(),
        }
    }

    /// Whether this is the review of pull request `number` of `path` at `host`.
    pub(crate) fn is_of(&self, host: &str, path: &str, number: u64) -> bool {
        let hosting = &self.source.hosting;
        self.source.number == number
            && hosting.host.eq_ignore_ascii_case(host)
            && hosting.path.eq_ignore_ascii_case(path)
    }

    /// What the tab is called: the repository's name and the number.
    pub(crate) fn name(&self) -> String {
        let path = &self.source.hosting.path;
        let name = path.rsplit('/').next().unwrap_or(path);
        format!("{name} #{}", self.source.number)
    }

    /// The page of it on the web, which tells the tabs of reviews apart.
    pub(crate) fn web_url(&self) -> String {
        self.source.web_url()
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
            url: self.source.web_url(),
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
