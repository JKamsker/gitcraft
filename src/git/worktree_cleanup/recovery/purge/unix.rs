//! Descriptor-relative traversal. Linux NO_XDEV also rejects same-device bind mounts.
use rustix::fd::OwnedFd;
use rustix::fs::{self, AtFlags, Dir, FileType};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub(in super::super) struct Purge {
    root: PathBuf,
    name: OsString,
    parent: OwnedFd,
    entry: OwnedFd,
}

use crate::git::worktree_inspection::unix::{child, open_root};

impl Purge {
    pub fn open(root: &Path, directory: &Path) -> Result<Self, String> {
        if directory.parent() != Some(root) {
            return Err("Invalid recovery item".into());
        }
        let name = directory
            .file_name()
            .ok_or("Missing recovery name")?
            .to_owned();
        let parent = open_root(root)?;
        let entry = child(&parent, name.as_os_str())?;
        Ok(Self {
            root: root.to_owned(),
            name,
            parent,
            entry,
        })
    }

    fn verify(&self) -> Result<(), String> {
        let current = open_root(&self.root)?;
        let held = fs::fstat(&self.parent).map_err(|e| e.to_string())?;
        let root = fs::fstat(&current).map_err(|e| e.to_string())?;
        let entry = fs::statat(&self.parent, &self.name, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(|e| e.to_string())?;
        let opened = fs::fstat(&self.entry).map_err(|e| e.to_string())?;
        if (root.st_dev, root.st_ino) != (held.st_dev, held.st_ino)
            || (entry.st_dev, entry.st_ino) != (opened.st_dev, opened.st_ino)
        {
            return Err("Recovery identity or ancestry changed; purge refused".into());
        }
        Ok(())
    }

    pub fn remove(self, before: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        self.remove_after_check(before)
    }

    fn remove_after_check(self, after: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        self.verify()?;
        #[cfg(target_os = "linux")]
        super::mounts::check(&self.root.join(&self.name))?;
        walk(&self.entry, false, true, 0)?;
        self.verify()?;
        after()?;
        // Every recursive open repeats NO_XDEV/NOFOLLOW on the held parent, even
        // after preflight. Renames cannot redirect traversal to another ancestor.
        walk(&self.entry, true, true, 0)?;
        self.verify()?;
        fs::unlinkat(&self.entry, "record.json", AtFlags::empty()).map_err(|e| e.to_string())?;
        fs::unlinkat(&self.parent, &self.name, AtFlags::REMOVEDIR).map_err(|e| e.to_string())
    }
}

/// A folder held open: entries of it are removed through its descriptor, never through a link
/// or across a mount.
pub(in crate::git::worktree_cleanup) struct Folder(OwnedFd);

impl Folder {
    pub fn open(path: &Path) -> Result<Self, String> {
        let held = open_root(path)?;
        #[cfg(target_os = "linux")]
        super::mounts::check(path)?;
        Ok(Self(held))
    }

    /// Removes the entry `name` and all it holds; a link itself, never what it points to.
    pub fn remove(&self, name: &std::ffi::OsStr) -> Result<(), String> {
        let stat =
            fs::statat(&self.0, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|e| e.to_string())?;
        let flags = if FileType::from_raw_mode(stat.st_mode) == FileType::Directory {
            let opened = child(&self.0, name)?;
            walk(&opened, false, false, 0)?;
            walk(&opened, true, false, 0)?;
            AtFlags::REMOVEDIR
        } else {
            AtFlags::empty()
        };
        fs::unlinkat(&self.0, name, flags).map_err(|e| e.to_string())
    }
}

fn walk(fd: &OwnedFd, delete: bool, top: bool, depth: usize) -> Result<(), String> {
    if depth > 256 {
        return Err("Purge nesting limit exceeded".into());
    }
    let entries = Dir::read_from(fd).map_err(|e| e.to_string())?;
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        if matches!(name.to_bytes(), b"." | b"..") || (top && name.to_bytes() == b"record.json") {
            continue;
        }
        let stat = fs::statat(fd, name, AtFlags::SYMLINK_NOFOLLOW).map_err(|e| e.to_string())?;
        if FileType::from_raw_mode(stat.st_mode) == FileType::Directory {
            let opened = child(fd, name)?;
            #[cfg(test)]
            if delete {
                super::super::tests::traversal_hook();
            }
            walk(&opened, delete, false, depth + 1)?;
            if delete {
                fs::unlinkat(fd, name, AtFlags::REMOVEDIR).map_err(|e| e.to_string())?;
            }
        } else if delete {
            // unlinkat never follows a link and refuses an intervening directory/mount.
            fs::unlinkat(fd, name, AtFlags::empty()).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn ancestor_replacement_after_last_check_cannot_redirect_the_walk()
    -> Result<(), Box<dyn std::error::Error>> {
        let temp = tempfile::tempdir()?;
        let root = temp.path().canonicalize()?.join("recovery");
        let entry = root.join("tree-one");
        std::fs::create_dir_all(entry.join("tree"))?;
        std::fs::write(entry.join("record.json"), "record")?;
        std::fs::write(entry.join("tree/confirmed"), "purge this")?;
        let held = super::Purge::open(&root, &entry)?;
        let parked = root.with_extension("parked");
        let result = held.remove_after_check(|| {
            assert!(std::fs::rename(&root, &parked).is_ok());
            assert!(std::fs::create_dir_all(entry.join("tree")).is_ok());
            assert!(std::fs::write(entry.join("tree/precious"), "keep this").is_ok());
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(
            std::fs::read_to_string(entry.join("tree/precious"))?,
            "keep this"
        );
        assert!(!parked.join("tree-one/tree/confirmed").exists());
        assert!(parked.join("tree-one/record.json").exists());
        Ok(())
    }
}
