//! Watching the repository's folder (and a linked worktree's git folders) for changes made
//! elsewhere.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

mod config;
use super::RepoTab;
use super::messages::{Msg, spawn_or};
use crate::tasks::Cancellation;

impl RepoTab {
    /// A new setup of the watching, in `lifetime`: its number, and what cancels it. Only the
    /// latest counts, and it cancels the one before: still queued, that one never walks the
    /// tree; walking it, it ends once that is done. Suspending the tab cancels it with the
    /// tab's other jobs.
    pub(super) fn next_watch(&mut self, lifetime: &Cancellation) -> (u64, Cancellation) {
        self.watch_cancel.cancel();
        self.watch_cancel = lifetime.child();
        self.watches += 1;
        (self.watches, self.watch_cancel.clone())
    }

    /// Watches the folder so changes made elsewhere (editor, terminal) show up by themselves.
    /// Setting that up walks every folder of the worktree (a big `node_modules` is tens of
    /// thousands), so it is done in the background; the watcher comes back as a message.
    pub(super) fn watch(&mut self, ctx: &egui::Context) {
        self.staged_watching(true, ctx);
        let (watch, cancel) = self.next_watch(&self.tx.cancel.clone());
        let (tx, rx) = channel();
        self.fs_rx = Some(rx);
        let path = self.path.clone();
        let events_ctx = ctx.clone();
        // Elsewhere, there is nothing to watch from here: asked over and over instead. The
        // poller says it has arrived (`Msg::Watcher`) once it has a first look to compare with.
        if let Some(target) = crate::remote::parse(&path) {
            let mut poller = super::watch_remote::Poller::new(target, tx, self.tx.clone(), watch);
            poller.tick(ctx);
            self.poller = Some(poller);
            return;
        }
        let failed = move |_| Msg::Watcher(watch, None);
        spawn_or(&self.tx.ending_with(cancel), ctx, failed, move || {
            Msg::Watcher(watch, start_watcher(&path, tx, events_ctx).map(Box::new))
        });
    }
}

/// Per watched worktree, the changes on disk seen since the last read they caused: how many,
/// and where (see [`crate::timing::place_of`]), the most frequent first. For the timing log.
static SEEN: std::sync::Mutex<BTreeMap<PathBuf, BTreeMap<String, u64>>> =
    std::sync::Mutex::new(BTreeMap::new());

/// Count a recognized filesystem event only when the timing diagnostics are enabled.
fn saw(root: &Path, path: &Path) {
    // The filesystem callback should not allocate or contend on this mutex just to record
    // diagnostics that will never be written.
    if !crate::timing::enabled() {
        return;
    }
    let place = crate::timing::place_of(path, root);
    if let Ok(mut seen) = SEEN.lock() {
        *seen
            .entry(root.to_owned())
            .or_default()
            .entry(place)
            .or_default() += 1;
    }
}

/// What [`saw`] counted under `root` since it was last asked, as `target/ ×120, .rs ×1`.
pub(super) fn take_seen(root: &Path) -> Option<String> {
    let places = SEEN.lock().ok()?.remove(root)?;
    let mut places: Vec<_> = places.into_iter().collect();
    places.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    let shown: Vec<String> = places
        .iter()
        .take(5)
        .map(|(place, n)| format!("{place} ×{n}"))
        .collect();
    let more = places.len().saturating_sub(5);
    Some(if more > 0 {
        format!("{} and {more} more", shown.join(", "))
    } else {
        shown.join(", ")
    })
}

