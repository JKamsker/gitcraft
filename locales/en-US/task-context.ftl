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
task-context-next-step-hint = e.g. Parser failure reproduced; next inspect ReadHeader.
task-context-commands = Reproduce / test commands (one per line)
task-context-commands-hint = e.g. cargo test parser::header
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
task-context-run = Run in terminal
task-context-run-tip = Runs them in a terminal tab here, one after the other, until one fails
task-context-run-none = Type a command to run first
task-context-run-elsewhere = They run where { $branch } is checked out: switch to it here, or open its worktree
task-context-ranges = Pinned commit ranges
task-context-range-hint = Two branches, tags or commits, e.g. main..topic
task-context-range-help = Two branches, tags or commits with two dots between them, e.g. main..topic
task-context-range-full = At most { $max } ranges are kept. Unpin one first.
task-context-range-new = its commits are looked up when you save
task-context-range-compare = Compare
task-context-range-commits = { $count ->
        [one] { $count } commit
       *[other] { $count } commits
    }
task-context-range-left = { $count ->
        [one] { $count } commit, no longer in the branch's history
       *[other] { $count } commits, no longer in the branch's history
    }
task-context-range-missing = its commits are no longer in this repository
task-context-range-refused = Not saved yet: what is typed as a range can't be pinned. { $why }
task-context-range-unknown = Not saved: { $range } names something that isn't a commit in this repository.
task-context-save = Save
task-context-open-issue = Open link
task-context-check-again = Check again
task-context-remove = Remove
task-context-unsaved = Not saved
task-context-saved = Saved.
task-context-removed = Removed.
task-context-discarded = Removed the context of { $branch }.
task-context-too-large = This is too much to keep: at most { $limit } KB.
task-context-left-unsaved = What was typed for { $branch } was not saved: open its task context again.
task-context-renamed = This context came along from { $from }, which was renamed to this branch.
task-context-was = This branch was renamed: it was called { $from }.
task-context-gone-none = The branch no longer exists.
task-context-differs = Another context is saved for this branch than the fields here started from. Saving shows it before it is replaced.
task-context-blocked-here = This branch was called { $from }, and a context saved for that name waits: removing the one shown here brings it in.
task-context-blocked = This was saved for the branch that is called { $to } now, which has a context of its own.
task-context-renames-unknown = Couldn't tell whether branches were renamed or deleted: { $error }
task-context-unreadable = { $count ->
        [one] { $count } saved context of this repository can't be read and was left as it is.
       *[other] { $count } saved contexts of this repository can't be read and were left as they are.
    }
task-context-changed = Not done: { $branch } has another context than was shown here, saved meanwhile or moved along with the branch. Doing it again replaces or removes that one: “{ $text }”
task-context-changed-none = Not done: the context of { $branch } was removed meanwhile. Saving again keeps what is typed here.
task-context-changed-unreadable = Not done: the context of { $branch } was replaced meanwhile by one that can't be read. Doing it again replaces or removes that one.
task-context-leftover-changed = Nothing was changed: that branch exists again, or its context isn't the one shown any more.
task-context-held = Another gitcraft is busy with the task contexts of this repository: try again.
task-context-leftovers = { $count ->
        [one] { $count } context of a branch that no longer exists
       *[other] { $count } contexts of branches that no longer exist
    }
task-context-leftover-blocked = That branch is called { $to } now, and has a context of its own.
task-context-adopt = Use for this branch
task-context-adopt-tip = Moves this context to the branch shown here
task-context-adopt-occupied = Something is already saved or typed for this branch.
task-context-adopted = Moved to this branch.
task-context-menu = Task context…
task-context-menu-tip = Note the next step, commands and files of this branch's investigation
task-context-menu-next = Next step: { $step }
task-context-switcher = Task context of this branch…
task-context-switcher-tip = The next step, commands, pinned files and commit ranges saved for the branch checked out
task-context-switcher-saved = Has a task context
task-context-palette = Task context of this branch…
task-context-palette-hint = task next step resume investigation notes pin
