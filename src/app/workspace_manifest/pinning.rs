//! Making a manifest of a workspace: its repositories read, what is left out said, the file
//! saved.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::across::manifest::{self, Manifest, Pinned};
use crate::across::workspaces::Workspace;
use crate::across::{self, runner};

pub(in crate::app) struct Pinning {
    pub name: String,
    pub repos: Vec<PathBuf>,
    /// Each repository's answer, once it came.
    pub seen: Vec<Option<Result<Pinned, String>>>,
    reading: Option<Receiver<runner::Done<Pinned>>>,
    /// One of [`manifest::LABELS`].
    pub label: Option<&'static str>,
    /// How saving went, and whether it failed.
    pub said: Option<(String, bool)>,
}

impl Pinning {
    pub(super) fn new(workspace: &Workspace) -> Self {
        Self {
            name: workspace.name.clone(),
            repos: workspace.repos.clone(),
            seen: vec![None; workspace.repos.len()],
            reading: None,
            label: None,
            said: None,
        }
    }

    /// Reads every repository (again).
    pub(super) fn read(&mut self, ctx: &egui::Context) {
        self.seen = vec![None; self.repos.len()];
        self.said = None;
        let wake = ctx.clone();
        self.reading = Some(runner::run_bounded(
            self.repos.clone(),
            across::LOOKS,
            across::LOOK_WAIT,
            |repo: &PathBuf| across::machine_key(repo),
            |repo: PathBuf| manifest::pin(&repo),
            move || wake.request_repaint(),
        ));
    }

    pub(super) fn poll(&mut self) {
        while let Some(reading) = &self.reading {
            match reading.try_recv() {
                Ok((i, answer)) => {
                    if let Some(seen) = self.seen.get_mut(i) {
                        *seen = Some(answer);
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => self.reading = None,
            }
        }
    }

    pub(super) fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    /// The manifest, once every repository was read: one left out would make it another
    /// combination.
    pub(super) fn manifest(&self) -> Option<Manifest> {
        let repositories: Option<Vec<_>> = (self.seen.iter())
            .map(|seen| Some(seen.as_ref()?.as_ref().ok()?.repository.clone()))
            .collect();
        let repositories = repositories.filter(|r| !r.is_empty())?;
        let label = self.label.map(str::to_owned);
        Some(manifest::assemble(&self.name, label, repositories))
    }

    pub(super) fn browse(&mut self) {
        let picked = rfd::FileDialog::new()
            .set_title(crate::i18n::text("workspace-manifest-save-title"))
            .set_file_name(manifest::FILE_NAME)
            .add_filter(crate::i18n::text("workspace-manifest-filter"), &["json"])
            .save_file();
        if let Some(file) = picked {
            self.save(&file);
        }
    }

    pub(super) fn save(&mut self, file: &Path) {
        let Some(manifest) = self.manifest() else {
            return;
        };
        self.said = Some(match manifest::write(file, &manifest) {
            Ok(()) => {
                let path = file.display().to_string();
                let said = [("path", path.into())];
                (
                    crate::i18n::message("workspace-manifest-saved", &said),
                    false,
                )
            }
            Err(e) => (e, true),
        });
    }
}
