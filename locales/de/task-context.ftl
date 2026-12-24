# Der Aufgabenkontext eines Branches: eine Untersuchung auf einem Branch oder Worktree fortsetzen (#173 Punkt 12).

task-context-title = Aufgabenkontext: { $branch }
task-context-intro = Woran du auf diesem Branch gearbeitet hast, für jeden Worktree dieses Repositorys gespeichert (nicht in der Git-Historie).
task-context-remote = Aufgabenkontexte werden nur für Repositorys auf diesem Computer gespeichert.
task-context-reading = Aufgabenkontext wird gelesen…
task-context-read-failed = Der Aufgabenkontext konnte nicht gelesen werden: { $error }
task-context-none = Für diesen Branch ist noch nichts gespeichert.
task-context-damaged = Der gespeicherte Aufgabenkontext ist nicht lesbar ({ $why }). Speichern ersetzt ihn.
task-context-newer = Eine neuere Version von gitcraft hat diesen Aufgabenkontext gespeichert (Format { $version }). Speichern ersetzt ihn.
task-context-saved-at = Gespeichert { $when } bei { $commit }, in { $worktree }.
task-context-saved-when = Gespeichert { $when }, in { $worktree }.
task-context-gone = Den Branch gibt es nicht mehr: seine angehefteten Pfade lassen sich nicht prüfen.
task-context-moved = { $count ->
        [one] Der Branch hat sich seit dem Speichern bewegt: { $count } neuer Commit ({ $from } → { $to }).
       *[other] Der Branch hat sich seit dem Speichern bewegt: { $count } neue Commits ({ $from } → { $to }).
    }
task-context-rewritten = Der Branch hat sich seit dem Speichern bewegt, und nicht nur um neue Commits ({ $from } → { $to }).
task-context-next-step = Nächster Schritt
task-context-next-step-hint = Parser-Fehler reproduziert; als Nächstes ReadHeader untersuchen.
task-context-commands = Befehle zum Reproduzieren / Testen (einer pro Zeile)
task-context-commands-hint = cargo test parser::header
task-context-copy = Kopieren
task-context-issue = Link zu Issue oder Diskussion
task-context-issue-hint = https://…
task-context-pins = Angeheftete Pfade
task-context-pin-hint = Pfad im Repository, z. B. src/parser.rs
task-context-pin-add = Anheften
task-context-pin-open = Öffnen
task-context-pin-edit = Bearbeiten
task-context-pin-follow = Umbenennung folgen
task-context-pin-remove = Lösen
task-context-pin-uncommitted = noch nicht committet
task-context-pin-renamed = seit dem Speichern umbenannt in { $to }
task-context-pin-missing = nicht mehr an der Spitze des Branches
task-context-run = Im Terminal ausführen
task-context-run-tip = Führt sie hier in einem Terminal-Tab nacheinander aus, bis einer fehlschlägt
task-context-run-none = Zuerst einen Befehl eingeben
task-context-run-elsewhere = Sie laufen dort, wo { $branch } ausgecheckt ist: den Branch hier auschecken oder seinen Worktree öffnen
task-context-ranges = Angeheftete Commit-Bereiche
task-context-range-hint = Zwei Branches, Tags oder Commits, z. B. main..topic
task-context-range-help = Zwei Branches, Tags oder Commits mit zwei Punkten dazwischen, z. B. main..topic
task-context-range-full = Höchstens { $max } Bereiche werden gespeichert. Zuerst einen lösen.
task-context-range-new = die Commits werden beim Speichern nachgeschlagen
task-context-range-compare = Vergleichen
task-context-range-commits = { $count ->
        [one] { $count } Commit
       *[other] { $count } Commits
    }
task-context-range-left = { $count ->
        [one] { $count } Commit, nicht mehr in der Historie des Branches
       *[other] { $count } Commits, nicht mehr in der Historie des Branches
    }
task-context-range-missing = die Commits sind nicht mehr in diesem Repository
task-context-range-unknown = Nicht gespeichert: { $range } nennt etwas, das in diesem Repository kein Commit ist.
task-context-save = Speichern
task-context-open-issue = Link öffnen
task-context-check-again = Erneut prüfen
task-context-remove = Entfernen
task-context-unsaved = Nicht gespeichert
task-context-saved = Gespeichert.
task-context-removed = Entfernt.
task-context-menu = Aufgabenkontext…
task-context-menu-tip = Nächsten Schritt, Befehle und Dateien der Untersuchung auf diesem Branch notieren
task-context-menu-next = Nächster Schritt: { $step }
task-context-switcher = Aufgabenkontext dieses Branches…
task-context-switcher-tip = Der nächste Schritt, die Befehle und die angehefteten Dateien und Commit-Bereiche des ausgecheckten Branches
task-context-switcher-saved = Hat einen Aufgabenkontext
task-context-palette = Aufgabenkontext dieses Branches…
task-context-palette-hint = aufgabe task nächster schritt fortsetzen untersuchung notizen anheften
