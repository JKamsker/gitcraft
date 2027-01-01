# SonarQube Server / Cloud: connection, repository binding and quality gate (issue #203).
analysis-error-not-configured = No SonarQube connection is set up in Profile → Connections.
analysis-error-invalid-connection = The SonarQube connection settings are not valid.
analysis-error-missing-token = No SonarQube token is saved on this computer. Save one in Profile → Connections.
analysis-error-offline = Network work is paused (offline or metered connection).
analysis-error-cancelled = The SonarQube request was cancelled.
analysis-error-unauthorized = SonarQube refused the token. Check that it is valid and not expired.
analysis-error-forbidden = The token lacks the Browse permission on this project.
analysis-error-project-not-found = SonarQube has no such project, or the token cannot see it.
analysis-error-wrong-organization = The project belongs to another SonarQube Cloud organization than the configured one.
analysis-error-binding-mismatch = This repository was bound for another SonarQube connection. Save the binding again.
analysis-error-rate-limited = SonarQube is rate limiting requests. Gitcraft will retry later.
analysis-error-rate-limited-retry = SonarQube is rate limiting requests. Gitcraft will retry in { $seconds } seconds.
analysis-error-unsupported-version = SonarQube { $version } is too old: branch and pull request quality gates need 7.7 or newer.
analysis-error-pull-requests-unsupported = This SonarQube edition does not analyze pull requests. Turn off pull request analysis in the binding.
analysis-error-http = SonarQube answered with HTTP { $status }.
analysis-error-redirected = SonarQube redirected the request. Gitcraft does not follow redirects with a token: use the server's final address.
analysis-error-timeout = SonarQube did not answer in time.
analysis-error-unreachable = SonarQube could not be reached. Check the address, proxy and certificates.
analysis-error-malformed = SonarQube returned an answer gitcraft does not understand.
analysis-error-busy = The background queue is busy. Try again shortly.
analysis-connection-control-characters = The SonarQube settings cannot contain control characters.
analysis-connection-origin = Use an HTTPS address without user name, query or fragment (plain HTTP only for this computer).
analysis-connection-server-organization = Organizations apply to SonarQube Cloud only.
analysis-connection-cloud-origin = Choose a SonarQube Cloud region.
analysis-connection-organization = Enter the SonarQube Cloud organization key (letters, digits, - and _).
analysis-connection-intro = SonarQube: read-only quality gate status. Gitcraft never uploads source code.
analysis-connection-server-url = Server URL
analysis-connection-region = Region
analysis-connection-organization-label = Organization
analysis-edition-server = SonarQube Server
analysis-edition-cloud = SonarQube Cloud
analysis-connection-check = Check connection
analysis-connection-working = Working…
analysis-connection-ok = Connected to SonarQube { $version }.
analysis-connection-policy = Use a user token with Browse permission on the projects. Setup export includes the address and a reference, never the token. Requests go only to this address, refuse redirects and use the system's certificates and proxy settings. Bind a repository from the quality gate in its toolbar.
analysis-token-hint = Token — saved only in this computer's credential store
analysis-token-save = Save token securely
analysis-token-forget = Forget token
analysis-token-saved = Token saved in the credential store.
analysis-token-forgotten = Token removed from the credential store.
analysis-token-required = Enter a valid SonarQube address and token first.
analysis-token-portable = Credential storage is disabled in portable mode.
analysis-token-store-failed = The token could not be saved in the credential store.
analysis-token-forget-failed = The token could not be removed from the credential store.
analysis-gate-chip = Quality gate: { $state }
analysis-gate-unbound = not set up
analysis-gate-checking = checking…
analysis-gate-passed = Passed
analysis-gate-failed = Failed
analysis-gate-pending = Pending
analysis-gate-unavailable = Unavailable
analysis-gate-stale = Stale
analysis-gate-detail-unbound = Bind this repository to a SonarQube project to see its quality gate.
analysis-gate-detail-no-connection = Set up SonarQube in Profile → Connections first.
analysis-gate-detail-no-target = HEAD is not on a branch, so there is no analysis to match.
analysis-gate-detail-pending = SonarQube is still analyzing this branch or pull request.
analysis-gate-detail-not-analyzed = SonarQube has no analysis of this branch or pull request yet.
analysis-gate-detail-no-gate = No quality gate is associated with this analysis.
analysis-gate-detail-unrecognized = SonarQube reported a quality gate status gitcraft does not recognize.
analysis-stale-revision-unknown = The analysis records no commit, so it cannot be matched to the open commit.
analysis-stale-head-unknown = The open commit is not known yet.
analysis-stale-task-failed = The newest analysis attempt failed; the result is from an earlier analysis.
analysis-stale-mismatch = The analysis is of commit { $analyzed }, but { $open } is open.
analysis-stale-reported = { $reason } SonarQube reported: { $reported }.
analysis-gate-open-dashboard = Open in SonarQube
analysis-gate-refresh = Refresh
analysis-gate-cancel = Cancel
analysis-gate-reading = Reading from SonarQube…
analysis-gate-last-known = Last known result, not confirmed now: { $reported } at commit { $commit } (read: { $when }).
analysis-gate-target-branch = branch { $name }
analysis-gate-target-pr = pull request { $key }
analysis-gate-project = Project { $project }, { $target }
analysis-gate-revision-unknown = unknown commit
analysis-gate-analysis = Analyzed { $date } at commit { $revision }
analysis-gate-open-commit = Open commit: { $commit }
analysis-gate-refreshed = { $minutes ->
    [0] Refreshed just now
    [one] Refreshed one minute ago
   *[other] Refreshed { $minutes } minutes ago
    }
