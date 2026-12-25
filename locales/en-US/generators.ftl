# Generated files checked against the staged snapshot (#173 item 11).

generators-title = Generated files
generators-open = Check generated files…
generators-open-tip = Run this repository's generators on the staged files and compare what they write with what is staged
generators-palette-hint = generators codegen openapi protobuf stale staged outputs
generators-intro = Generators run in a disposable snapshot of the staged files. Your files and index stay as they are until you stage a result.
generators-none = No generators are staged. Describe them in { $file } and stage that file, for example:
generators-read-again = Read again
generators-ask = These commands come from { $file } as it is staged. Whoever wrote it decides what they do. Allow them only if you trust them: they run as you, with access to everything you can reach.
generators-ask-limits = Your consent is kept in your settings, for exactly this text and the files covered. You are asked again when any of it changes. Other code these commands run, such as packages or what a build file includes, is not covered.
generators-covered = Also covered:
generators-more = and { $count } more
generators-open-files = Not covered, though the commands name them. They may change without you being asked again, so check that the commands don't run any of it:
generators-allow = Allow and run
generators-refuse = Don't allow
generators-allowed = { $count ->
        [one] { $count } generator, allowed by you
       *[other] { $count } generators, allowed by you
    }
generators-withdraw = Withdraw consent
generators-withdraw-tip = Its generators don't run until you allow them again
generators-pinned = Needs version { $version }
generators-outputs = Writes: { $paths }
generators-run = Run generators
generators-running = Running the generators on the staged snapshot…
generators-stop = Stop
generators-cancelled = Stopped. Nothing was compared.
generators-stale-result = The staged files or the environment changed since this run, for example because you staged generated files. Run the generators again to stage more.
generators-up-to-date = Up to date
generators-stale = { $count ->
        [one] Stale: { $count } file differs from what is staged
       *[other] Stale: { $count } files differ from what is staged
    }
generators-left-alone = Not certain: nothing differs, but it didn't write { $count ->
        [one] { $count } staged file
       *[other] { $count } staged files
    } ({ $files })
generators-missing-tool = Tool missing, so nothing was compared. Install it, then run again.
generators-wrong-version = Needs version { $expected }, but found “{ $found }”. Nothing was compared.
generators-failed = Failed (exit { $code }), so nothing was compared.
generators-left-behind = Not run: what “{ $name }” left behind could not be cleaned up ({ $error })
generators-tampered = Not run: an earlier command changed { $path }, which your consent covers only as it is staged. Stage the change if it is right, then run again.
generators-no-output = It wrote nothing at { $paths }, or only ignored files, and nothing is staged there. Check its outputs.
generators-output = Output (last 200 lines)
generators-diff = Diff, staged → generated
generators-diff-large = The file is too large to show its diff.
generators-diff-folder = This is a folder on one side, so there is no diff to show.
generators-files = { $count ->
        [one] { $count } file
       *[other] { $count } files
    }
generators-stage = { $count ->
        [one] Stage { $count } selected file
       *[other] Stage { $count } selected files
    }
generators-stage-tip = Puts the generated contents in the index. Files in your working folder stay as they are.
generators-announced = { $path } is in the index without its contents (git add -N). Stage it or take it out of the index, then run the generators again.
generators-in-the-way = { $added } can't be staged while { $path } is: a name is either a file or a folder. Pick the removal of { $path } too, or take it out of the index and run the generators again.
generators-pick-all = Pick all
generators-pick-none = Pick none
generators-operation-stage = Take { $count ->
        [one] { $count } generated file
       *[other] { $count } generated files
    } into the index
generators-not-allowed = The staged generators are not the ones you allowed. Nothing was run.
generators-not-a-file = .gitcraft/generators.json must be a regular file.
generators-unreadable = .gitcraft/generators.json can't be read: { $error }
generators-empty = .gitcraft/generators.json lists no generators.
generators-too-many = .gitcraft/generators.json lists more than 50 generators, or more than 500 outputs and scripts.
generators-invalid = .gitcraft/generators.json, “{ $name }”: { $problem }
generators-incomplete = it needs a name, a command and at least one output; a tool needs both check and version{ $what }
generators-too-long = its command or its outputs are longer than 12 KiB{ $what }
generators-hidden = it contains characters that are invisible, unusual spaces or change the order of the text: { $what }
generators-path = “{ $what }” is not a path inside the repository (write it with “/”, relative to its root)
generators-overlap = its outputs overlap “{ $what }”, which is already listed as an output
generators-below-file = its outputs are inside “{ $what }”, which is staged as a file
generators-script-missing = the script “{ $what }” is not staged
generators-nested = A generator made { $path } a Git repository of its own, which can't be compared.
generators-too-much = More than 5,000 generated files differ. Check that the outputs list only generated files.
generators-settings-title = Repository generators
generators-settings-intro = A repository can describe in .gitcraft/generators.json how its generated files are made. They run once you have read and allowed them, and you are asked again whenever they change.
generators-settings-none = No repository's generators are allowed
