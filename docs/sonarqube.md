# SonarQube Server and SonarQube Cloud

Issue [#203](https://github.com/JKamsker/gitcraft/issues/203): connection, quality gate,
new-code metrics, a findings list and findings in the diff. Gitcraft only **reads** results that
SonarQube already computed. It never runs a scanner, never uploads source code and never
changes anything on the server.

## Setup

1. **Profile → Connections → SonarQube.** Choose the edition:
   - **SonarQube Server** (self-hosted, including Community Build): enter the server URL,
     including any context path, e.g. `https://sonar.example.com` or
     `https://example.com/sonarqube`. HTTPS is required. Plain HTTP is accepted only for
     this computer (`http://localhost:9000`), so a token never crosses a network
     unencrypted.
   - **SonarQube Cloud**: choose the region (`sonarcloud.io`, `sonarqube.us`,
     `sonarqube.au`) and enter the **organization key**.
2. Paste a token and choose **Save token securely**. It goes to the OS credential store
   (service `gitcraft-analysis`) and is not saved in the profile. **Check connection**
   reads the server version and validates the token.
3. Open a repository. In its toolbar, click **Quality gate** and bind the repository to a
   project: the **project key** as SonarQube shows it, optional **branch names**
   (`local=sonar` pairs, e.g. `master=main`, for branches named differently on the server),
   and whether to use the **pull request's analysis** when the checked-out branch has an
   open pull request. Several repositories can be bound to the same project (a monorepo
   split, mirrors, worktrees). The binding is stored per repository on this computer.

## Token and permissions

Use a **user token** (*My Account → Security*). Gitcraft needs read access only:

| Need | Permission |
| --- | --- |
| Quality gate, branches, pull requests, analyses (`api/qualitygates/project_status`, `api/project_branches/list`, `api/project_pull_requests/list`, `api/project_analyses/search`) | **Browse** on the project (private projects) |
| "Pending" and "newest analysis failed" (`api/ce/component`) | Browse; servers that refuse it simply don't report these states |
| New-code metrics and findings (`api/measures/component`, `api/issues/search`) | **Browse** on the project |

Project analysis tokens and global analysis tokens are meant for scanners and are not
needed. A token without Browse gets *Access denied*; an unknown or invisible project gets
*Project not found*.

## What the badge says

The chip shows **Passed**, **Failed**, **Pending**, **Unavailable** or **Stale**. Its popup
shows the project, the analyzed branch or pull request, when it was analyzed, the analyzed
commit, the open commit, the failing conditions, when gitcraft last read it, and a link to
the dashboard.

**Passed is shown only when the server's analysis is proven to be of the open commit.**
Gitcraft reads the newest analysis of the branch (`api/project_analyses/search`, which
reports the analyzed `revision`) and then the gate *of that analysis*
(`project_status?analysisId=`), so the gate and the commit belong together. For a pull
request it uses the commit recorded in `api/project_pull_requests/list`. Then:

- the analysis is of another commit (you committed or pulled since, or Sonar analyzed the
  pull request's merge commit) → **Stale**, with both commits and what the server reported;
- the server records no commit for the analysis → **Stale**;
- the newest analysis attempt failed → **Stale**;
- an analysis is queued or running for that branch or pull request → **Pending**;
- the branch or pull request was never analyzed, has no quality gate, or the status is
  unknown → **Unavailable**. Another branch's result is never shown in its place;
- any error (unreachable, timeout, refused token, rate limited) → **Unavailable**, with the
  reason. Gitcraft keeps working normally without SonarQube.

Results are read in the background, never on the UI thread: when the tab shows, when the
branch, pull request or HEAD changes, every 5 minutes, and on **Refresh** (see
[Refresh, cancel and cached results](#refresh-cancel-and-cached-results)). While an analysis
stays pending, and after a failure, reads back off exponentially (30 s, 60 s, 120 s, … at
most 10 minutes). After a failure nothing is read before that time, nor before the
server's `Retry-After` (held to 1–60 minutes), even for another branch or commit; only
**Refresh** reads earlier. Offline mode and metered connections pause the background reads
(a **Refresh** still works on a metered connection). Each request times out after 15
seconds.

"The newest analysis attempt failed" relies on `api/ce/component`'s `current` task, which
is the project's single most recent finished task, not one per branch: if another branch
was analyzed after a failed attempt on yours, the failure is not seen. That reason is a
best-effort extra; the commit match above is what keeps an old result from passing.

## Refresh, cancel and cached results

**Refresh and Cancel.** While a read runs, **Refresh** is disabled and the popup adds **Cancel**.
Cancelling keeps the last answer, and nothing is read for the same branch and commit until the
next regular refresh (5 minutes) or a **Refresh**. A read is also stopped as soon as it is for
something else than what is checked out (another branch, pull request, commit or binding). A
request already sent can't be interrupted: it ends by its answer or its 15-second timeout, and
none follows it. The next read starts only then, so a tab never has two running. A rate limit
met by a stopped read still holds off the next one, also a **Refresh** clicked before it was
known. While a failure's wait holds off reads of a branch without a result, its badge says
**Unavailable** and why.

**Switching branches.** A tab keeps the last good results of 8 branches or pull requests, and
shows them at once when you switch back, compared with HEAD as always. They are read again
when they are older than 5 minutes. After any failed read they are only the *last known* results
(see below), since a server that fails for one branch confirms nothing about the others.

**Findings are reused.** Every read asks for the quality gate and which analysis is the newest.
If that is the same analysis (key, date and commit) whose findings were read less than 30
minutes ago, the metrics and findings are not read again, which saves up to about 20 of the about 28
requests. The popup then says when they were read. An issue resolved in SonarQube without a new
analysis can therefore stay listed until the first read after those 30 minutes, about 35
minutes while reads run regularly: **Refresh** always reads everything.

**Across restarts.** The last results are saved on this computer, in the folder `analysis` of
gitcraft's data folder (the portable one in portable mode), one file per profile's connection,
project and branch or pull request.

- A saved result is **never** the badge. Until the server has answered, and after a failed
  read, the badge says *checking…* or **Unavailable**, and the popup adds the *last known
  result* with its commit and when it was read. Its findings are not shown, in the popup or in
  a diff, until the server reports the same analysis again.
- At most 64 results are kept, each for 30 days after it was last read and at most 4 MB;
  older ones are deleted when a repository is opened. Damaged files and files of another version are ignored.
- They hold what the popup shows: gate, metrics, and the findings' messages, rules, paths and
  links. Never the token, and no source files. On Linux and macOS only your user can read them
  (where the disk keeps permissions: a FAT stick doesn't). On Windows the folder decides, so
  others can read them if they can read the folder a portable gitcraft runs from.
- All results of a project are deleted when the server refuses access (no or a refused token, no
  Browse permission, project not found, another organization). Those of the profile in use are
  also deleted when you remove the binding or bind another project.
- Saving or forgetting a token, and deleting a profile, deletes **all** saved results, and open
  tabs read again: the next token may be another account's.

## New code: metrics and findings

When the badge says **Passed** or **Failed** (that is, the analysis is proven to be of the
open commit), the popup also shows that analysis's **New code** block:

- **Metrics**: reliability, security and maintainability issues, security hotspots, coverage,
  duplicated lines and lines of the new code, then the overall coverage and duplicated lines
  of the same branch or pull request for comparison. A metric the server does not report
  says *not available*; it is never shown as zero.
- **Findings**: the unresolved issues of the new code (for a pull request: all of its
  issues), most severe first, then by file and line. Filter by a minimum severity and by
  software quality. Hover a finding for its rule and status; click it to open its file at
  its line in gitcraft (see [Findings in a diff](#findings-in-a-diff)), right-click it to
  open it in SonarQube. At most 1,000 findings are listed; the count says how many the server
  has. When it has more, gitcraft asks for them severity by severity, so the ones left out are
  the least severe.

The block is **hidden** whenever the gate is not of the open commit: a **Stale** badge says
so instead of showing another commit's findings, and new-code results are not even read for
such an analysis. They are hidden as well when a newer analysis landed while they were read:
gitcraft reads the analysis identity again afterwards (the newest analysis of the branch, or
the pull request's commit and date) and drops results that no longer belong to the analysis
the gate was read for. Findings the server labels with another branch or pull request make
the whole list untrusted. A branch or pull request the server does not know reads nothing.

Severities and types are normalized across the two SonarQube issue models:

| Legacy (`severity`, `type`) | Shown as |
| --- | --- |
| `BLOCKER` / `CRITICAL` / `MAJOR` / `MINOR` / `INFO` | Blocker / High / Medium / Low / Info |
| `BUG` / `VULNERABILITY` / `CODE_SMELL` | Reliability / Security / Maintainability |

The newer model (`impacts`: software quality and severity, Server 10.2+ and Cloud) maps
directly; when a server sends both, the impacts win, and a finding with several impacts is
listed under its most severe one and matches the filter of every quality it affects. The
metrics likewise prefer the software-quality counts (`new_software_quality_*_issues`,
Server 10.8+ and Cloud) over `new_bugs`, `new_vulnerabilities` and `new_code_smells`.

Version differences handled:

| | Server before 9.4 | Server 9.4–10.1 | Server 10.2+ | Cloud |
| --- | --- | --- | --- | --- |
| Project parameter of `api/issues/search` | `componentKeys` | `componentKeys` | `components` | `componentKeys` |
| New-code filter | `sinceLeakPeriod` | `inNewCodePeriod` | `inNewCodePeriod` | `sinceLeakPeriod` |

`api/measures/component` answers 404 for a metric key the server does not know; gitcraft
then asks again without the software-quality counts, then without security hotspots (8.2+).
New-code values are read from `period.value` (8.1+) or `periods[0].value`.

## Server and Cloud differences

| | SonarQube Server | SonarQube Cloud |
| --- | --- | --- |
| Address | your server URL (context path allowed) | regional host |
| Organization | none | required; gitcraft checks the project belongs to it (`api/components/show`), since Cloud project keys are global |
| Authentication | `Authorization: Bearer` from 10.0; token as Basic login with empty password before 10.0 (chosen from `api/server/version`) | `Authorization: Bearer` |
| Oldest supported | 7.7 (branch and PR parameters of `project_status`) | always current |
| Branches / pull requests | Developer edition and above; Community Build analyzes the main branch only (pull requests show *not supported by this edition*). With the third-party community branch plugin, branches work, but its pull requests name no commit, so they are always **Stale** | all plans |
| Rate limits | rare | HTTP 429: gitcraft waits as long as `Retry-After` says (at least a minute) |

## Security

- The token is only in the OS credential store and in the request closure of one refresh. It
  is not in the [saved results](#refresh-cancel-and-cached-results).
  Errors are fixed sentences: no server text, URL or token reaches the UI or logs.
- Exported profile settings contain the address, organization and a credential reference,
  never the token. Re-enter the token on another computer.
- A saved token is stored for one address and organization. To switch servers, choose
  **Forget token** first: editing the address leaves the old entry in the credential store
  (gitcraft does not delete it while you type, since a corrected typo would lose the token).
- HTTPS requests to another machine use gitcraft's proxy selection (`HTTPS_PROXY`,
  `NO_PROXY`, …). Requests to this computer (`localhost`, loopback addresses) and plain
  HTTP never go through a proxy, which would see the token unencrypted and resolve
  `localhost` to itself. Certificates come from the system's store, so a company CA
  trusted by the OS is trusted here. Redirects are
  refused so that the token cannot be replayed to another host: configure the server's
  final address.
- Only `GET` requests of the endpoints above are sent. A refresh with new-code results makes
  usually at most about 28 requests (most of them issue pages for a large backlog).
- Finding messages are shown as plain text (control characters removed, 500 characters at
  most). A finding's link is built from the configured address, the project key and the
  URL-encoded issue key; no URL the server sends is opened.

## API references

- SonarQube Server Web API: <https://docs.sonarsource.com/sonarqube-server/latest/extension-guide/web-api/>
  (the per-version reference is in each server's *Help → Web API*, `api/webservices/list`).
- SonarQube Server 9.9 (Basic token authentication): <https://docs.sonarsource.com/sonarqube/9.9/extension-guide/web-api/>
- SonarQube Cloud Web API: <https://docs.sonarsource.com/sonarqube-cloud/advanced-setup/web-api/>
  (per-endpoint reference at <https://sonarcloud.io/web_api>).

## Findings in a diff

Turn on **SonarQube findings in diffs** (Settings › Git › Diffs, or *SonarQube findings in
diffs: show or hide* in the command palette; off by default) to see the findings of the
**New code** block in the diff gutter:

- **Marks.** A diamond between the `+`/`−` column and the text of each line a finding is on,
  coloured by the most severe finding there: red for Blocker and High, orange for Medium,
  grey for Low, Info and unknown. Hover it for every finding on the line (severity and type,
  message, rule and link); click it to open the most severe in SonarQube.
- **The line over the diff** names the analysis (`SonarQube findings of <commit>: n marked`).
  Under it, *n findings of this file have no mark* unfolds the file's findings that have no
  line shown, each with why (about the whole file, its line isn't shown in this diff, the
  change deletes its file, its file is binary, …). Click one to open its file at its line.
- **Stale guard.** Marks are shown only when the gate's analysis is verified to be of the
  commit checked out (the rule that allows *Passed*, and the reads were consistent) **and**
  that commit is one of the two the diff compares. Otherwise the line over the diff says why
  in orange and the diff shows no marks: *the analysis is not of the commit checked out* (a
  moved HEAD hides them at once), *a newer analysis landed while they were read*, *this diff
  doesn't compare that commit*, or *this diff compares no commit* (unstaged changes compare
  the index with the working tree).
- **Which diffs.** A commit's diff (against its first parent), a range or pull request diff
  (`base..head`, or a commit against the working tree) and staged changes (HEAD against the
  index). Not a conflict, nor what a merge resolved.
- **Lines.** Findings are placed on any line of the changed file and marked where the diff
  shows that line: an added or removed line, or an unchanged line shown as context. A line
  folded away, or a changed line the diff doesn't show as changed (whitespace changes
  hidden), is listed instead.
- **Copies.** The changes are read with rename detection (`git diff -M`), like the diff
  itself, and **without** copy detection (`-C`). Without it a copy reads as an added file,
  so its findings are placed exactly as with `-C` (every line of an added file is changed),
  and a finding of the source is never moved onto the copy either way; `-C` would only make
  git compare every changed file with the others for nothing.

**From the popup.** Click a finding in the New code list to open its file at its line, as it
is at the analyzed commit (the file's blame, scrolled to the line and marking it); a finding
without a line opens the whole file. Right-click a finding to open it in SonarQube; a
finding about the project opens there on a click too.

### How findings are placed

`analysis::positions::place` decides where each finding goes:

- **Which side.** The analysis must be of one of the two commits the diff compares. Both
  must be full object ids, compared ignoring letter case. If the analysis is of neither, or
  either side has no commit to compare, no finding is placed.
  - **New side** (the head of a pull request, or the commit shown): the finding's path and
    line are used as they are.
  - **Old side** (the base, or `HEAD` while the working tree has changes): the path follows a
    rename to the file's new name. A line the change removed stays on the old side. An
    unchanged line moves by the lines the hunks above it added and removed.
- **Copies.** A copy is not where its source went: findings of the source stay with the
  source file.
- **Paths.** The path SonarQube reports is matched exactly first. If that fails, gitcraft
  removes a leftover `project:` prefix of the bound project, turns `\` into `/`, and drops
  a leading `./` or `/`, then matches again. Opening a finding's file uses the same
  normalization.
- **Lines.** Only lines the change added or removed get findings, or, as the diff gutter
  asks, any line of a changed file. A finding without a line goes on its file.
- **Unplaced findings.** Every finding that cannot be shown is listed with its reason:
  - the analysis's commit is unknown, or is neither side of the diff;
  - the finding belongs to the project, not to a file;
  - the change does not touch its file;
  - the change deletes its file;
  - its file is binary;
  - its line is not a changed line.

Not handled: a SonarQube project whose base directory is a subfolder of the repository
(`sonar.projectBaseDir`), and legacy multi-module component keys (`project:module:path`).
Their findings are listed as not in the diff, and opening one may not find its file.

## Large pull requests

At most 1,000 findings are read, in pages of 100. They are shared between the answer, the cache
and the views instead of copied, the popup lays out only the rows in view, and placing them in
a diff takes time in proportion to the findings plus the changed files. Tests in
`src/repo/quality_gate/performance_tests.rs` cover placing in a change of 20,000 files, a saved
report of the longest messages, and the popup's list.

## Live tests

`ci/sonar-server.sh` starts a throwaway SonarQube in Docker, has the real scanner analyze small
projects on it and writes what `src/analysis/sonar/live_tests.rs` needs (Linux, about two
minutes):

```sh
ci/sonar-server.sh 9000 sonar.env    # SONAR_IMAGE=sonarqube:9.9-community for an older one
set -a; . ./sonar.env; set +a
cargo test sonar::live -- --ignored
docker rm -f -v gitcraft-sonar-9000
```

They cover the gate, metrics and findings of an analyzed commit, more than 1,000 findings, a
queued and a refused analysis, a wrong token, a user without Browse, and unknown projects,
branches and pull requests. They passed on Community Build 26.12 and on 9.9.8 on 2027-01-01. CI
doesn't run them.

## Not verified yet

Pull requests and branches of the commercial Server editions, and SonarQube Cloud, were checked
against the published Web API documentation and a mocked server only. They still need a check
against a private SonarQube Cloud project.