analysis-binding-title = SonarQube project for this repository
analysis-binding-project = Project key
analysis-binding-branches = Branch names (optional)
analysis-binding-pull-requests = Use the pull request's analysis when the branch has an open pull request
analysis-binding-save = Save binding
analysis-binding-remove = Remove binding
analysis-binding-project-invalid = Enter the project key as SonarQube shows it (letters, digits, - _ . :).
analysis-binding-branches-invalid = Write branch names as local=sonar, separated by commas.
# New-code metrics and findings (issue #203, slice 2).
analysis-new-code-title = New code
analysis-new-code-stale = New-code metrics and findings are hidden: the analysis is not of the open commit.
analysis-new-code-changed = A newer analysis landed while its findings were read. Refresh to read them again.
analysis-metric-new-reliability = Reliability issues
analysis-metric-new-security = Security issues
analysis-metric-new-maintainability = Maintainability issues
analysis-metric-new-hotspots = Security hotspots
analysis-metric-new-coverage = Coverage
analysis-metric-new-duplications = Duplicated lines
analysis-metric-new-lines = Lines
analysis-metric-overall = Overall code
analysis-metric-coverage = Coverage
analysis-metric-duplications = Duplicated lines
analysis-metric-missing = not available
analysis-metric-count = { NUMBER($value, maximumFractionDigits: 0) }
analysis-metric-percent = { NUMBER($value, minimumFractionDigits: 1, maximumFractionDigits: 1) }%
analysis-severity-blocker = Blocker
analysis-severity-high = High
analysis-severity-medium = Medium
analysis-severity-low = Low
analysis-severity-info = Info
analysis-severity-unknown = Unknown
analysis-quality-reliability = Reliability
analysis-quality-security = Security
analysis-quality-maintainability = Maintainability
analysis-filter-severity = At least:
analysis-filter-quality = Quality:
analysis-filter-all = All
analysis-findings-none = No unresolved findings in the new code.
analysis-findings-count = { $shown } of { $total } unresolved findings in the new code
analysis-findings-capped = Only the { $listed } most severe are listed. Open SonarQube for the rest.
analysis-findings-read = Metrics and findings read: { $when }. Refresh reads them again.
analysis-finding-project = project
analysis-finding-row = { $severity } · { $quality } · { $place } — { $message }
analysis-finding-hover = { $message }
    { $place } · { $rule } · { $status }
    Click to open the file at this line, as it is at the analyzed commit. Right-click to open the finding in SonarQube.
analysis-finding-hover-project = { $message }
    { $place } · { $rule } · { $status }
    Click to open the finding in SonarQube.
# Findings in the diff's gutter (issue #203, slice 3).
diff-findings-toggle = SonarQube findings in diffs: show or hide
diff-findings-setting-label = SonarQube findings in diffs
diff-findings-setting = Mark changed lines that have SonarQube findings
diff-findings-setting-tip = Shows the new-code findings of the quality gate's analysis on the lines a diff shows. They are shown only when that analysis is of the commit checked out and of one of the two commits the diff compares. Bind the repository to a SonarQube project in the quality-gate chip first.
diff-findings-mark = { $count ->
    [one] SonarQube finding, { $severity }
   *[other] { $count } SonarQube findings, the most severe { $severity }
}
diff-findings-mark-tip = Click to open the most severe in SonarQube.
diff-findings-note = { $severity } · { $quality } — { $message }
    { $rule } · { $link }
diff-findings-checking = Reading the SonarQube quality gate…
diff-findings-checking-again = Placing the SonarQube findings again…
diff-findings-unavailable = No SonarQube findings to show: no project is bound, no connection is set up, or the analysis has none for this commit.
diff-findings-failed = SonarQube findings couldn't be read: { $reason }
diff-findings-error = SonarQube findings couldn't be placed in this diff (hover for why)
diff-findings-stale-gate = SonarQube findings hidden: the analysis is not of the commit checked out
diff-findings-stale-changed = SonarQube findings hidden: a newer analysis landed while they were read
diff-findings-stale-other = SonarQube findings of { $sha } hidden: this diff doesn't compare that commit
diff-findings-stale-commit = SonarQube findings hidden: this diff compares no commit (the index with the working tree)
diff-findings-stale-tip = Findings are shown only for an analysis proven to be of the commit checked out, on a diff that compares that commit: as its new side (the commit shown, a pull request's head) or its old side (the base, staged or uncommitted changes).
diff-findings-current = SonarQube findings of { $sha }: { $marked } marked on the lines shown
diff-findings-none = SonarQube: no findings in this file's new code ({ $sha })
diff-findings-legend = Red: blocker or high. Orange: medium. Grey: low, info or unknown. Hover a mark for its findings; click it to open the most severe in SonarQube.
diff-findings-listed = { $count ->
    [one] One finding of this file has no mark
   *[other] { $count } findings of this file have no mark
}
diff-findings-row = { $severity } · { $place } — { $message } ({ $why })
diff-findings-row-tip = { $details }
    Click to open the file at this line, as it is at { $sha }.
diff-findings-why-whole-file = about the whole file
diff-findings-why-hidden = its line isn't shown as changed in this diff
diff-findings-why-project = about the project
diff-findings-why-not-in-diff = its file isn't changed here
diff-findings-why-deleted = the change deletes its file
diff-findings-why-binary = its file is binary
diff-findings-why-outside = its line isn't shown in this diff
diff-findings-why-revision = the analysis isn't of this diff
