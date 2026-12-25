# A workspace's commits as a file, and such a file opened (#173 item 10).

workspace-manifest-menu = Pin to a manifest…
workspace-manifest-link = Open a manifest…
workspace-manifest-link-tip = Open the exact commits of a workspace that was saved to a file, each in a new worktree
workspace-manifest-filter = Workspace manifest

workspace-manifest-pin-title = Pin “{ $name }”
workspace-manifest-pin-intro = Saves the commit each repository has checked out, where it can be had, and the path and commit of each submodule in it. No files go in, nor where the repositories are on this computer, and web addresses lose their user, password and query.
workspace-manifest-unborn = It has no commits yet, so there is nothing to pin.
workspace-manifest-uncommitted = { $count ->
        [one] { $count } uncommitted change is not in the commit: whoever opens it won't have it.
       *[other] { $count } uncommitted changes are not in the commit: whoever opens it won't have them.
    }
workspace-manifest-no-remote = It has no remote others can reach, so only a repository that has the commit already can open it.
workspace-manifest-unpublished = No remote is known to have this commit. Push it first, so that others can get it.
workspace-manifest-submodules = { $count ->
        [one] with { $count } submodule commit
       *[other] with { $count } submodule commits
    }
workspace-manifest-submodules-unpublished = { $count ->
        [one] No remote is known to have the commit of its submodule { $paths }. Push it there first.
       *[other] No remote is known to have the commits of its submodules { $paths }. Push them there first.
    }
workspace-manifest-unreadable = It can't be saved: a manifest has every repository of the workspace. Settle what is said above and look again, or take that repository out of the workspace.
workspace-manifest-label = Label
workspace-manifest-label-none = None
workspace-manifest-label-known-working = Known working
workspace-manifest-label-customer-reproduction = Customer reproduction
workspace-manifest-save = Save…
workspace-manifest-save-title = Save the manifest
workspace-manifest-saved = Saved to { $path }.
workspace-manifest-again = Look again
workspace-manifest-close = Close

workspace-manifest-open-title = Open a manifest
workspace-manifest-open-named = Open “{ $name }”
workspace-manifest-open-intro = Each repository opens at the commit in the manifest, detached, in a new worktree. A commit that is missing isn't fetched, no branch is used instead, and your checkouts stay as they are.
workspace-manifest-branch-tip = The branch it was on when it was pinned. Only the commit counts.
workspace-manifest-ready = { $path } has the commit.
workspace-manifest-lacks = { $path } doesn't have this commit. Fetch there, then look again.
workspace-manifest-other-submodule = In { $path }, this commit records another commit of the submodule { $submodule } than the manifest says.
workspace-manifest-no-repository = No repository gitcraft knows here has this remote. Clone it first, or choose its folder.
workspace-manifest-failed = { $path } couldn't be read: { $detail }
workspace-manifest-remote = Worktrees of a repository on another machine can't be made from a manifest.
workspace-manifest-choose = Choose its folder…
workspace-manifest-folder = New worktrees in
workspace-manifest-folder-whole = Give the whole path of a folder on this computer.
workspace-manifest-browse = Browse…
workspace-manifest-create = { $count ->
        [0] Create worktrees
        [one] Create { $count } worktree
       *[other] Create { $count } worktrees
    }
workspace-manifest-made = Opened in { $path }
workspace-manifest-submodules-empty = { $count ->
        [one] Its { $count } submodule isn't checked out yet: open the worktree and update it there.
       *[other] Its { $count } submodules aren't checked out yet: open the worktree and update them there.
    }
workspace-manifest-kept = They are in the workspace “{ $name }”.
workspace-manifest-occupied = There is something at { $path } already
workspace-manifest-no-commit = The commit isn't there any more
workspace-manifest-wait = Worktrees of a manifest are still being made: wait for them before switching profiles
workspace-manifest-moved = The worktree at { $path } was made, but is not at the commit: a hook may have checked out something else. Remove it before you try again.
workspace-manifest-made-other-submodule = The worktree at { $path } was made at the commit, but that records another commit of the submodule { $submodule } than the manifest says.
workspace-manifest-hook = It is complete, but git reported a problem afterwards, most likely from a hook: { $detail }

workspace-manifest-not-one = This isn't a gitcraft workspace manifest.
workspace-manifest-too-big = This file is too large to be a workspace manifest.
workspace-manifest-newer = This manifest is of version { $version }, which needs a newer gitcraft.
workspace-manifest-damaged = This manifest can't be used: { $detail }
