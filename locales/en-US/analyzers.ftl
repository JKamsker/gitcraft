# Analyzers a repository brings itself (#173 item 17): the protocol's failures and the file.

analyzer-unsupported = It doesn't analyze this comparison.
analyzer-unsupported-why = It doesn't analyze this comparison: { $detail }
analyzer-error = It reported an error without saying which.
analyzer-error-why = It reported an error: { $detail }
analyzer-malformed = Its answer doesn't follow the analyzer protocol and was discarded: { $detail }
analyzer-exited = It failed with exit code { $code }.
analyzer-killed = It was ended by a signal.
analyzer-timed-out = It was stopped after its timeout of { $seconds } s.
analyzer-changed = It wasn't run: .gitcraft/analyzers.json is no longer the one you trusted.
analyzer-cancelled = It was cancelled.
analyzer-not-run = It couldn't be run to its end: { $detail }
analyzer-file-invalid = It isn't a valid list of analyzers: { $error }
analyzer-file-count = It must list 1 to { $max } analyzers.
analyzer-file-name = Analyzer number { $number } needs a name of at most 80 bytes, without control characters.
analyzer-file-duplicate = Two analyzers are named { $name }.
analyzer-file-command = The analyzer { $name } has no command, or one with invisible characters.
analyzer-file-timeout = The timeout of the analyzer { $name } must be 1 to { $max } seconds.
analyzer-file-unread = .gitcraft/analyzers.json couldn't be read: { $error }
analyzer-file-not-plain = it isn't a plain file

# In the diff (repo::diff::annotations).
diff-annotations-toggle = Analyzers in diffs: show or hide
diff-annotations-setting-label = Analyzers in diffs
diff-annotations-setting = Show what the repository's own analyzers say of a diff
diff-annotations-setting-tip = A repository can bring analyzers in .gitcraft/analyzers.json. Their annotations are marked beside the lines of a diff, with their summaries over it. They run only when you ask, and only once you trusted that file.
diff-annotations-error = Error
diff-annotations-warning = Warning
diff-annotations-info = Info
diff-annotations-mark = { $count ->
    [one] Analyzer annotation: { $severity }
   *[other] { $count } analyzer annotations, the most severe: { $severity }
}
diff-annotations-unsupported = Analyzers don't check conflicts, or what a merge resolved.
diff-annotations-untrusted = { $count ->
    [one] This repository brings an analyzer: a program of its own. It doesn't run until you trust it.
   *[other] This repository brings { $count } analyzers: programs of its own. None runs until you trust them.
}
diff-annotations-review = Review what would run
diff-annotations-trust-scope = These commands run with your rights, in the repository's folder, and can start any script in it. Your trust is for this exact text of .gitcraft/analyzers.json; the scripts it starts can change without asking you again.
diff-annotations-trust = Trust these analyzers
diff-annotations-distrust = Stop trusting them
diff-annotations-distrust-tip = Ends those running; none runs until you trust the file again.
diff-annotations-not-run = { $kind ->
    [staged] Analyzers haven't been run on the staged changes.
    [unstaged] Analyzers haven't been run on the unstaged changes.
    [since] Analyzers haven't been run on the changes since { $revisions }.
   *[commits] Analyzers haven't been run on { $revisions }.
}
diff-annotations-checking = Checking whether these are still the changes the analyzers ran on…
diff-annotations-unchecked = It couldn't be checked whether these are still the changes the analyzers ran on: { $why }
diff-annotations-stale = { $kind ->
    [staged] The staged changes aren't those the analyzers ran on any more.
    [unstaged] The unstaged changes aren't those the analyzers ran on any more.
   *[since] The changes since { $revisions } aren't those the analyzers ran on any more.
}
diff-annotations-run = Run analyzers
diff-annotations-run-again = Run again
diff-annotations-running = { $kind ->
    [staged] Running analyzers on the staged changes: { $done } of { $count } done
    [unstaged] Running analyzers on the unstaged changes: { $done } of { $count } done
    [since] Running analyzers on the changes since { $revisions }: { $done } of { $count } done
   *[commits] Running analyzers on { $revisions }: { $done } of { $count } done
}
diff-annotations-cancel = Cancel
diff-annotations-current = { $kind ->
    [staged] Analyzers on the staged changes: { $marked } marked on the lines shown
    [unstaged] Analyzers on the unstaged changes: { $marked } marked on the lines shown
    [since] Analyzers on the changes since { $revisions }: { $marked } marked on the lines shown
   *[commits] Analyzers on { $revisions }: { $marked } marked on the lines shown
}
diff-annotations-summaries = Summaries
diff-annotations-found = { $count ->
    [0] nothing found
    [one] { $count } annotation
   *[other] { $count } annotations
}
diff-annotations-listed = { $count ->
    [one] { $count } annotation has no mark here
   *[other] { $count } annotations have no mark here
}
diff-annotations-row = { $analyzer } · { $severity } · { $place } — { $message } ({ $why })
diff-annotations-why-not-shown = its line isn't shown in this diff
diff-annotations-why-converted = this diff shows the file converted, with other lines
diff-annotations-why-other-file = in another file
