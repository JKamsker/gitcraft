# Reviewing without a clone

A GitHub pull request can be read and reviewed before, or without, cloning its repository. Paste its link into
the start page's field or the palette (Ctrl+P), or open it from the browser as a
[`gitcraft://` link](command-line.md#links-from-the-browser-gitcraft):

- With no clone of the repository among the open tabs and the recent repositories, the pull
  request opens in a tab of its own, read straight from GitHub.
- _Review without cloning_, under the field and in the palette (Ctrl+Enter there), does so even when
  you have a clone.

The tab shows the description, checks, comments, reviews, discussions on lines and commits. On the
right are the changed files, 50 at a time (_Show more files_; GitHub lists at most 3,000). Click
one for its changes, and switch to _File after_ or _File before_ for the whole of it. A file is only
read from GitHub when you look at it. Above it are the discussions on the file: a line's number goes
to it. GitHub sends no changes of binary files, of very large ones, and of many others once a pull request
is very large; the page says so. The whole of a text file can still be shown (up to 2 MiB); of a
binary one, its size. In a whole file, lines are picked and copied as in a repository's tab; search
(Ctrl+F) is not there. F5 loads the pull request again.

## Commenting and reviewing

- **A comment on the pull request:** under the conversation, _Add a comment_.
- **A comment on a line:** in a file's _Changes_, click the line's numbers. _Comment now_ sends it
  at once; _Add to review_ keeps it in a pending review that only you see until you send it.
  _Suggest a change_ starts from the line as it is.
- **A discussion:** its line (_Line 12_ above the file, or the circle in the line's numbers) opens
  it under the changes, to reply to or to resolve.
- **The review** is under the list of files: what you write there, the comments waiting, and
  _Comment_, _Approve_ and _Request changes_. A review you started on GitHub is the same one.
- _Comment now_, and a review without waiting comments, go out on the commit shown, also when there
  are newer ones by then. A pending review stays on the commit it was started on. A line you had
  picked is let go of once a new version is loaded, as its number may be another line's; the text
  stays.
- Text you haven't sent is kept on this computer, also when you close the tab or gitcraft, and is
  back when you open the pull request again (by the same address, if the repository was renamed).
  Closing the tab doesn't stop what is being sent. If gitcraft itself is closed meanwhile, the text
  comes back too: look whether it arrived.

It uses the login of the [GitHub CLI](https://cli.github.com) (`gh auth login`), or the account
chosen in the connection settings. Apart from unsent text, nothing is written to disk, and no Git
folder is made.

- **Check out locally…** is for editing, running and merging it. It opens the pull request in
  the clone you have, else the clone dialog (HTTPS or SSH) and then the pull request in the new
  clone. The branch is only switched to when you check it out there.
- **Not signed in, refused, not found, or another account chosen:** the page says which, with the way
  to the connection settings.
- **Too many requests:** if GitHub says from what time on it takes more, so does the page, and
  nothing is read until then. What was read stays; the conversation counts against another limit than the files, so one can
  still load when the other can't.
- **Pushed to, or proposed to another branch, meanwhile:** files and comments of two versions are
  never mixed. The page says so the next time it reads the list or the conversation; _Load again_ brings the new one.

## Limits

- GitHub only: github.com, and GitHub Enterprise hosts that `gh` is signed in to and whose name
  contains `github`. For another name, run `git config --global gitcraft.<host>.forge github`. A link
  to another forge offers to clone the repository, as before.
- GitHub's list doesn't say when a file's mode changed. For a symbolic link, _File after_ and _File
  before_ show the file it leads to; its _Changes_ show where that is.
- Merging, applying a suggested change and dismissing a review need the pull request checked out
  here, or the browser. So do answers to a discussion on a whole file or on an earlier version.
- The tab isn't opened again when gitcraft starts, and goes when the profile is switched.
