# Staging and committing

The right panel: staging files, hunks or single lines, the commit box, sign-offs, hooks and AI commit messages.

## Staging

- Conflicted / unstaged / staged lists with stage, unstage, discard and mark-resolved buttons,
  _Stage all_ / _Unstage all_; right-click a file to open it, open it in your editor, show it in
  its folder, see its history or blame, or ignore it (the file, its extension or its folder go
  into `.gitignore`; a tracked file stops being tracked).
- _Path_ / _Tree_ at the top of the pane lists the files of the changes, a commit, a comparison
  or a pull request flat with their paths, or as a tree of their folders; a folder folds with a
  click and says how many files it holds. The choice is remembered.
- Part of a file: _Stage hunk_, _Discard hunk_ and _Unstage hunk_ on each hunk of its diff, or
  click the +/− gutter beside the changed lines you want (Shift+click for a range) and stage, unstage or discard only
  those. Discarding can be undone with Ctrl+Z.

## The commit box

- Commit box (Ctrl+Enter, from anywhere in the tab: with no summary yet it goes to the summary;
  with nothing staged it stages everything), _Amend last commit_
  (warns when the commit is already pushed), the identity you commit as (and whether it is the
  repository's own, the profile's or the global one), and saved identities or profile authors
  to switch a repository to; _Use the profile's author_ takes the repository's own out again.

## Test staged changes

Beside Commit, the **Test staged changes** flask opens a popup with the command, run/cancel
controls and result. It runs the test-lane command against a disposable
snapshot of the index, including partial staging, additions, deletions, renames and modes.
Files contain the raw indexed blob bytes: no checkout filter, CRLF or working-tree-encoding
conversion is applied. This policy is shown before running the command.
Edit the command for this tab before running it. The repository default is the existing
`test.default.command` setting used by Test commits.

The panel shows the tested tree, command, exit code, elapsed time and last 200 output lines.
A staging operation or changed command/environment marks the result stale; external changes
are invalidated on index/configuration watcher events and status refreshes. Watches are rebuilt
after configuration or HEAD changes, including inactive and missing include targets and their
existing parent directories. Results remain unverified during registration, with a
verifying indication while the background fingerprint check is pending. Results stay in
this tab only and never become commit-history test notes. Tool or dependency changes outside
the environment variables and Git configuration require another run.

Only local repositories are supported in this first version. Resolve index conflicts first;
submodules, sparse checkouts and skip-worktree entries are refused. Checkout filters,
including Git LFS and effective negative filter declarations in tree/info attributes, are
refused before the command starts. First remove the effective filter declaration from
staged .gitattributes or repository info/attributes and stage ordinary contents. Then
prepare any required assets explicitly in the command. Preparation writes raw Git objects
directly, so even a concurrent attribute/config change cannot activate a filter or conversion.
Global attributes are disabled for the preflight query.
Repository info attributes are included in the result fingerprint. The copied index is
written from an empty working directory so Git cannot rehash live source files. Source hooks and
filesystem-monitor extensions are disabled throughout preparation. Staged symlinks (mode
120000) are not supported in v1, even with contained targets; test them in your working tree.
Symlink support is deferred until filesystem alias containment can be guaranteed.
The portable path preflight rejects case/Unicode collisions, Windows reserved names,
Git-protected NTFS/HFS aliases (including GIT~1 and ignorable Unicode), invalid components
and absolute checkout paths longer than 240 UTF-16 units. Before writing, every raw blob is
hashed with Git's repository object format (SHA-1 or SHA-256, including the blob header)
and compared with its indexed object ID; same-length object-store corruption is refused.
The resulting namespace, regular files and executable modes are checked before execution.

