# The analyzer protocol

A repository can bring its own analyzers: linters, architecture rules, generators of review
notes. gitcraft runs them on the two commits a diff compares, uncommitted changes included
([as commits made for it](#uncommitted-changes)), and shows what they answer beside the lines (see [the repository's own analyzers](guide/diffs.md#the-repositorys-own-analyzers)).
An analyzer is any program that reads one JSON object on its standard input and writes one on
its standard output. This is version 1 of the protocol.

## Listing analyzers

`.gitcraft/analyzers.json`, at the top of the repository:

```json
{
  "analyzers": [
    { "name": "Style", "command": "python3 tools/style.py", "timeout": 60 }
  ]
}
```

| Field | |
| --- | --- |
| `name` | what gitcraft calls it: unique in the file, at most 80 bytes |
| `command` | the command, run by `sh` at the top of the repository |
| `timeout` | optional: the seconds it may run, 1 to 600 (60 when left out) |

The file is a plain file of at most 64 KiB with 1 to 16 analyzers. One with any other field, or
that breaks a rule above, is refused whole. So is a command with a character that is drawn as
nothing, or as a space without being one.

## Trust

Whoever can push to a repository can write this file, so it is a request to run programs, not
permission. gitcraft never runs an analyzer by itself. It runs one only when the user asks, and
only after the user has read the file and trusted it:

- The trust is for one repository folder and for the SHA-256 of the file's exact text. It is kept
  with gitcraft's own state, where the repository can't set it. Any change to the file, also by
  checking out another branch, needs a new trust. The file is read again right before each
  analyzer starts, and nothing runs when it isn't the one trusted.
- **The trust doesn't cover what the commands start.** `python3 tools/style.py` runs whatever
  `tools/style.py` holds at that moment, and gitcraft doesn't notice when that script changes.
- Analyzers aren't sandboxed. They run with the user's rights: they can read and write files and
  use the network.

## Running

- The command runs at the top of the repository's working tree, on the machine the repository is
  on (this one, WSL or an SSH host). git's own variables (`GIT_DIR`, `GIT_INDEX_FILE` and the
  like) aren't set, so `git` commands work as in a terminal.
- At most two analyzers of a repository's tab run at once, whatever they compare; one told to
  stop counts until it did. Each is a process of its own, and one that fails doesn't affect the
  others.
- When the timeout passes or the user cancels, gitcraft ends the process and those it started.
  On an SSH host it asks the host to; when the connection breaks meanwhile, it can't tell
  whether they ended.
- Exit with `0` after writing an answer. With any other exit code the answer isn't read, and the
  end of the standard error output is shown as the reason. Standard error is otherwise ignored,
  so progress can go there.
- An answer is taken only when the output, standard error included, is at most 8 MiB. An analyzer
  that writes more is ended, or its answer refused once it is done.

## Request

```json
{
  "protocol": "gitcraft-analyzer",
  "version": 1,
  "base": "4f0c…40 or 64 hex digits…",
  "head": "9a1e…40 or 64 hex digits…",
  "head_kind": "commit",
  "head_checked_out": true,
  "files": [
    { "path": "src/lib.rs", "old_path": null, "status": "modified", "binary": false },
    { "path": "src/new.rs", "old_path": "src/old.rs", "status": "renamed", "binary": false }
  ]
}
```

| Field | |
| --- | --- |
| `base` | the full id of the commit compared against; `null` for a root commit, where everything is new |
| `head` | the full id of the commit to analyze |
| `head_kind` | what `head` is: `commit`, or for [uncommitted changes](#uncommitted-changes) `staged` or `working_tree` |
| `head_checked_out` | whether HEAD is `head` when the analyzer is started. The working tree can still have uncommitted edits |
| `files` | the files that differ, renames followed: `status` is `added`, `modified`, `deleted`, `renamed` or `copied`; `path` is the name in `head` (in `base` for a deleted file); `old_path` is the name in `base` of a renamed or copied one |

An answer must be about `head`, not about whatever is checked out. Read the files with
`git show <head>:<path>` unless `head_checked_out` is true and edits don't matter. Ignore fields
you don't know: later gitcrafts may add some without a new version.

### Uncommitted changes

For a diff of uncommitted changes, gitcraft first makes commits of them, so an analyzer that
reads `head` with git needs nothing special:

| Diff | `base` | `head` | `head_kind` |
| --- | --- | --- | --- |
| Staged changes | the commit checked out (`null` before the first one) | what is staged | `staged` |
| Unstaged changes | what is staged; the commit checked out when nothing is | the files on disk | `working_tree` |
| A commit against the working tree | that commit | the files on disk | `working_tree` |

- The files on disk include new ones that git doesn't ignore, so `files` can list some that the
  diff doesn't.
- The commits are on no branch and nothing refers to them, so `git gc` removes them in time. The
  index, the files and the branches stay as they are. Their author is `Not Committed Yet`.
- `head_checked_out` is `false` for them. With `working_tree` the files on disk are `head`'s,
  unless they were edited since it was made. With `staged` they can differ.
- They are made only when the user runs analyzers, and after that when a diff of the same changes
  is read, to see whether they are still the ones analyzed. Once they aren't, the analyzers that
  still run on them are ended. One that writes files git doesn't ignore into the repository
  changes them itself, and its answer isn't shown.
- While there are conflicts, staged and unstaged changes can't be analyzed.

## Answer

```json
{
  "protocol": "gitcraft-analyzer",
  "version": 1,
  "base": "4f0c…",
  "head": "9a1e…",
  "status": "ok",
  "tool": { "name": "style", "version": "2.1" },
  "summaries": [
    { "title": "Style", "text": "2 files checked" }
  ],
  "annotations": [
    {
      "path": "src/lib.rs",
      "side": "new",
      "line": 12,
      "end_line": 14,
      "severity": "warning",
      "rule": "S101",
      "message": "This name shadows the module's.",
      "link": "https://example.com/rules/S101"
    }
  ]
}
```

| Field | |
| --- | --- |
| `protocol`, `version`, `base`, `head` | exactly as asked, `base` also when it is `null` |
| `status` | `ok`; `unsupported` when it can't analyze this comparison; `error` when it failed |
| `message` | optional: why, for `unsupported` and `error` |
| `tool` | optional: the program's `name` and, optionally, `version` |
| `summaries` | optional: at most 20, each a `title` and, optionally, a plain `text` |
| `annotations` | optional: at most 5000 |

`ok` without annotations means that nothing was found. Don't answer it when the analysis
couldn't be made.

An annotation has:

| Field | |
| --- | --- |
| `path` | the file, relative to the top of the repository, with `/` between names: as `head` has it, or as `base` has it with `side` `old` |
| `side` | optional: `new` (when left out) when the lines are `head`'s, `old` when they are `base`'s |
| `line` | the first line, counted from 1 |
| `end_line` | optional: the last line, `line` when left out |
| `severity` | `error`, `warning` or `info` |
| `rule` | optional: what was broken, in a word |
| `message` | what to say of it, in plain text |
| `link` | optional: an `https:` or `http:` address about it |

## How an answer is read

An answer is taken whole or not at all. It is refused, with the reason shown, when it isn't one
JSON object, is of another protocol or version, names other commits, lacks a field that isn't
optional, has a value out of place (a `path` that is absolute or has `..` in it, a `line` of 0,
an unknown `severity`) or goes over a limit. Fields gitcraft doesn't know are ignored.

Texts are shown as plain text, without control characters. A message is cut after 2000
characters, a summary's text after 8000, and names and titles after 200.

Annotations are sorted by path, side and line, and exact repeats are dropped, so the same answer
always shows the same way. One is marked on the first of its lines the diff shows; the rest are
listed.

## An example

```python
#!/usr/bin/env python3
"""Notes every line longer than 100 characters in the files a comparison changes."""
import json
import subprocess
import sys

asked = json.load(sys.stdin)
annotations = []
for file in asked["files"]:
    if file["status"] == "deleted" or file["binary"]:
        continue
    text = subprocess.run(
        ["git", "show", f"{asked['head']}:{file['path']}"],
        check=True, capture_output=True,
    ).stdout.decode("utf-8", "replace")
    for number, line in enumerate(text.split("\n"), 1):
        if len(line) > 100:
            annotations.append({
                "path": file["path"], "line": number, "severity": "info",
                "rule": "line-length", "message": f"{len(line)} characters long",
            })
json.dump({
    "protocol": asked["protocol"], "version": 1,
    "base": asked["base"], "head": asked["head"],
    "status": "ok", "annotations": annotations[:5000],
}, sys.stdout)
```
