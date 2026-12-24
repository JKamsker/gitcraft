//! Review packets (#173 item 15): the pull request shown, saved as one HTML file for someone
//! without gitcraft, a clone or a connection. It is a snapshot and says when of. Before it is
//! saved, its window says what goes into it and where that may hold secrets (`scan`).

mod changes;
mod dialog;
mod discussion;
mod document;
mod read;
mod scan;
mod text;

use std::collections::HashSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicUsize;

use super::PrView;
use crate::pull_request::{PrDetails, PrFiles};
use crate::repo::{Action, Notice, RepoTab};
use crate::tasks::Cancellation;

use document::Packet;
use read::Prepared;

/// The lines around each change offered, and those shown first: more than a diff's usual three,
/// as whoever reads it may have no clone to see the rest in.
const CONTEXTS: [u32; 4] = [3, 10, 25, 100];
const CONTEXT: u32 = 10;

/// What a reading of the changes is of: the reading of the pull request, and the lines around
/// each change.
type Key = (u64, u32);

/// The window that saves the pull request shown as a packet.
pub(super) struct State {
    open: bool,
    /// When the forge was asked for the pull request last, and for what the page shows.
    asked_at: i64,
    read_at: i64,
    context: u32,
    /// The discussions not to put in, by key.
    left_out: HashSet<String>,
    /// The discussions there were to pick from, by key.
    offered: HashSet<String>,
    reading: Option<Reading>,
    /// The places that may hold secrets have been looked at.
    accepted: bool,
    /// The save going on for this window.
    saving: Option<Arc<()>>,
    error: Option<String>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            open: false,
            asked_at: 0,
            read_at: 0,
            context: CONTEXT,
            left_out: HashSet::new(),
            offered: HashSet::new(),
            reading: None,
            accepted: false,
            saving: None,
            error: None,
        }
    }
}

/// The changes being read for a packet, or read.
struct Reading {
    key: Key,
    done: Arc<AtomicUsize>,
    stop: Cancellation,
    result: Option<Result<Arc<Prepared>, String>>,
}

impl Drop for Reading {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

impl State {
    /// The forge is being asked for the pull request, at `now`.
    pub(super) fn asked(&mut self, now: i64) {
        self.asked_at = now;
    }

    /// The page shows what was asked for last.
    pub(super) fn answered(&mut self) {
        self.read_at = self.asked_at;
    }

    fn close(&mut self) {
        self.open = false;
        self.reading = None;
        self.accepted = false;
        self.saving = None;
        self.error = None;
    }

    /// `keys` are the discussions to pick from now. Once some are left out, what was said since
    /// is too: it wasn't there to be decided on.
    fn offer(&mut self, keys: HashSet<String>) {
        if !self.left_out.is_empty() {
            self.left_out
                .extend(keys.difference(&self.offered).cloned());
        }
        self.offered = keys;
    }

    /// The changes, once read as they'd be saved now.
    fn prepared(&self, key: Key) -> Option<&Arc<Prepared>> {
        let reading = self.reading.as_ref().filter(|r| r.key == key)?;
        reading.result.as_ref()?.as_ref().ok()
    }
}

impl PrView {
    /// What the page shows, when all of it is of one reading: the changes may still be coming,
    /// or be those of an earlier one.
    fn settled(&self) -> Option<(&PrDetails, &PrFiles)> {
        let details = self.details.as_ref()?.as_ref().ok()?;
        let files = self.files.as_ref()?.as_ref().ok()?;
        let settled =
            !self.loading && self.files_request == self.request && files.to == details.head_oid;
        settled.then_some((details, files))
    }

    fn packet_key(&self) -> Key {
        (self.files_request, self.packet.context)
    }
}

impl RepoTab {
    /// What Esc closes: the packet's window first, then the page (the returned action).
    pub(in crate::repo) fn close_pr_layer(&mut self) -> Option<Action> {
        let Some(view) = self.pr_view.as_mut().filter(|view| view.packet.open) else {
            return Some(Action::ClosePr);
        };
        view.packet.close();
        None
    }