/// A watcher of the worktree `path` (and of a linked worktree's git folders) that sends what
/// each change calls for (see [`fs_change`]) to `tx`.
fn start_watcher(
    path: &Path,
    tx: Sender<FsChange>,
    ctx: egui::Context,
) -> Option<notify::RecommendedWatcher> {
    use notify::Watcher;
    // A linked worktree keeps its HEAD and index, and the repository its refs, outside its
    // folder: watched too, or commits and checkouts made elsewhere would never show.
    let linked = linked_git_dirs(path);
    let git_dirs: Vec<PathBuf> = linked
        .iter()
        .flat_map(|(own, common)| [own.clone(), common.clone()])
        .collect();
    let origins = config::origins(path);
    let configurations = config::with_includes(path, origins.clone());
    let watched_parents = config::parents(&configurations);
    let retry = tx.clone();
    let retry_ctx = ctx.clone();
    let root = path.to_owned();
    let roots = std::iter::once(&root).chain(&git_dirs).cloned().collect();
    let watched = config::Watched::new(configurations.clone(), roots);
    let handler = move |res: notify::Result<notify::Event>| {
        let Ok(event) = res else { return };
        if matches!(event.kind, notify::EventKind::Access(_)) {
            return;
        }
        let structural = matches!(
            event.kind,
            notify::EventKind::Any
                | notify::EventKind::Create(_)
                | notify::EventKind::Remove(_)
                | notify::EventKind::Modify(notify::event::ModifyKind::Name(_))
        );
        for path in &event.paths {
            let change = match watched.place(path, structural) {
                config::Place::Configuration => Some(FsChange::Git),
                config::Place::Root => fs_change(path, &git_dirs),
                config::Place::Elsewhere => None,
            };
            if let Some(change) = change {
                saw(&root, path);
                let _ = tx.send(change);
                if matches!(change, FsChange::Index | FsChange::Git) {
                    ctx.request_repaint();
                } else {
                    ctx.request_repaint_after(Duration::from_millis(500));
                }
            }
        }
    };
    let config = watch_config();
    let cancel = crate::tasks::cancellation();
    if cancel.is_cancelled() {
        return None;
    }
    let mut watcher = notify::RecommendedWatcher::new(handler, config).ok()?;
    // The walk of the whole tree is notify's own, and can't be stopped: one no longer wanted
    // ends here instead, and the watcher goes.
    watcher.watch(path, notify::RecursiveMode::Recursive).ok()?;
    if cancel.is_cancelled() {
        return None;
    }
    let mut recursive = vec![path.to_owned()];
    if let Some((own, common)) = &linked {
        recursive.push(own.clone());
        use notify::RecursiveMode::{NonRecursive, Recursive};
        let _ = watcher.watch(own, Recursive);
        if common != own {
            recursive.extend([common.join("refs"), common.join("reftable")]);
            // Not all of it: objects are written all the time.
            let _ = watcher.watch(common, NonRecursive);
            let _ = watcher.watch(&common.join("refs"), Recursive);
            let _ = watcher.watch(&common.join("info"), NonRecursive);
            // Where a repository made with `--ref-format=reftable` keeps them.
            let _ = watcher.watch(&common.join("reftable"), Recursive);
        }
    }
    for parent in &watched_parents {
        if !recursive.iter().any(|root| config::covers(parent, root)) {
            // Re-registering an existing recursive root as nonrecursive can downgrade
            // its coverage. Only add config parents outside those roots.
            let _ = watcher.watch(parent, notify::RecursiveMode::NonRecursive);
        }
    }
    // Cover dependencies changed during registration, before their parent watch
    // existed. The receiver rebuilds again while keeping the verdict unverified.
    if config::grew(path, origins, &configurations, &watched_parents) {
        let _ = retry.send(FsChange::Git);
        retry_ctx.request_repaint();
    }
    Some(watcher)
}

fn watch_config() -> notify::Config {
    // Git keeps a symbolic link as a link: nothing behind one changes what it reports, and
    // following them (pnpm's `node_modules` is full of them) walks the same folders over.
    //
    // Only changes: files opened or read call for nothing, and every Git command of every tab
    // opens the config files that all of the tabs watch.
    notify::Config::default()
        .with_follow_symlinks(false)
        .with_event_kinds(notify::EventKindMask::CORE)
}

