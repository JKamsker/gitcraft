//! Opening a manifest: its repositories found here, a detached worktree of each made in one
//! folder, and those put in a workspace.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};

use crate::across::manifest::{self, Found, Manifest};
use crate::across::workspaces::{MAX_NAME, Workspaces};

/// One repository of the manifest.
#[derive(Default)]
pub(super) struct Row {
    pub found: Option<Found>,
    /// Its worktree, or why it couldn't be made.
    pub made: Option<Result<PathBuf, String>>,
    /// What git complained of although it was made: a hook that failed.
    pub complaint: Option<String>,
}

enum News {
    Found(usize, Found),
    Made(usize, Result<(PathBuf, Option<String>), String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Looking,
    Creating,
}

pub(in crate::app) struct Opening {
    pub file: PathBuf,
    pub manifest: Result<Manifest, String>,
    known: Vec<PathBuf>,
    /// As many as the manifest's repositories.
    pub(super) rows: Vec<Row>,
    /// Where the worktrees go, each in a folder with its repository's name.
    pub folder: String,
    job: Option<(Kind, Receiver<News>)>,
    /// The workspace the worktrees went in.
    pub workspace: Option<String>,
    /// Closed while the worktrees are being made: they are seen to their end all the same.
    pub hidden: bool,
}

impl Opening {
    pub(super) fn new(file: &Path, known: Vec<PathBuf>) -> Self {
        let manifest = manifest::read(file);
        let count = manifest.as_ref().map_or(0, |m| m.repositories.len());
        Self {
            file: file.to_owned(),
            manifest,
            known,
            rows: (0..count).map(|_| Row::default()).collect(),
            folder: String::new(),
            job: None,
            workspace: None,
            hidden: false,
        }
    }

    pub(super) fn creating(&self) -> bool {
        matches!(self.job, Some((Kind::Creating, _)))
    }

    /// Whether a worktree couldn't be made.
    pub(super) fn failed(&self) -> bool {
        self.rows.iter().any(|row| matches!(row.made, Some(Err(_))))
    }

    pub(super) fn busy(&self) -> bool {
        self.job.is_some()
    }

    /// Runs `job` in the background, its news coming to [`Self::poll`].
    fn run(
        &mut self,
        kind: Kind,
        ctx: &egui::Context,
        job: impl FnOnce(&dyn Fn(News)) + Send + 'static,
    ) {
        let (tx, rx): (Sender<News>, _) = channel();
        let wake = ctx.clone();
        crate::connections::spawn(move || {
            job(&|news| {
                // The dialog may be closed: nobody listens any more.
                let _ = tx.send(news);
                wake.request_repaint();
            });
            drop(tx);
            wake.request_repaint();
        });
        self.job = Some((kind, rx));
    }

    /// Looks for every repository not opened yet.
    pub(super) fn resolve(&mut self, ctx: &egui::Context) {
        let Ok(manifest) = self.manifest.clone() else {
            return;
        };
        if self.busy() {
            return;
        }
        // One chosen by hand stays the one looked at.
        let mut chosen = Vec::new();
        for (row, wanted) in self.rows.iter_mut().zip(&manifest.repositories) {
            let repo = row.found.take().and_then(|found| match found {
                Found::NoRepository => None,
                Found::Ready { repo }
                | Found::NoCommit { repo }
                | Found::OtherSubmodule { repo, .. }
                | Found::Failed { repo, .. } => Some((repo, wanted.clone())),
            });
            chosen.push(repo);
        }
        let known = self.known.clone();
        self.run(Kind::Looking, ctx, move |tell| {
            let mut found = manifest::resolve(&manifest, known).into_iter();
            for (i, chosen) in chosen.into_iter().enumerate() {
                let found = found.next().unwrap_or(Found::NoRepository);
                let chosen = chosen.map(|(repo, wanted)| manifest::check(&repo, &wanted));
                tell(News::Found(i, prefer(chosen, found)));
            }
        });
    }

    /// Takes `repo` for the repository at `index`, whatever its remotes: it has the commit or
    /// it hasn't.
    pub(super) fn choose(&mut self, index: usize, repo: PathBuf, ctx: &egui::Context) {
        let wanted = (self.manifest.as_ref().ok())
            .and_then(|m| m.repositories.get(index))
            .cloned();
        if let (Some(wanted), Some(row), None) = (wanted, self.rows.get_mut(index), &self.job) {
            row.found = None;
            self.run(Kind::Looking, ctx, move |tell| {
                tell(News::Found(index, manifest::check(&repo, &wanted)));
            });
        }
    }