    /// Reads the changes for the packet's window, unless they are read or being read.
    fn read_packet(&mut self, ctx: &egui::Context) {
        let path = self.path.clone();
        let Some(view) = &mut self.pr_view else {
            return;
        };
        let key = view.packet_key();
        if view.packet.reading.as_ref().is_some_and(|r| r.key == key) {
            return;
        }
        let Some((details, files)) = view.settled() else {
            return;
        };
        let keys = discussion::items(details).map(|item| item.key()).collect();
        let (details, files, context) = (details.clone(), files.clone(), key.1);
        let (done, stop) = (Arc::new(AtomicUsize::new(0)), Cancellation::default());
        let this = done.clone();
        view.packet.reading = Some(Reading {
            key,
            done: done.clone(),
            stop: stop.clone(),
            result: None,
        });
        view.packet.offer(keys);
        // What was looked at was another packet.
        view.packet.accepted = false;
        view.packet.error = None;
        self.then_or(
            ctx,
            false,
            Err,
            move || read::prepare(&path, &details, &files, context, &done, &stop).map(Arc::new),
            move |tab, result, _| {
                let reading = tab.pr_view.as_mut().and_then(|v| v.packet.reading.as_mut());
                if let Some(reading) = reading.filter(|r| Arc::ptr_eq(&r.done, &this)) {
                    reading.result = Some(result);
                }
            },
        );
    }

    /// Asks where to save the packet, then does.
    fn save_packet(&mut self, ctx: &egui::Context) {
        let Some((details, _)) = self.pr_view.as_ref().and_then(PrView::settled) else {
            return;
        };
        let mut dialog = rfd::FileDialog::new()
            .set_title(crate::i18n::text("review-packet-title"))
            .set_file_name(file_name(details))
            .add_filter("HTML", &["html"]);
        if !crate::remote::is_remote(&self.path)
            && let Some(folder) = self.path.parent()
        {
            // Beside the repository, not in it: there it could be committed.
            dialog = dialog.set_directory(folder);
        }
        if let Some(file) = dialog.save_file() {
            self.write_packet(file, ctx);
        }
    }

    /// Writes the packet to `file`, which the dialog has asked about if it exists.
    fn write_packet(&mut self, file: PathBuf, ctx: &egui::Context) {
        let Some(view) = &mut self.pr_view else {
            return;
        };
        let key = view.packet_key();
        let (Some((details, files)), Some(prepared)) = (view.settled(), view.packet.prepared(key))
        else {
            return;
        };
        let (details, files, prepared) = (details.clone(), files.clone(), prepared.clone());
        let (left_out, read_at) = (view.packet.left_out.clone(), view.packet.read_at);
        let this = Arc::new(());
        view.packet.saving = Some(this.clone());
        view.packet.error = None;
        let work = move || {
            let page = document::html(&Packet {
                details: &details,
                files: &files,
                prepared: &prepared,
                left_out: &left_out,
                read_at,
                saved_at: crate::git::now(),
            });
            write(&file, page.as_bytes()).map(|()| file)
        };
        // Not kept waiting by a fetch or push: it doesn't touch the repository.
        self.then_or(ctx, false, Err, work, move |tab, result, _| {
            tab.packet_saved(&this, result);
        });
    }

    /// `save` is done. Its window may have been closed since, and another opened.
    fn packet_saved(&mut self, save: &Arc<()>, result: Result<PathBuf, String>) {
        let packet = self.pr_view.as_mut().map(|view| &mut view.packet);
        let is_its = |p: &&mut State| p.saving.as_ref().is_some_and(|s| Arc::ptr_eq(s, save));
        let packet = packet.filter(is_its);
        let notice = match result {
            Ok(file) => {
                if let Some(packet) = packet {
                    packet.close();
                }
                let file = file.display().to_string();
                let said = crate::i18n::message("review-packet-saved", &[("file", file.into())]);
                (said, false)
            }
            Err(e) => {
                let said = crate::i18n::message("review-packet-failed", &[("error", e.into())]);
                if let Some(packet) = packet {
                    packet.saving = None;
                    packet.error = Some(said.clone());
                }
                (said, true)
            }
        };
        self.status = Some(Notice::plain(notice));
    }
}

/// The name proposed for the packet: the repository, the pull request and its commit.
fn file_name(details: &PrDetails) -> String {
    let repository = crate::pull_request::repo_of_url(&details.url)
        .and_then(|(_, path)| path.rsplit('/').next().map(str::to_owned))
        .unwrap_or_default();
    let mut name: String = repository
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        .collect();
    if !name.is_empty() {
        name.push('-');
    }
    let head = details.head_oid.get(..8).unwrap_or(&details.head_oid);
    format!("{name}pr-{}-{head}.html", details.number)
}

/// Writes `bytes` to `file` whole or not at all, readable by this user alone where the system
/// has that: sharing it is theirs to do.
fn write(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let folder = file
        .parent()
        .ok_or_else(|| format!("{} is no file", file.display()))?;
    let mut new = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
    new.write_all(bytes)
        .and_then(|()| new.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    new.persist(file).map(drop).map_err(|e| e.error.to_string())
}

#[cfg(test)]
mod read_tests;
#[cfg(test)]
mod tab_tests;
#[cfg(test)]
mod tests;