/// A linked worktree's (or submodule's) own git folder and the repository's common one, both
/// outside `worktree`, which has a `.git` file pointing there. `None` for a `.git` folder.
pub(super) fn linked_git_dirs(worktree: &Path) -> Option<(PathBuf, PathBuf)> {
    let dot_git = std::fs::read_to_string(worktree.join(".git")).ok()?;
    let own = dot_git
        .lines()
        .find_map(|l| l.strip_prefix("gitdir:"))?
        .trim();
    let own = std::fs::canonicalize(worktree.join(own)).ok()?;
    let common = std::fs::read_to_string(own.join("commondir"))
        .ok()
        .and_then(|c| std::fs::canonicalize(own.join(c.trim())).ok())
        .unwrap_or_else(|| own.clone());
    Some((own, common))
}

/// What a change on disk calls for, from the least to the most.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum FsChange {
    /// A file of the worktree: re-reading its status.
    Files,
    /// The index (staging writes it, and so does any other tool's `git status`) or
    /// `.gitmodules`: re-reading the status and the submodules, whose commits the index holds.
    Index,
    /// Refs, HEAD, merge or bisect state: a full reload.
    Git,
}

/// What a tab reads again for a change on disk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reread {
    /// Everything (a full reload).
    All,
    Status,
    Submodules,
}

impl FsChange {
    /// What to read again for this change.
    pub(super) fn rereads(self) -> &'static [Reread] {
        match self {
            FsChange::Git => &[Reread::All],
            FsChange::Index => &[Reread::Status, Reread::Submodules],
            FsChange::Files => &[Reread::Status],
        }
    }
}

/// What a change on disk at `path` calls for (`None`: nothing). `git_dirs`: git folders
/// outside the worktree that are watched too.
pub(super) fn fs_change(path: &Path, git_dirs: &[PathBuf]) -> Option<FsChange> {
    // Objects and logs call for nothing. FETCH_HEAD (every fetch, even one that brings
    // nothing) and ORIG_HEAD (written along with HEAD) say nothing the refs don't, nor what
    // gitcraft keeps from gc under `refs/gitcraft/` (see `timeline::snapshot`).
    let relevant = |inside: &str| {
        if inside == "index" {
            Some(FsChange::Index)
        } else {
            ((inside.starts_with("refs")
                && !inside.starts_with("refs/notes/")
                && !inside.starts_with(super::timeline::snapshot::ROOT)
                && inside != "refs/gitcraft")
                || inside.starts_with("reftable")
                || inside == "config"
                || inside == "config.worktree"
                || inside == "info/attributes"
                || inside == "HEAD"
                || inside == "packed-refs"
                || (inside.ends_with("_HEAD") && inside != "FETCH_HEAD" && inside != "ORIG_HEAD")
                || inside.starts_with("rebase-")
                || inside.starts_with("BISECT_"))
            .then_some(FsChange::Git)
        }
    };
    if let Some(inside) = git_dirs.iter().find_map(|d| path.strip_prefix(d).ok()) {
        let inside = inside.to_string_lossy().replace('\\', "/");
        return relevant(&inside);
    }
    let s = path.to_string_lossy().replace('\\', "/");
    match s.split_once("/.git/") {
        Some((_, inside)) => relevant(inside),
        // The git folder itself, which Windows says changed whenever anything in it did (git
        // reading objects, gitcraft's own files…): each change in it comes on its own. Taken
        // for one of the worktree's files, every read made another one, a status and a diff
        // read again each second.
        None if path.file_name().is_some_and(|n| n == ".git") => None,
        None if path.file_name().is_some_and(|n| n == ".gitmodules") => Some(FsChange::Index),
        None => Some(FsChange::Files),
    }
}

#[cfg(test)]
#[path = "direct_tests/watcher_setup_tests.rs"]
mod setup_tests;
