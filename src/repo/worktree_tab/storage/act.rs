//! What the _Worktree storage_ window is asked. The root [`Action`](crate::repo::Action)
//! routes these here in one arm.

use std::path::PathBuf;

use super::Final;
use crate::repo::RepoTab;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum StorageAct {
    /// Open the window, the worktree at this folder looked at and shown first.
    Open(Option<PathBuf>),
    /// Look at the worktree at this folder.
    Look(PathBuf),
    /// Delete its build output, as it was looked at.
    DeleteBuild(PathBuf),
    Hibernate(PathBuf),
    /// Bring back the hibernated worktree of this id.
    Restore(String),
    /// Delete its retained folder: asked twice.
    Purge(String),
    /// Forget it was hibernated: asked twice.
    Forget(String),
    Close,
}

impl RepoTab {
    pub(in crate::repo) fn worktree_storage_act(&mut self, act: StorageAct, ctx: &egui::Context) {
        match act {
            StorageAct::Open(path) => self.open_storage(path, ctx),
            StorageAct::Look(path) => self.look_at_worktree(path, ctx),
            StorageAct::DeleteBuild(path) => self.delete_build_output(path, ctx),
            StorageAct::Hibernate(path) => self.hibernate_worktree(path, ctx),
            StorageAct::Restore(id) => self.restore_hibernated(id, ctx),
            StorageAct::Purge(id) => {
                if self.storage_confirmed(&id, Final::Purge) {
                    self.purge_hibernated(id, ctx);
                }
            }
            StorageAct::Forget(id) => {
                if self.storage_confirmed(&id, Final::Forget) {
                    self.forget_hibernated(id, ctx);
                }
            }
            StorageAct::Close => {
                // What runs goes on and says so when the window is still there.
                let running = |w: &super::Window| w.running;
                if !self.worktree_storage.window.as_ref().is_some_and(running) {
                    self.worktree_storage.window = None;
                }
            }
        }
    }

    /// Whether `step` was asked of `id` for the second time running; else notes the first.
    fn storage_confirmed(&mut self, id: &str, step: Final) -> bool {
        let Some(window) = &mut self.worktree_storage.window else {
            return false;
        };
        let asked = Some((id.to_owned(), step));
        if window.armed == asked {
            window.armed = None;
            return true;
        }
        window.armed = asked;
        false
    }
}
