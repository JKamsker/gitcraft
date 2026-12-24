# The cherry-pick planner: which earlier commits a commit may need on another branch (#173 item 14).

cherry-plan-title = Cherry-pick planner
cherry-plan-blurb = Which earlier commits a cherry-pick may need along, why, and a rehearsal of them
cherry-plan-menu = Plan cherry-pick…
cherry-plan-menu-tip = Looks for the earlier commits this one may need on another branch, and rehearses your choice. Nothing is picked by itself.
cherry-plan-what = the commits in between

cherry-plan-commit = Cherry-pick
cherry-plan-commit-hint = commit
cherry-plan-use-selected = Use selected { $commit }
cherry-plan-onto = onto
cherry-plan-target-tip = The branch to cherry-pick onto
cherry-plan-find = Find prerequisites

cherry-plan-landed = { $target } already has this commit.
cherry-plan-landed-as = { $target } got the same change before, as { $commit }. It may have been reverted there since.
cherry-plan-summary = { $count ->
        [one] { $count } earlier commit isn’t on { $target }; { $suggested } may be needed.
       *[other] { $count } earlier commits aren’t on { $target }; { $suggested } may be needed.
    }
cherry-plan-already = { $count ->
        [one] { $count } more whose change was made there by another commit
       *[other] { $count } more whose changes were made there by other commits
    }
cherry-plan-same = same change made there
cherry-plan-same-tip = The branch’s history has a commit that makes the same change, leaving whitespace aside. It may have been reverted since.
cherry-plan-caveat = These are suggestions, not proven dependencies: a commit may be listed without being needed, and a need that shows in neither lines nor names (a changed signature, a setting) isn’t found. Merges are left out.
cherry-plan-legend-observed = read from Git
cherry-plan-legend-inferred = inferred from a name’s spelling
cherry-plan-choose-all = Tick all suggested
cherry-plan-choose-none = Untick all
cherry-plan-others = { $count ->
        [one] { $count } other commit in between, with nothing that speaks for it
       *[other] { $count } other commits in between, with nothing that speaks for them
    }
cherry-plan-tick = Pick { $commit } too: { $summary }
cherry-plan-show-commit = Show the commit in the graph
cherry-plan-open-diff = Open what the commit changed there
cherry-plan-weak = only neighbouring lines
cherry-plan-weak-tip = It changed lines right beside those needed: Git may see a conflict there, but nothing else speaks for it.
cherry-plan-more = and { $count } more
cherry-plan-clue-file = Created { $path }, which { $by } changes and { $target } doesn’t have
cherry-plan-clue-symbol = Introduced { $name } ({ $defined }), which { $by } uses ({ $used }) and which is nowhere on { $target }
cherry-plan-clue-lines = Wrote what { $by } changes in { $path } ({ $count ->
        [one] line
       *[other] lines
    } { $lines })
cherry-plan-clue-whole = Was the last to change { $path }, a binary file or submodule that { $by } changes as a whole
cherry-plan-clue-beside = Wrote lines right beside what { $by } changes in { $path } ({ $count ->
        [one] line
       *[other] lines
    } { $lines })
cherry-plan-column-picked = Picked
cherry-plan-column-commit = Commit
cherry-plan-column-summary = Summary
cherry-plan-column-why = Why it may be needed
cherry-plan-yes = yes
cherry-plan-no = no

cherry-plan-gap-commits = { $count ->
        [one] Only the latest { $count } commit in between was read.
       *[other] Only the latest { $count } commits in between were read.
    }
cherry-plan-gap-large = { $count ->
        [one] { $count } file changed by too many lines wasn’t searched for names.
       *[other] { $count } files changed by too many lines weren’t searched for names.
    }
cherry-plan-gap-untraced = { $count ->
        [one] The lines of { $count } file weren’t traced.
       *[other] The lines of { $count } files weren’t traced.
    }
cherry-plan-gap-shallow = This repository has only part of the history (a shallow clone): the oldest commits there seem to have written what is older.
cherry-plan-gap-unfollowed = { $count ->
        [one] What { $count } suggested commit needs itself wasn’t looked for.
       *[other] What { $count } suggested commits need themselves wasn’t looked for.
    }

cherry-plan-rehearse-heading = Rehearse
cherry-plan-command = Test command
cherry-plan-command-hint = none: only see whether they apply
cherry-plan-rehearse = { $count ->
        [one] Rehearse { $count } commit
       *[other] Rehearse { $count } commits
    }
cherry-plan-rehearse-tip = Picks them one by one in a scratch worktree, which is removed afterwards. Your branches and files stay as they are.
cherry-plan-stop = Stop
cherry-plan-stopping = Stopping…
cherry-plan-outdated = This rehearsal was of another choice, of another test command or of an earlier state of the branch. Rehearse again.
cherry-plan-clean = { $count ->
        [one] { $count } commit applies cleanly
       *[other] { $count } commits apply cleanly
    }, changing { $files ->
        [one] { $files } file.
       *[other] { $files } files.
    }
cherry-plan-empty = { $count ->
        [one] { $commits } had nothing left to change there and is left out.
       *[other] { $commits } had nothing left to change there and are left out.
    }
cherry-plan-stopped = Commit { $step } of { $of } conflicts:
cherry-plan-failed = Git refused commit { $step } of { $of }:
cherry-plan-left = The scratch worktree is still there: { $why }
cherry-plan-untested = No test command was run.
cherry-plan-not-run = The test command didn’t run: { $why }
cherry-plan-tests-pass = The test command passes on the result.
cherry-plan-tests-fail = The test command fails on the result.
cherry-plan-output = Output
cherry-plan-patch = Combined patch
cherry-plan-open-patch = Open what all of them together change in this file
cherry-plan-pick = { $count ->
        [one] Cherry-pick this commit…
       *[other] Cherry-pick these { $count } commits…
    }
cherry-plan-submodules = { $files } can’t be judged here: a rehearsal has no submodules checked out, so it can’t tell whether one side is simply ahead. In your own checkout the cherry-pick may go through.
cherry-plan-pick-moved = The branch moved since this was planned. Search for prerequisites again, then rehearse.
cherry-plan-pick-elsewhere = Only onto the branch it was planned for, when that is checked out and still where it was rehearsed. Check it out, or copy the command.
cherry-plan-copy = Copy command
cherry-plan-pick-body = Picks { $commits } onto { $onto }, in this order, as rehearsed.
cherry-plan-pick-button = Cherry-pick

cherry-plan-error-merge = It is a merge: plan the commits it brings in instead.
cherry-plan-error-unreadable = The commit couldn’t be read.
cherry-plan-error-stopped = Stopped.