Coverage measured by the command can be shown on the staged diff's lines: write the report and
a `<report>.sha` holding `tree <id>` (in the snapshot, `git rev-parse 'HEAD^{tree}'` is the
tested tree) outside the snapshot. See [Test coverage](diffs.md#test-coverage).

Ignored assets, build outputs and untracked helpers are excluded.
Prepare dependencies inside the snapshot in the test command (for example, `npm ci && npm test`).
The copied index and repository info attributes must be regular files, read through one
opened handle in cancellable chunks; each is limited to 64 MiB even if it grows while read. A snapshot is
limited to 10,000 files and an estimated 512 MiB of snapshot storage (4 KiB allocation units plus directory entries).
These limits are checked before materialization. Build outputs have no filesystem quota:
choose commands that bound their generated files and disk use. Preparation and execution
share one cancellable 20-minute deadline; each cleanup attempt has a separate 30-second
process budget (at most three attempts). The command runs through Git's shell. Closing the
tab cancels it too. The existing scratch-worktree backend removes the checkout after a
run. Each exclusive allocation contains a random-token ownership marker outside the checkout;
a matching record in the scratch parent records the allocation ID, creation time, owner PID,
machine and available boot ID. Cleanup requires both records to match. Crash recovery only
considers verified allocations with dead owners; it uses plain worktree removal, preserving
modified or locked worktrees with a .preserved marker instead of forcing deletion. Legacy,
unmarked or mismatched paths are left untouched. Gitcraft never enumerates host processes
for cleanup; it only queries the recorded owner. A reused live PID conservatively retains
the allocation when no boot identity is available.

## Check generated files

_Check generated files…_ in the flask's popup, or in the palette, tells whether staged generated
files (API clients, protobuf code, serializers, documentation) are what the staged sources
generate. A repository describes its generators in `.gitcraft/generators.json`:

```json
{ "generators": [ {
  "name": "API client",
  "command": "protoc --go_out=client api.proto",
  "outputs": ["client"],
  "tool": { "check": "protoc --version", "version": "25.1" },
  "scripts": ["tools/codegen"]
} ] }
```

- `outputs`: the files and folders it writes, relative to the repository's root. Only these are
  compared, and two generators can't share one. List only generated files: name them one by one
  where a folder holds their sources too, or `make` can't tell which are newer.
- `tool` (optional): a command that prints the tool's version, and the version it must print.
- `scripts` (optional): files or folders of the repository that the command runs without naming
  them.

**Consent.** The definitions are read from the index. Nothing in them runs, the version check
included, until you have seen the commands and picked _Allow and run_. The consent is kept in
gitcraft's settings, not in the repository, for exactly the text shown plus the scripts it covers:
the ones listed, and the files the commands run or name. When any of them is staged differently, for
example after checking out someone's pull request, you are asked again. The run checks this once
more in the snapshot itself. For `make`, `npm`, `just`, `gradle` and similar tools that includes the
build file at the root or in a folder the command names (`Makefile`, `package.json` and so on). A
covered file that an earlier generator changed isn't run: stage the change first, so that you are
asked about it. A data file that a command only names (such as `api.proto`) and the outputs are not
covered, as they change all the time; the window lists the files and folders named but not covered,
so check that the commands don't run any of it. It shows the first 20 and how many more there are:
look those up in the repository, or list what is run under `scripts`. Consent does not cover other
code the commands reach, such as packages or what a build file includes; list the repository's own
under `scripts`. Take a consent back in the window or under Settings → Custom commands; that also
stops a run.

**Result.** The generators run in order in one disposable snapshot of the index, under the limits of
[Test staged changes](#test-staged-changes). gitcraft itself doesn't touch your index and files for
it, but the snapshot is not a sandbox: a command can do whatever you can, also outside of it. Each
generator is reported on its own, and one that fails leaves nothing behind in its outputs for the
next. What a generator writes elsewhere in the snapshot, such as installed packages, stays for the
next ones, so list everything it generates as its outputs. The staged outputs are made older than
their sources, so `make` and similar tools generate them again:

- _Up to date_ or _Stale_, with the files that differ and their diffs. Files are compared as
  `git add` would stage them: line endings are normalized and new ignored files are left out.
  A staged file that is no longer generated counts as one that differs only when the generator
  removes it, so have the command clean its output folder first if that matters to you.
- _Not certain_: nothing differs, but it left some of its staged files alone. It may have found
  nothing to do, not have looked at what changed, or no longer generate them.
- _Tool missing_, another version than the pinned one, or a failure: nothing was compared, so the
  files are not called stale. A missing tool is recognized by the shell's exit code 127, also when a
  script passes it on; any other, such as the 2 of `make`, shows as a failure.

Tick the files you want and stage them. This changes the index only (your working files stay as they
are), is refused when something was staged since the run, and can be undone with Ctrl+Z, unless one
of them was staged differently since. All of them are staged or none is. Where a file became a
folder, or the other way round, pick the removed files along with the new ones. A file that is only
announced with `git add -N` isn't replaced: stage it or take it out of the index first. gitcraft
can't tell which staged files a generator reads, so don't stage its sources in the moment you stage
its results. Staging ends the result: run again to stage more. On Windows and macOS a generated name
that differs from the staged one only in upper and lower case isn't noticed.

## Templates, trailers and issue links

- The commit box starts from the repository's `commit.template` (`~` and relative paths as git
  reads them; its comment lines are left out, because git keeps a message it is given as it
  is) and then runs its `prepare-commit-msg` hook with the arguments git passes, as git's own
  editor would (stopped after 10 seconds; an error shows under the message and never stops a
  commit; the options can leave the hook out, since git runs it again when committing). An
  unchanged template isn't committed, as git refuses it; amending, or a merge's message, takes
  its place. Above the message: templates (`commit.template`, _Run prepare-commit-msg_, saved
  ones for this repository or all), a type / scope picker (Conventional Commits, Gitmoji or
  none), _Add co-author_ (the repository's authors as `.mailmap` names them, written as a
  `Co-authored-by:` trailer by `git interpret-trailers`) and the options. A template that
  replaces what was typed can be undone. Typing completes the names of changed files and the
  types and scopes used before: while the list shows, Tab takes the suggestion instead of
  moving to the next field.
- Issue references in a commit's message link to their page: `#12` to the forge's issue, and
  patterns of your own (`JIRA-\d+` → `https://jira.example.com/browse/$0`).

## AI commit messages

- AI commit messages through a command-line tool you already have: the sparkles button in the
  commit box sends the staged diff to `claude -p`, `codex exec`, `gh copilot` or a command of
  your own (Settings → AI) and fills in the message; a message already typed is only replaced
  if you choose to. _Review this branch_ in a branch's menu does the same with what the branch
  adds to the branch pull requests go to (main, master or develop) and shows the answer in a
  window. When amending, the message is written from the last commit with what is staged. The tool runs on the repository's machine (here,
  in WSL or over SSH) with its own sign-in, the prompt on its input: gitcraft keeps no API key.
  Off until you pick a tool; the tools installed there are found for you, without running them.
  GitHub Copilot counts as found when `gh` and the Copilot CLI are both there (`copilot` on the
  PATH, or the copy `gh copilot` downloads); this assumes gh 2.86 or newer, whose built-in
  `copilot` command runs it. The diff sent is cut
  to a size you set (64 KB at first), each file getting a fair share, lock files and what didn't
  fit named with their line counts; the prompt follows the repository's style (Conventional
  Commits when its history uses them) and can be edited. Cancel stops the tool, and one that
  takes over 5 minutes is stopped.

