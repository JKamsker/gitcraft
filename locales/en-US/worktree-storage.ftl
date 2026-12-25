# Deleting worktrees' build output, and hibernating and restoring them (#173 item 5).

worktree-storage-title = Worktree storage
worktree-storage-palette = Worktree storage: clean up or hibernate…
worktree-storage-palette-hint = worktree
worktree-storage-menu = Storage…
worktree-storage-menu-tip = Delete this worktree's build output, or hibernate it: put it away whole and bring it back later
worktree-storage-intro = Give back the space of worktrees you aren't working in. Build output is what Cargo made in the worktree's target folder; the next build makes it again. A hibernated worktree is put away whole, with its ignored files, and its branch stays.
worktree-storage-remote = Worktrees on another machine can't be cleaned up or hibernated from here.
worktree-storage-none = This repository has no linked worktrees.
worktree-storage-look = Look at it
worktree-storage-build-kept = Build output not offered: { $why }
worktree-storage-build-scope = { $path } · { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    }
worktree-storage-build-left = { $count ->
        [one] { $count } other entry in target is not recognized as Cargo's, and stays
       *[other] { $count } other entries in target are not recognized as Cargo's, and stay
    }
worktree-storage-build-agree = Delete these for good and give back { $size }
worktree-storage-build-delete = Delete build output
worktree-storage-hibernate-kept = Can't be hibernated: { $why }
worktree-storage-untracked = { $count ->
        [one] { $count } untracked file: commit, ignore or remove it first
       *[other] { $count } untracked files: commit, ignore or remove them first
    }
worktree-storage-hibernate-agree = Put this worktree away ({ $size }, with { $ignored ->
        [one] { $ignored } ignored entry
       *[other] { $ignored } ignored entries
    } of { $ignored-size }). Its space is only given back once you delete the kept folder.
worktree-storage-hibernate = Hibernate
worktree-storage-hibernated-heading = Hibernated worktrees
worktree-storage-hibernated-none = None.
worktree-storage-stands-kept = Hibernated { $when } at { $commit }. Its folder is kept whole; deleting it gives back its space.
worktree-storage-stands-purged = Hibernated { $when } at { $commit }. Its folder was deleted; restoring checks the commit out again.
worktree-storage-returned = Hibernated { $when } at { $commit }. It is back at its place, but restoring it stopped before its end: restore it again to finish.
worktree-storage-occupied = There is something at its place now, so it can't come back there.
worktree-storage-branch-gone = Its branch no longer exists: detached at the commit it had.
worktree-storage-branch-moved = Its branch is at { $to } now: detached at the commit it had.
worktree-storage-branch-elsewhere = Its branch is checked out in { $path }: detached at the commit it had.
worktree-storage-restore = Restore
worktree-storage-purge = Delete the kept folder…
worktree-storage-purge-sure = { $ignored ->
        [0] Delete the kept folder and its reflog for good?
        [one] Delete the kept folder, its reflog and its { $ignored } ignored entry for good?
       *[other] Delete the kept folder, its reflog and its { $ignored } ignored entries for good?
    }
worktree-storage-repositories = The kept folder holds repositories of their own, whose commits may be nowhere else: { $paths }
worktree-storage-forget = Forget…
worktree-storage-forget-sure = Forget it for good?
worktree-storage-forget-tip = Drops this entry, and what keeps its commit if no branch has it.
worktree-storage-changed = Nothing was done: it changed since it was looked at. Look at it again.
worktree-storage-deleted = Build output deleted, { $freed } given back.
worktree-storage-deleted-partly = { $freed } given back, but { $count ->
        [one] { $count } entry
       *[other] { $count } entries
    } couldn't be deleted. The first: { $path }: { $error }
worktree-storage-hibernated = Hibernated { $path }.
worktree-storage-purged = The kept folder was deleted. The worktree can still be restored from its commit.
worktree-storage-forgotten = Forgotten.
worktree-storage-back-whole = Restored as it was.
worktree-storage-back-new = Restored: checked out again.

worktree-hibernate-unknown = That hibernated worktree isn't recorded any more, or a newer gitcraft wrote its record
worktree-hibernate-still-kept = Its folder is still kept. Restore it, or delete the kept folder first.
worktree-hibernate-too-big = Its record would be too large to be read again: the paths in it are too long.
worktree-hibernate-occupied = There is something at { $path } already
worktree-hibernate-own-refs = It has a ref of its own (refs/worktree) to a tag or another object that isn't a commit, which couldn't be kept for it. Delete that ref, or make it name a commit.
worktree-hibernate-purged = Its kept folder was being deleted just now. Restore it again to have it checked out anew.
worktree-hibernate-moved = It is back at { $path }, but not at its commit: a hook may have checked out something else. Restore it again to keep it like that, or remove the worktree first to have it checked out anew.
