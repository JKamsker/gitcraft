# Branches, worktrees, stashes and tags

The left panel: local and remote branches, stacked branches, worktrees, submodules, stashes and tags.

## Branches

- Local branches with ahead/behind; right-click: check out (or in a new worktree), fast-forward,
  merge into / (interactively) rebase onto the current branch, push, create a pull request,
  rename, delete (here, or here and on the remote in one go)…
- _Set upstream…_ / _Change upstream…_ is directly in every local branch menu,
  including the checked-out branch. Branch details show its current upstream or _None_.
  Search the picker by branch path, remote alias, or displayed caption; choices are grouped
  by remote and show the full remote/branch and URL. _Include hidden remotes_ reveals
  remotes hidden in the sidebar or graph. Only already fetched refs can be selected.
  An unavailable upstream can be changed or unset. Apply rechecks the snapshot; if it
  changed, refresh and choose again. Undo restores the exact previous tracking values.
- _Publish branch…_ chooses a remote and destination branch. _Preview publication_ shows
  the local source commit, full destination ref and effective push URLs without fetching or
  pushing. _Push and set upstream_ continues through the normal push checklist, including
  protection, authentication and conflict handling. Cancel leaves tracking unchanged; only
  a successful reviewed push sets the upstream. Gerrit review submission remains separate.