## Sign-off (DCO) and hooks

- _Sign off_ in the commit box adds `Signed-off-by` with your name and email (DCO). It is on
  by itself in a repository with a `DCO` file (`DCO.md`, `DCO.txt`…) or `.github/dco.yml`
  committed, and while a pull request whose DCO check fails is open. Turning it the other way is
  kept for the repository (`gitcraft.signOff` in its git config); turning it back to what the
  repository asks takes that out again. In a repository that asks for sign-offs, a commit
  without its author's says so in the commit pane, and a pull request's page lists the commits
  the DCO check refuses under _Sign-off (DCO)_ (and marks them among its commits); elsewhere
  nothing is flagged. With the pull request's branch checked out at its latest commit, _Sign
  off the branch's commits…_ shows what it will do, then adds your sign-off to every commit of
  the branch (`rebase --signoff`; a branch with merges is refused) and force-pushes it with a
  lease, so that a push made by someone else since isn't overwritten (one already fetched must
  be pulled first). Ctrl+Z puts the commits as they were back, on the remote and here; if the
  push fails, the rewrite stays undoable here.
- _Skip hooks_ in the commit box, or _Push, skipping hooks_ (right-click Push, or the palette),
  runs that one commit or push with `--no-verify`. When a hook makes an operation fail, the
  error names it (`the pre-commit hook stopped it (exit code 1)`), then says what it printed;
  hooks whose exit git ignores (`post-commit`…) are never blamed.

## Fixing older commits

- _Fold staged changes into this commit_ (a commit's menu in the graph, or _Fold…_ beside
  _Amend last commit_): the staged changes go into an older commit of the checked-out branch. The dialog
  first shows that commit and the commits after it that get rewritten, and warns when any of
  them is already pushed (a force push will be needed). The changes are committed as
  `fixup! <summary>` (with your hooks and signing) and melded in by a rebase without the
  editor; unstaged and untracked changes stay as they are. _Keep as fixup! commit for later_
  leaves the `fixup!` commit on top instead, for a later `git rebase -i --autosquash`. A
  conflict stops it like any rebase: _Continue rebase_ finishes it, _Abort_ goes back to
  before the fold. Ctrl+Z undoes the whole of it, the changes staged again. It is greyed out
  with why when nothing is staged, HEAD is detached, the commit is a merge or has merges after
  it, or another operation (rebase, merge, cherry-pick…) is in progress.

## Reverting part of a past commit

- Undo part of a past commit: _Revert changes to this file_ in a commit's file list, _Revert
  file_, _Revert hunk_ and _Revert N lines_ (after selecting lines in the +/− gutter) in its diff. The piece is
  reverse-applied to the working tree (`git apply -R`), to look over before committing; when it
  applies as it is, Ctrl+Z takes it out again. When the file has changed since, a 3-way merge
  puts it in (staged); overlapping changes are left as conflicts to settle. Binary files and
  submodules are refused.
