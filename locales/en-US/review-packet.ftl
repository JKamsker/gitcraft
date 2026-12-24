# Review packets: a pull request saved as one offline HTML file (#173 item 15).

# The window that saves one.
review-packet-button = Export a review packet: this pull request as one HTML file
review-packet-title = Export review packet
review-packet-intro = { $count ->
        [one] Saves this pull request as one HTML file: its description, checks, discussions, commits and the changes of { $count } file. It opens in any browser, without gitcraft, a clone or a connection.
       *[other] Saves this pull request as one HTML file: its description, checks, discussions, commits and the changes of { $count } files. It opens in any browser, without gitcraft, a clone or a connection.
    }
review-packet-as-of = A snapshot as read { $when }, at commit { $commit }. The file doesn't update itself; load the page again first for the latest state.
review-packet-warning = The file holds the code and the comments in plain text. Whoever gets it can read all of it, with or without access to the repository.
review-packet-not-ready = The packet can be saved once the pull request and its changes have been read.
review-packet-context = Around each change
review-packet-context-lines = { $count ->
        [one] { $count } line
       *[other] { $count } lines
    }
review-packet-discussions = Discussions ({ $picked } of { $count })
review-packet-pick-all = All
review-packet-pick-none = None
review-packet-pick-open = Leave out resolved
review-packet-pending = { $count ->
        [one] { $count } comment of your pending review is left out: nobody else has seen it yet.
       *[other] { $count } comments of your pending review are left out: nobody else has seen them yet.
    }
review-packet-reading = Reading the changes and looking for secrets: { $done } of { $count } files
review-packet-read-failed = Couldn't read the changes: { $error }
review-packet-stopped = Stopped.
review-packet-again = Try again
review-packet-no-secrets = No likely secrets found. Only common patterns are known, so look yourself too.
review-packet-secrets = { $count ->
        [one] { $count } place may hold a secret:
       *[other] { $count } places may hold secrets:
    }
review-packet-secret-about = Title, description, commits or checks
review-packet-secret-said = Discussion started by { $author }
review-packet-secret-line = { $old ->
        [yes] { $path }:{ $line } (removed line)
       *[no] { $path }:{ $line }
    }
review-packet-more = …and { $count } more
review-packet-accept = I've looked at these places, and they may be shared
review-packet-save = Save as…
review-packet-cancel = Cancel
review-packet-saved = Review packet saved to { $file }
review-packet-failed = Couldn't save the review packet: { $error }

# The page itself.
review-packet-snapshot = Offline snapshot, not a live review.
review-packet-snapshot-means = The pull request may have changed since it was read: commits, checks and discussions are as they were then.
review-packet-open-live = Open the pull request
review-packet-read-at = Read
review-packet-saved-at = Saved
review-packet-contents = Contents
review-packet-repository = Repository
review-packet-author = Author
review-packet-head = Proposed
review-packet-base = Into
review-packet-merge-base = Compared with (merge base)
review-packet-created = Opened
review-packet-updated = Updated
review-packet-description = Description
review-packet-no-description = No description.
review-packet-checks = Checks
review-packet-checks-as-of = For commit { $commit }, as read
review-packet-checks-unread = The checks couldn't be read, so how they stand is unknown.
review-packet-no-checks = No checks had been reported.
review-packet-check-state = State
review-packet-check-name = Check
review-packet-check-detail = Details
review-packet-check-time = Last reported
review-packet-check-no-time = not given
review-packet-conversation = Conversation
review-packet-no-conversation = Nothing had been said.
review-packet-threads-unread = The comments on lines couldn't be read, so they are missing here.
review-packet-left-out = { $count ->
        [one] { $count } discussion was left out when this file was saved.
       *[other] { $count } discussions were left out when this file was saved.
    }
review-packet-on-lines = On lines of the changes
review-packet-commits = Commits
review-packet-changes = Changes
review-packet-files = { $count ->
        [one] Changes in { $count } file
       *[other] Changes in { $count } files
    }
review-packet-file-status = { $status ->
        [A] added
        [D] deleted
        [R] renamed
        [C] copied
        [T] type changed
       *[M] modified
    }
review-packet-file-from = Was { $path }
review-packet-file-mode = File mode { $old } → { $new }
review-packet-file-binary = A binary file: its contents aren't shown.
review-packet-file-unread = Its changes couldn't be read, so they are missing here.
review-packet-file-too-long = Too long for this file, so its changes are left out. In a clone, see them with
review-packet-line-cut = … ({ $count } more characters left out)
review-packet-threads-loose = Discussions on lines that aren't shown, or on an earlier version of the file:
review-packet-threads-elsewhere = Discussions on files that aren't changed any more
review-packet-thread-old = on the old version
review-packet-thread-resolved = resolved
review-packet-thread-outdated = outdated
review-packet-thread-more = This discussion has more comments than were read. The rest are on the pull request's page.
