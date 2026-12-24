# Test coverage in the diff's gutter (#173 item 8).

diff-coverage-toggle = Test coverage in diffs: show or hide
diff-coverage-show = Show the test coverage of the changed lines
diff-coverage-hide = Hide the test coverage of the changed lines
diff-coverage-mark-covered = { $hits ->
    [one] Covered: ran { $hits } time
   *[other] Covered: ran { $hits } times
}
diff-coverage-mark-uncovered = Not covered: no test ran this line
diff-coverage-mark-unknown = Coverage unknown: no current evidence for this line
diff-coverage-error = The coverage report couldn't be read (hover for why)
diff-coverage-current = Test coverage from { $report } at { $sha }
diff-coverage-legend = Green: covered. Red: not covered. Hollow: unknown, the report has no current evidence for the line. Changed lines without a mark aren't executable.
diff-coverage-stale-other = Coverage from { $sha }, stale: not applied to this revision
diff-coverage-stale-edited = Coverage of HEAD ({ $sha }), stale: files changed after it was measured
diff-coverage-undetermined = Coverage of HEAD ({ $sha }): can't tell whether it includes the uncommitted edits, not applied
diff-coverage-stale-index = Coverage of the working tree: the staged version of this file differs from it, not applied
diff-coverage-no-revision = Coverage revision unknown: no { $report }.sha records the commit tested, not applied
diff-coverage-stale-tip = { $report } can't be shown to be of { $sha }, the revision shown, so every changed line is marked unknown. After a coverage run, write the full id of the commit tested into { $report }.sha.
diff-coverage-current-staged = Test coverage from { $report } at the staged tree { $sha }
diff-coverage-stale-restaged = Coverage of the staged tree { $sha }, stale: it isn't what is staged now, not applied
diff-coverage-staged-only = Coverage of a staged snapshot (tree { $sha }), not applied to this revision
diff-coverage-staged-tip = { $report }.sha records the staged tree { $sha }: its marks apply only to staged changes, and only while the index holds exactly that tree. Run Test staged changes again to measure what is staged now.
diff-coverage-setting-label = Test coverage in diffs
diff-coverage-setting = Mark changed lines covered, uncovered or unknown
diff-coverage-setting-tip = Reads the coverage report in the usual places (lcov.info, coverage/lcov.info, coverage.xml, cobertura.xml, *.lcov). Its marks are applied only when a .sha file beside it records the revision the diff shows (for staged changes, a line tree <id> naming the staged tree); otherwise the lines show unknown and the diff says why.
diff-coverage-checking = Checking the test coverage report again…
diff-coverage-checking-tip = The marks show unknown until the report is checked against the revision shown.
diff-coverage-none = No test coverage report for this commit
diff-coverage-merge-run = Coverage from { $report }, which tested the pull request merged into its base: not applied to { $sha }
diff-coverage-ci-tip = { $report } can't be shown to be of { $sha }, the revision shown, so every changed line is marked unknown. Have CI write the full id of the commit it tested into a .sha file named like the report (lcov.info.sha) and upload both.
diff-coverage-import = Get it from CI
diff-coverage-import-again = Try again
diff-coverage-import-tip = Downloads the coverage artifact of this commit's CI runs (named coverage, lcov or cobertura, or as set in git config gitcraft.coverageArtifact) and keeps it in gitcraft's data folder.
diff-coverage-import-choose = Choose the artifact
diff-coverage-import-choose-tip = Use this artifact, and once it gave a report of the commit, use it for this repository from now on (git config gitcraft.coverageArtifact)
diff-coverage-importing = Getting the coverage report from CI…
diff-coverage-import-no-runs = CI has no run of this commit.
diff-coverage-import-running = CI is still running and hasn't uploaded a coverage report yet.
diff-coverage-import-nothing = The CI runs of this commit uploaded no artifacts.
diff-coverage-import-no-artifact = None of this commit's CI artifacts is the coverage report's.
diff-coverage-import-expired = The artifact { $artifact } has expired and can't be downloaded any more.
diff-coverage-import-too-big = The artifact { $artifact } is too big to download here.
diff-coverage-import-unproven = Nothing shows the report in the artifact “{ $artifact }” to be of this commit. Another artifact may have one.
diff-coverage-import-no-report = The artifact { $artifact } has no lcov or Cobertura report of this commit's files in it.
diff-coverage-import-failed = The coverage report couldn't be got from CI: { $error }
