clone-free-title = { $repository } #{ $number }
clone-free-unexpected = GitHub answered something gitcraft doesn't understand
clone-free-about = Shown without a clone. Comments and reviews you send from here go straight to GitHub. To edit, run or merge it, check it out.
clone-free-check-out = Check out locally…
clone-free-check-out-why = Edit, run and merge it on this machine: opens it in the clone you have, or clones the repository first. Its branch isn't switched to yet
clone-free-in-browser = Open in the browser
clone-free-reload = Load again
clone-free-again = Try again
clone-free-settings = Connection settings…
clone-free-conversation = CONVERSATION
clone-free-back = Back to the pull request
clone-free-changes = Changes
clone-free-after = File after
clone-free-before = File before
clone-free-added = The pull request adds this file: there is nothing before it.
clone-free-deleted = The pull request deletes this file: there is nothing after it.
clone-free-renamed = The file was renamed. GitHub sends no changes for it, but its content may still differ: it leaves them out for binary files and in large pull requests.
clone-free-no-patch = GitHub sends no changes for this file: it is empty or binary, only its mode changed, or the file or the pull request is too large. If it is text, File after and File before show the whole of it.
clone-free-no-history = A file's history needs a clone
clone-free-file-not-listed = This file isn't among those the pull request changes now.
clone-free-no-files = No files are changed.
clone-free-more-files = Show more files ({ $count } left)
clone-free-files-left-out =
    { $count ->
        [one] GitHub doesn't list 1 more file of this pull request.
       *[other] GitHub doesn't list { $count } more files of this pull request.
    }
clone-free-threads =
    { $count ->
        [one] 1 discussion on this file
       *[other] { $count } discussions on this file
    }
clone-free-line = Line { $line }
clone-free-outdated = On an earlier version
clone-free-resolved = Resolved
clone-free-more-comments = It has more comments than are shown here.
clone-free-sign-in = GitHub's command line tool has no login for { $host }. Sign in with: gh auth login --hostname { $host }
clone-free-refused = GitHub refused the login: it expired or was revoked. Sign in again with gh auth login, or choose another account in the connection settings.
clone-free-forbidden = GitHub doesn't let this account read it: { $reason }
clone-free-not-found = GitHub has no such pull request or file, or this account can't see it.
clone-free-rate-limit = GitHub takes no more requests from this account for now. Try again in a while.
clone-free-rate-limit-until = GitHub takes no more requests from this account until { $time }.
clone-free-moved = The pull request changed since it was opened here.
clone-free-too-large = It is too large to be shown here: files are shown up to 2 MiB. See it in the browser, or check it out locally.
clone-free-stopped = Loading it was stopped.
clone-free-failed = Loading it failed: { $reason }
clone-free-no-reason = Loading it failed, and GitHub didn't say why.
clone-free-review = Review without cloning
clone-free-review-why = Opens the pull request here straight from GitHub, to read and review: nothing is cloned
clone-free-github-only = gitcraft doesn't know { $host } as GitHub, and only pull requests on GitHub can be reviewed without cloning. If it is GitHub Enterprise, run: git config --global gitcraft.{ $host }.forge github
clone-free-files-listed = of { $count } files in all
clone-free-other-account = The connection settings choose the GitHub account { $account } on { $on }, which can't be used on { $host }.
clone-free-sign-in-elsewhere = GitHub's command line tool has no login for { $host }, the host the link names. Only if you know it as your GitHub Enterprise server, sign in with: gh auth login --hostname { $host }
clone-free-file-left-out = GitHub doesn't list this file: it lists at most 3,000 of a pull request.
clone-free-threads-failed = Discussions on this file may be missing: the conversation couldn't be read in full.
clone-free-threads-loading = The discussions on this file are still being read.
clone-free-whole-file = On the whole file
clone-free-not-a-file = It is not a file: a folder, a submodule, or a link that leads nowhere.
clone-free-send-stopped = Sending it was stopped. Load the pull request again to see whether it arrived.
clone-free-not-current = The discussions couldn't be read again after what you sent. You can go on with a review here once they are.
