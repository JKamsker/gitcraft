# A branch's task context: resuming a branch or worktree investigation (#173 item 12).

task-context-title = Task context: { $branch }
task-context-intro = What you were doing on this branch, kept for every worktree of this repository (not in Git's history).
task-context-remote = Task contexts are kept for repositories on this computer only.
task-context-reading = Reading the task context…
task-context-read-failed = Couldn't read the task context: { $error }
task-context-none = Nothing saved for this branch yet.
task-context-damaged = The saved task context can't be read ({ $why }). Saving replaces it.
task-context-newer = A newer version of gitcraft saved this task context (format { $version }). Saving here replaces it.
task-context-saved-at = Saved { $when } at { $commit }, in { $worktree }.
task-context-saved-when = Saved { $when }, in { $worktree }.
task-context-gone = The branch no longer exists: its pinned paths can't be checked.
task-context-moved = { $count ->
        [one] The branch moved since this was saved: { $count } new commit ({ $from } → { $to }).
       *[other] The branch moved since this was saved: { $count } new commits ({ $from } → { $to }).
    }
task-context-rewritten = The branch moved since this was saved, and not only by new commits ({ $from } → { $to }).
task-context-next-step = Next step
task-context-next-step-hint = Parser failure reproduced; next inspect ReadHeader.
task-context-commands = Reproduce / test commands (one per line)
task-context-commands-hint = cargo test parser::header
task-context-copy = Copy
task-context-issue = Issue or discussion link
task-context-issue-hint = https://…
task-context-pins = Pinned paths
task-context-pin-hint = Path in the repository, e.g. src/parser.rs
task-context-pin-add = Pin
task-context-pin-open = Open
task-context-pin-edit = Edit
task-context-pin-follow = Follow rename
task-context-pin-remove = Unpin
task-context-pin-uncommitted = not committed yet
task-context-pin-renamed = renamed to { $to } since this was saved
task-context-pin-missing = no longer at the branch's tip
task-context-save = Save
task-context-open-issue = Open link
task-context-check-again = Check again
task-context-remove = Remove
task-context-unsaved = Not saved
task-context-saved = Saved.
task-context-removed = Removed.
task-context-renamed = This context came along from { $from }, which was renamed to this branch.
task-context-leftovers = { $count ->
        [one] { $count } context of a branch that no longer exists
       *[other] { $count } contexts of branches that no longer exist
    }
task-context-adopt = Use for this branch
task-context-adopt-tip = Moves this context to the branch shown here
task-context-adopt-occupied = This branch already has a context of its own, or something typed that isn't saved.
task-context-adopted = Moved to this branch.
task-context-leftover-gone = That context is no longer there.
task-context-leftover-back = That branch exists again: its context was left alone.
task-context-save-renamed = Not saved: the branch is called { $branch } now and has a context of its own. Saving again replaces that one.
task-context-menu = Task context…
task-context-menu-tip = Note the next step, commands and files of this branch's investigation
task-context-menu-next = Next step: { $step }
task-context-switcher = Task context of this branch…
task-context-switcher-tip = The next step, commands and pinned files saved for the branch checked out
task-context-switcher-saved = Has a task context
task-context-palette = Task context of this branch…
task-context-palette-hint = task next step resume investigation notes pin