- _Pin to top_ (a branch's menu) keeps a branch at the top of _Local_; _Name_ / _Recent_ in the
  panel's header sorts the others by name or by their last commit, newest first. Both are kept
  per repository.
- _merged_ and _stale_ marks on the branches whose work is in the default branch (merged,
  rebased or cherry-picked, or squash-merged by a pull request into it) or that had no commit
  for 90 days (Settings → Git), next to _gone_ for an upstream deleted on the remote. The brush
  in the panel's header (or _Select stale or merged branches…_ in the palette) lists them, and
  those gone, with why; only the merged ones start ticked. It deletes the ticked ones here, and
  if asked their branches of the same name on the remote, in one go that Undo brings back, after
  checking that nothing would be refused. It never offers the checked-out branch, the default
  one, or one checked out in a worktree.
- Hide a branch from the graph with the eye on its row (on hover), or _Solo_ some from their
  menu to see only those; the graph then has just the commits of the branches it shows and the
  checked-out one. _Viewing 12 of 55_ at the top says how many it shows, with _Show all_. Kept
  per repository.

## Stacked branches

- Stacked branches: _This branch is based on…_ in a branch's menu records the branch it is a
  layer on (`branch.<name>.gitcraft-parent` in the repository's git config, with the parent's
  commit it was based on as `gitcraft-parent-base`), the one history suggests picked first: the
  local branch it forks from last. _STACKS_ then shows each stack as `main → schema → api → ui`,
  every layer with the commits it adds, its pull request and a warning when its parent moved on
  (amended, rebased, new commits) and it needs restacking; a branch pill's tooltip in the graph
  names its stack. _Changes api adds to schema_ in a layer's menu shows only its own changes.
  Undoable; _Remove from its stack_ takes a branch out, and renaming a branch takes the layers on
  it along.
- Restacking: after a lower branch changes (amended, rebased, new commits), STACKS says _3
  dependent branches need updating_; _Restack…_ (or _Restack the branches on it…_ in a branch's
  menu) previews each one's new base and how many commits move, then replays them in order with
  `git rebase --onto <parent's tip> <its old base>`, the old base being the parent's commit it was
  recorded on. A branch checked out in another worktree is rebased in that worktree (which git's
  `--update-refs` would skip). The others are rebased here, which needs this worktree clean;
  what you had checked out is checked out again at the end. A conflict stops it, kept in the repository's config
  (`gitcraft-restack.*`), so _Continue restack_ (after resolving) or _Abort restack_ (every
  branch back, with its recorded base) works after a restart too. One Ctrl+Z puts every branch
  it moved back. The interactive rebase has _Update dependent branches_ (`--update-refs`, git
  2.38+) for rebasing a stack from its top in one go.

## Remotes

- Remotes: add, edit (name and URL), fetch one, remove; their branches below each.
  Right-click a remote, or use its actions button, to select the primary forge (marked
  with a star), or hide its branches in the sidebar or graph. Sidebar hiding keeps the
  remote header and a _Show remote branches in sidebar_ action. Graph hiding removes
  history reachable only from that remote; local HEAD and its ancestry stay visible.
  Individual _Show_ and _Solo_ still work within hidden graph groups. These independent
  preferences are kept per repository; _Show all_ restores graph visibility.

## Worktrees

- Worktrees: a yellow dot in place of the folder icon marks the others with uncommitted changes,
  here and in the switcher. Add (existing or new branch), open in the same tab (the tab then shows the branch, a searchable switcher and a button to close the worktree, and what you left keeps running; can be turned off in Settings) or a new one, open a terminal there, lock, remove,
  prune. A worktree on no branch is removed only when forced while no branch, tag or remote branch
  has the commit checked out there.
- Add worktree has a **Default worktrees root**, saved for this repository when you add.
  By default it is a sibling folder, `../<repo>.wt/`; branch names keep their subfolders:
  `feat/awesome-stuff` in `gitcraft` goes to `../gitcraft.wt/feat/awesome-stuff`.
  Type or browse for another root, or choose **Inside repository** for `.worktrees/`.
  Relative roots are resolved from the main checkout, and the setting is shared by all its
  worktrees, including worktrees created for pull requests, issues and agent tasks.
  Worktree folders inside a checkout are ignored through Git's local `info/exclude`, without changing
  the repository's `.gitignore`. The final **Worktree folder** can still be overridden for
  an individual worktree; **Use branch folder** restores the suggestion.
- Collision matrix (a worktree's menu → _Collision matrix…_): for branches worked on side by side,
  by agents in worktrees or otherwise, every pair is merged in memory (`git merge-tree`, git 2.38
  or later: nothing is checked out, no branch moves) and each with the branch they land on. The
  branches of the linked worktrees are ticked; tick others, or pick another branch to land on.
  Each cell says how many files the pair conflicts on (hover for them, click to compare the
  two; `?` when a pair couldn't be merged in memory, and why). Below it is the order to land
  them in with the fewest branches to rework: as many as merge cleanly with each other and the
  target first, then the rest, fewest files to resolve first. It is a prediction pair by pair;
  Esc puts the window away and the menu brings it back as it was.
- Agent fence (a worktree's menu → _Agent fence…_): one list per repository of the paths agents
  must stay out of (secrets, `.env`, CI workflows, migrations, lockfiles…), in `.gitignore`'s
  syntax without `!` exceptions, any case, kept in the repository's git config
  (`gitcraft.fence`, shared by its worktrees). It is written into every worktree's Claude Code
  deny rules (`.claude/settings.local.json`, kept out of git through `info/exclude`), also into
  worktrees added later, and, when ticked, into a block of `.cursorignore` and a section of
  `AGENTS.md` for Codex (files a repository usually tracks, so they show as changed); only
  gitcraft's own entries are replaced. Rules can leak (a script the agent runs reads the file
  anyway), so gitcraft checks the result: a linked worktree whose commits (since its merge-base
  with the main worktree's commit, or the default branch in a bare layout), uncommitted
  changes, untracked files or ignored files touch the fence turns red, as does one that can't
  be checked; its hover lists the paths. A merge, fast-forward or rebase onto any branch is
  first checked in the background (what its commits bring in, and its worktree if it has one)
  and asks for a confirmation when they touched the fence. Cherry-picks and merges on the forge
  aren't checked. A copied `.env` in a worktree counts too: the fence says where agents work.
- Scope drift (a linked worktree's menu → _Scope drift…_): what the worktree changed since it
  left the main branch (committed, uncommitted and new files), set against its task: the text
  written in the window (kept in the worktree's own git folder, never committed) or, without
  one, the issue its branch names (`fix/123-login`, `issue-77`, not dates) or the task does
  (`fixes #12`), read through `gh` / `glab`. Exact
  figures first: _14 files changed, 9 files in 5 folders the task doesn't mention, added 2
  dependencies (Cargo, npm, Python, Go, Ruby, Composer), changed 3 public signatures, 40%
  formatting only_ (a signature is its declaration's first line; the line figures are of tracked
  files). Each item opens the worktree's changes and the item's first file (a change only that
  worktree's working tree has opens the worktree itself). _Ask a
  coding agent_ optionally runs `claude -p` (or `codex exec`) here with the task and the paths,
  no file contents, for a second opinion.
- **Task context…** (a local branch's menu, the switcher, the command palette) keeps what an
  investigation on a branch needs: the next step, the commands that reproduce it, an issue link,
  pinned paths and pinned commit ranges. It is kept in the repository's Git folder for all its
  worktrees, not in its history, and says how the branch and what is pinned changed since.
  **Run in terminal**, in the tab that has the branch checked out, runs the commands in a
  terminal tab, one after the other until one fails. A range such as `main..topic` is pinned to
  the commits it names when you save: it stays on them when the branches move, says when the
  branch no longer has them, and opens as a comparison. Pin the same names again to move it to
  what they mean now.
  When a branch is renamed, in gitcraft or elsewhere, its context goes along, as long as the
  branch's reflog records the rename and still reaches back to when the context was saved, and
  the new name has no context yet. Saving never replaces a context that changed meanwhile
  without saying so first. When the new name already has a context, for example one left by a
  deleted branch, the window shows that one and says that the renamed branch's waits: _Remove_
  brings it in. The window lists the contexts of branches that no longer exist: _Use for this
  branch_ moves one to a branch without a context, _Remove_ deletes it. Nothing is removed by
  itself.

- Worktree storage (a linked worktree's menu → _Storage…_, _Worktree storage_ in the palette, or
  _Clean up or hibernate…_ on a worktree in the constellation's resources) gives back the space of
  worktrees you aren't working in, on this computer. Nothing is done before you look at what it
  found and agree to it, and it is all checked again just before: if anything changed, nothing is
  touched. The main worktree, the one shown, locked ones and those open in another tab or terminal
  are left alone.
  - _Delete build output_ removes what Cargo made in the worktree's `target` folder: only entries
    named the way Cargo names them, only when git ignores the folder and Cargo marked it as its
    own, and never while a build runs. Anything else in `target` stays and is counted. The next
    build makes it again. Uncommitted changes don't matter to it.
  - _Hibernate_ puts a clean worktree away whole, ignored files included, and keeps its branch.
    One with uncommitted or untracked files, an operation in progress or no branch is refused,
    and so is one with submodules checked out, another worktree inside it, or files git was told
    not to look at for changes (`skip-worktree`, `assume-unchanged`).
    Its _next step_, if you saved one, stays with its branch. _Restore_ brings it back to the same
    place; when its branch moved, was deleted or is checked out elsewhere, it comes back detached
    at the commit it had, and says so. Hibernating alone frees nothing: _Delete the kept folder…_
    does, for good, after which _Restore_ checks the commit out again without the ignored files.
    Commits only the worktree's own reflog had are kept until it is restored or forgotten.
    _Forget…_ drops the entry once its folder is no longer kept.

## Patch ledger

- _Insights: Patch ledger_ (palette), or _Record in patch ledger…_ in a commit's menu →
  _Patches_, keeps a list of the changes a fork carries on purpose: why, the commit, the
  upstream issue or pull request, the regression test, and a status (carried, proposed,
  upstreamed, retired). It is kept in `gitcraft/patch-ledger.json` in the repository's Git
  folder, on the repository's machine: every worktree has the same one, and it is not pushed.
- Choose the upstream branch (`upstream/main` and the like are guessed) and the fork's branch,
  and each patch is checked against them as they were last fetched, always with the evidence:
  _possibly upstreamed_ when upstream has the commit, the same change under another commit
  (patch-id), a commit whose message names it, its pull request or its title, or when picking it
  there changes nothing; _conflicts with upstream_ with the files and the upstream commits that
  changed them; _not on the branch_ when the fork lost it; _possibly reverted_ when a later
  commit of the fork says that it reverts it, or the merge that brought it. One that was rebased is found again
  by its change, and _Follow the rewritten commit_ writes down the new one.
- These are findings, not verdicts. Nothing is dropped and no status is changed for you: a patch
  leaves the ledger only with _Remove from ledger…_, which asks first. The fork's commits that
  aren't in it are listed below, each to record. What you are writing stays with the tab until you save or
  cancel it, and a patch changed elsewhere meanwhile (another window or machine) is never
  overwritten. Checking whether a patch applies needs git 2.40.

## Submodules

- Submodules (shown when the repository has any): each with its commit and whether it is
  modified, not initialised or out of date. Update one or all (`git submodule update --init
  --recursive`), open one in a new tab (or double-click it), show it in its folder. _Keep
  submodules up to date_ in Settings → Git updates them after every checkout, pull, merge and
  rebase.

## Stashes

- Stashes: stash (with a message, untracked files included or not), see what a stash holds,
  apply, pop, drop. Stash only some files (`git stash push -- <paths>`: Ctrl+click files in the
  changes to pick them, or _Stash this file…_ on a file's menu), only what is staged (`git stash
  push --staged`, git 2.35+), or save a _Snapshot_: a stash of every change that leaves the
  working tree and the staging exactly as they are. All of them are undone with Ctrl+Z.

## Tags

- Tags: create (light or annotated, optionally pushed), push, delete locally or on the remote.