    /// The repositories whose worktree can be made now.
    pub(super) fn ready(&self) -> usize {
        self.rows.iter().filter(|row| row.ready().is_some()).count()
    }

    /// Makes the worktree of every repository that is ready, each on its own: one that fails
    /// is said, and leaves the others.
    pub(super) fn create(&mut self, ctx: &egui::Context) {
        let folder = PathBuf::from(self.folder.trim());
        let Ok(manifest) = &self.manifest else {
            return;
        };
        if self.busy() || !folder.is_absolute() || crate::remote::is_remote(&folder) {
            return;
        }
        let mut todo = Vec::new();
        for (i, (row, wanted)) in self.rows.iter_mut().zip(&manifest.repositories).enumerate() {
            if let Some(repo) = row.ready() {
                todo.push((i, repo.to_owned(), wanted.clone()));
                row.made = None;
            }
        }
        self.run(Kind::Creating, ctx, move |tell| {
            for (i, repo, wanted) in todo {
                let at = folder.join(&wanted.name);
                let made = manifest::create(&repo, &wanted, &at).map(|c| (at, c));
                tell(News::Made(i, made));
            }
        });
    }

    pub(super) fn poll(&mut self) {
        while let Some((_, news)) = &self.job {
            match news.try_recv() {
                Ok(News::Found(i, found)) => {
                    self.suggest_folder(&found);
                    if let Some(row) = self.rows.get_mut(i) {
                        row.found = Some(found);
                    }
                }
                Ok(News::Made(i, made)) => {
                    if let Some(row) = self.rows.get_mut(i) {
                        let (made, complaint) = match made {
                            Ok((folder, complaint)) => (Ok(folder), complaint),
                            Err(e) => (Err(e), None),
                        };
                        row.made = Some(made);
                        row.complaint = complaint;
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.job = None,
            }
        }
    }

    /// Beside the first repository found, in a new folder named after the workspace.
    fn suggest_folder(&mut self, found: &Found) {
        let (true, Found::Ready { repo }, Ok(manifest)) =
            (self.folder.is_empty(), found, &self.manifest)
        else {
            return;
        };
        let Some(parent) = repo.parent() else {
            return;
        };
        let name: String = (manifest.name.chars().take(40))
            .map(|c| if c.is_alphanumeric() { c } else { '-' })
            .collect();
        let name = name.trim_matches('-').to_lowercase();
        let name = if name.is_empty() { "workspace" } else { &name };
        let free = (1..100)
            .map(|n| match n {
                1 => parent.join(name),
                n => parent.join(format!("{name}-{n}")),
            })
            .find(|at| std::fs::symlink_metadata(at).is_err());
        if let Some(at) = free {
            self.folder = at.to_string_lossy().into_owned();
        }
    }

    /// Puts the worktrees made in a workspace of their own, once all of them ended.
    pub(super) fn keep(&mut self, workspaces: &mut Workspaces) {
        let Ok(manifest) = &self.manifest else {
            return;
        };
        let made: Vec<&PathBuf> = (self.rows.iter())
            .filter_map(|row| row.made.as_ref()?.as_ref().ok())
            .collect();
        if self.job.is_some() || made.is_empty() {
            return;
        }
        let name = match &self.workspace {
            Some(name) => name.clone(),
            None => {
                let first: String = manifest.name.chars().take(MAX_NAME - 4).collect();
                let numbered = (2..1000).map(|n| format!("{first} {n}"));
                let name = std::iter::once(first.clone())
                    .chain(numbered)
                    .find(|name| workspaces.create(name).is_ok());
                let Some(name) = name else {
                    return;
                };
                name.trim().to_owned()
            }
        };
        if let Some(i) = workspaces.list.iter().position(|w| w.name == name) {
            for folder in made {
                let listed = workspaces
                    .list
                    .get(i)
                    .is_some_and(|w| w.repos.contains(folder));
                if !listed {
                    workspaces.add_repo(i, folder);
                }
            }
        }
        self.workspace = Some(name);
    }
}

/// Of the repository looked at before and the one found now, which is taken: the one before
/// while it will do.
fn prefer(before: Option<Found>, now: Found) -> Found {
    match (before, now) {
        (Some(ready @ Found::Ready { .. }), _) | (_, ready @ Found::Ready { .. }) => ready,
        (Some(before), _) => before,
        (None, now) => now,
    }
}

impl Row {
    fn ready(&self) -> Option<&Path> {
        match (&self.found, &self.made) {
            (_, Some(Ok(_))) => None,
            (Some(Found::Ready { repo }), _) => Some(repo),
            _ => None,
        }
    }
}
