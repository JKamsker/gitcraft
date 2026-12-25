# The patch ledger: the changes a fork carries on purpose, and what Git says of them (#173 item 16).

patch-ledger-title = Patch ledger
patch-ledger-blurb = The changes this fork carries on purpose, and which may be upstream or conflict now
patch-ledger-menu = Record in patch ledger…
patch-ledger-menu-tip = Writes down why this fork carries the commit, so that it is checked against upstream from then on.
patch-ledger-what = the patch ledger

patch-ledger-upstream = Upstream
patch-ledger-upstream-tip = The upstream branch the patches are compared with
patch-ledger-branch = Fork
patch-ledger-branch-tip = The branch of the fork that carries the patches
patch-ledger-choose = choose a branch
patch-ledger-checked-out = checked-out branch
patch-ledger-checking = Checking the patches…
patch-ledger-scope = the ledger’s patches
patch-ledger-no-upstream = Choose the upstream branch to compare the patches with. Until then, only whether the fork has them is checked.
patch-ledger-upstream-gone = { $name } isn’t in this repository: fetch it, or choose another upstream branch. The patches aren’t compared.
patch-ledger-upstream-guessed = Compared with { $name }, as no upstream branch was chosen.
patch-ledger-summary = { $count ->
        [one] { $count } patch
       *[other] { $count } patches
    }: { $upstreamed } possibly upstreamed, { $conflicting } conflicting with upstream.
patch-ledger-caveat = These are findings, not verdicts: a patch stays in the ledger, with the status you gave it, until you change it.
patch-ledger-gap-untried = { $count ->
        [one] { $count } conflicting patch has more than { $before } patches of the ledger before it, and wasn’t tried after them.
       *[other] { $count } conflicting patches have more than { $before } patches of the ledger before them, and weren’t tried after them.
    }
patch-ledger-gap-shallow = This repository has only part of the history (a shallow clone), so a patch may be said to be missing though it is there.
patch-ledger-gap-unrecorded = Only the latest of { $count } commits that aren’t in the ledger are listed.

patch-ledger-empty = No patch is written down yet
patch-ledger-empty-why = Record a commit from its menu in the graph; once an upstream branch is chosen, the fork’s own commits are listed below too. Write down why this fork has it, the upstream issue or pull request, and the test that guards it. It is kept in this repository’s Git folder, for every worktree, and isn’t pushed.
patch-ledger-unrecorded = { $count ->
        [one] { $count } commit of the fork isn’t in the ledger
       *[other] { $count } commits of the fork aren’t in the ledger
    }
patch-ledger-record = Record…
patch-ledger-record-name = Record { $commit }: { $summary }
patch-ledger-edit = Edit
patch-ledger-edit-name = Edit “{ $purpose }”
patch-ledger-more = and { $count } more

patch-ledger-busy = The ledger is being read or saved. Nothing was changed: try again in a moment.
patch-ledger-unsaved = Save what you are writing first, or cancel it.
patch-ledger-form-new = Record a patch
patch-ledger-form-edit = Edit the patch
patch-ledger-purpose = Purpose
patch-ledger-purpose-hint = Why this fork needs it
patch-ledger-commit = Commit
patch-ledger-commit-hint = The commit that makes the change
patch-ledger-link = Upstream issue or pull request
patch-ledger-link-hint = https://…
patch-ledger-test = Regression test
patch-ledger-test-hint = The test that fails without it
patch-ledger-status = Status
patch-ledger-save = Save
patch-ledger-save-needs = It needs a purpose and a commit.
patch-ledger-cancel = Cancel
patch-ledger-remove = Remove from ledger…
patch-ledger-remove-title = Remove the patch from the ledger
patch-ledger-remove-body = “{ $purpose }” ({ $commit }) is taken out of the ledger, with everything written down about it. The commit and the branches stay as they are.
patch-ledger-remove-button = Remove

patch-ledger-status-carried = Carried
patch-ledger-status-proposed = Proposed
patch-ledger-status-upstreamed = Upstreamed
patch-ledger-status-retired = Retired
patch-ledger-flag-upstreamed = possibly upstreamed
patch-ledger-flag-conflicts = conflicts with upstream
patch-ledger-flag-missing = not on the branch
patch-ledger-flag-reverted = possibly reverted
patch-ledger-flag-still = still on the branch
patch-ledger-column-flags = Findings
patch-ledger-column-evidence = Evidence

patch-ledger-observed = read from Git
patch-ledger-inferred = inferred from a commit’s message
patch-ledger-unknown = not known
patch-ledger-guarded = Guarded by { $test }
patch-ledger-no-test = No regression test written down
patch-ledger-gone = Its commit isn’t in this repository any more.
patch-ledger-on = { $branch } has its commit.
patch-ledger-reverted = A later commit there says that it reverts it:
patch-ledger-rewritten = { $branch } has the same change as { $commit }.
patch-ledger-follow = Follow the rewritten commit
patch-ledger-follow-tip = Writes down the commit the branch has now in place of the old one.
patch-ledger-off = { $branch } doesn’t have it.
patch-ledger-off-alike = { $branch } doesn’t have it, but { $commit } has the same title.
patch-ledger-sign-contains = { $upstream } has the commit itself.
patch-ledger-sign-same = { $upstream } has the same change as { $commit }.
patch-ledger-sign-commit = The message of { $commit } on { $upstream } names this commit.
patch-ledger-sign-request = { $commit } on { $upstream } merges the pull request written down.
patch-ledger-sign-title = { $commit } on { $upstream } has the same title.
patch-ledger-sign-nothing = Picking it onto { $upstream } changes nothing.
patch-ledger-sign-back = { $commit } on { $upstream } says that it reverts it again.
patch-ledger-applies = It applies on { $upstream }.
patch-ledger-applies-after = It applies on { $upstream } only after the ledger’s patches before it.
patch-ledger-conflicts = { $count ->
        [one] It conflicts with { $upstream } in { $count } file:
       *[other] It conflicts with { $upstream } in { $count } files:
    }
patch-ledger-changed-by = changed upstream by
patch-ledger-unsure = Whether it applies couldn’t be told: { $why }

patch-ledger-error-folder = Git didn’t say where the repository’s data is.
patch-ledger-error-unreadable = { $file } can’t be read, and is left as it is: { $why }
patch-ledger-error-ids = its patches aren’t numbered as they must be, each with its own number
patch-ledger-error-large = it is too large
patch-ledger-error-newer = a newer gitcraft wrote it
patch-ledger-error-changed = The ledger was changed elsewhere since it was read. Nothing was saved: read it again, then save.
patch-ledger-error-entry = This patch was changed or taken out elsewhere after you opened it. Nothing was saved, and what you wrote is still here: copy what you need, cancel, and edit the patch as it is now.
patch-ledger-error-locked = Another gitcraft is writing the ledger, or one broke off while it did. If none is running, delete { $file }.
patch-ledger-error-moved = This patch is about another commit now. Nothing was saved: wait for the new check.
patch-ledger-error-twice = That commit is in the ledger already.
patch-ledger-error-commit = The commit couldn’t be read.
patch-ledger-error-check = The patch couldn’t be checked.
