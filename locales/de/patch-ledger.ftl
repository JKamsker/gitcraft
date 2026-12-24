# Das Patch-Verzeichnis: die Änderungen, die ein Fork absichtlich mitführt, und was Git dazu sagt (#173 Punkt 16).

patch-ledger-title = Patch-Verzeichnis
patch-ledger-blurb = Die Änderungen, die dieser Fork absichtlich mitführt, und welche es upstream schon geben könnte oder jetzt Konflikte haben
patch-ledger-menu = Ins Patch-Verzeichnis aufnehmen…
patch-ledger-menu-tip = Hält fest, warum dieser Fork den Commit mitführt; ab dann wird er mit Upstream verglichen.
patch-ledger-what = das Patch-Verzeichnis

patch-ledger-upstream = Upstream
patch-ledger-upstream-tip = Der Upstream-Branch, mit dem die Patches verglichen werden
patch-ledger-branch = Fork
patch-ledger-branch-tip = Der Branch des Forks, der die Patches enthält
patch-ledger-choose = Branch wählen
patch-ledger-checked-out = ausgecheckter Branch
patch-ledger-checking = Patches werden geprüft…
patch-ledger-scope = die Patches des Verzeichnisses
patch-ledger-no-upstream = Wähle den Upstream-Branch, mit dem die Patches verglichen werden sollen. Bis dahin wird nur geprüft, ob der Fork sie hat.
patch-ledger-upstream-gone = { $name } gibt es in diesem Repository nicht: Fetche ihn oder wähle einen anderen Upstream-Branch. Die Patches werden nicht verglichen.
patch-ledger-upstream-guessed = Verglichen mit { $name }, da kein Upstream-Branch gewählt wurde.
patch-ledger-summary = { $count ->
        [one] { $count } Patch
       *[other] { $count } Patches
    }: { $upstreamed } womöglich schon upstream, { $conflicting } mit Konflikten.
patch-ledger-caveat = Das sind Befunde, keine Urteile: Ein Patch bleibt mit dem Status, den du ihm gegeben hast, im Verzeichnis, bis du ihn änderst.
patch-ledger-gap-untried = { $count ->
        [one] { $count } Patch mit Konflikten hat mehr als { $before } Patches des Verzeichnisses vor sich und wurde nicht nach ihnen probiert.
       *[other] { $count } Patches mit Konflikten haben mehr als { $before } Patches des Verzeichnisses vor sich und wurden nicht nach ihnen probiert.
    }
patch-ledger-gap-shallow = Dieses Repository hat nur einen Teil der Geschichte (ein flacher Klon); ein Patch kann daher als fehlend gelten, obwohl er da ist.
patch-ledger-gap-unrecorded = Von { $count } Commits, die nicht im Verzeichnis stehen, sind nur die neuesten aufgeführt.

patch-ledger-empty = Noch kein Patch festgehalten
patch-ledger-empty-why = Nimm einen Commit über sein Menü im Graphen auf; ist ein Upstream-Branch gewählt, stehen die eigenen Commits des Forks auch unten. Halte fest, warum dieser Fork ihn hat, das Issue oder den Pull Request bei Upstream und den Test, der ihn absichert. Das Verzeichnis liegt im Git-Ordner dieses Repositorys, gilt für alle Worktrees und wird nicht gepusht.
patch-ledger-unrecorded = { $count ->
        [one] { $count } Commit des Forks steht nicht im Verzeichnis
       *[other] { $count } Commits des Forks stehen nicht im Verzeichnis
    }
patch-ledger-record = Aufnehmen…
patch-ledger-record-name = { $commit } eintragen: { $summary }
patch-ledger-edit = Bearbeiten
patch-ledger-edit-name = „{ $purpose }“ bearbeiten
patch-ledger-more = und { $count } weitere

patch-ledger-busy = Das Verzeichnis wird gerade gelesen oder gespeichert. Nichts wurde geändert: Versuche es gleich noch einmal.
patch-ledger-unsaved = Speichere zuerst, was du gerade schreibst, oder brich es ab.
patch-ledger-form-new = Patch aufnehmen
patch-ledger-form-edit = Patch bearbeiten
patch-ledger-purpose = Zweck
patch-ledger-purpose-hint = Warum dieser Fork ihn braucht
patch-ledger-commit = Commit
patch-ledger-commit-hint = Der Commit mit der Änderung
patch-ledger-link = Issue oder Pull Request bei Upstream
patch-ledger-link-hint = https://…
patch-ledger-test = Regressionstest
patch-ledger-test-hint = Der Test, der ohne ihn fehlschlägt
patch-ledger-status = Status
patch-ledger-save = Speichern
patch-ledger-save-needs = Zweck und Commit müssen angegeben sein.
patch-ledger-cancel = Abbrechen
patch-ledger-remove = Aus dem Verzeichnis entfernen…
patch-ledger-remove-title = Patch aus dem Verzeichnis entfernen
patch-ledger-remove-body = „{ $purpose }“ ({ $commit }) wird mit allem, was dazu festgehalten ist, aus dem Verzeichnis genommen. Der Commit und die Branches bleiben, wie sie sind.
patch-ledger-remove-button = Entfernen

patch-ledger-status-carried = Mitgeführt
patch-ledger-status-proposed = Vorgeschlagen
patch-ledger-status-upstreamed = Upstream
patch-ledger-status-retired = Aufgegeben
patch-ledger-flag-upstreamed = womöglich schon upstream
patch-ledger-flag-conflicts = Konflikte mit Upstream
patch-ledger-flag-missing = nicht auf dem Branch
patch-ledger-flag-reverted = womöglich zurückgenommen
patch-ledger-flag-still = noch auf dem Branch
patch-ledger-column-flags = Befunde
patch-ledger-column-evidence = Belege

patch-ledger-observed = aus Git gelesen
patch-ledger-inferred = aus der Nachricht eines Commits geschlossen
patch-ledger-unknown = nicht bekannt
patch-ledger-guarded = Abgesichert durch { $test }
patch-ledger-no-test = Kein Regressionstest festgehalten
patch-ledger-gone = Seinen Commit gibt es in diesem Repository nicht mehr.
patch-ledger-on = { $branch } hat seinen Commit.
patch-ledger-reverted = Ein späterer Commit dort gibt an, ihn zurückzunehmen:
patch-ledger-rewritten = { $branch } hat dieselbe Änderung als { $commit }.
patch-ledger-follow = Dem umgeschriebenen Commit folgen
patch-ledger-follow-tip = Hält statt des alten Commits den fest, den der Branch jetzt hat.
patch-ledger-off = { $branch } hat ihn nicht.
patch-ledger-off-alike = { $branch } hat ihn nicht, aber { $commit } hat denselben Titel.
patch-ledger-sign-contains = { $upstream } hat den Commit selbst.
patch-ledger-sign-same = { $upstream } hat dieselbe Änderung als { $commit }.
patch-ledger-sign-commit = Die Nachricht von { $commit } auf { $upstream } nennt diesen Commit.
patch-ledger-sign-request = { $commit } auf { $upstream } mergt den festgehaltenen Pull Request.
patch-ledger-sign-title = { $commit } auf { $upstream } hat denselben Titel.
patch-ledger-sign-nothing = Ein Cherry-pick auf { $upstream } ändert nichts.
patch-ledger-sign-back = { $commit } auf { $upstream } gibt an, ihn wieder zurückzunehmen.
patch-ledger-applies = Er lässt sich auf { $upstream } anwenden.
patch-ledger-applies-after = Er lässt sich auf { $upstream } nur nach den Patches des Verzeichnisses anwenden, die vor ihm kommen.
patch-ledger-conflicts = { $count ->
        [one] Er hat Konflikte mit { $upstream } in { $count } Datei:
       *[other] Er hat Konflikte mit { $upstream } in { $count } Dateien:
    }
patch-ledger-changed-by = upstream geändert durch
patch-ledger-unsure = Ob er sich anwenden lässt, war nicht festzustellen: { $why }

patch-ledger-error-folder = Git hat nicht gesagt, wo die Daten des Repositorys liegen.
patch-ledger-error-unreadable = { $file } kann nicht gelesen werden und bleibt, wie sie ist: { $why }
patch-ledger-error-ids = ihre Patches sind nicht so nummeriert, wie sie es sein müssen, jeder mit einer eigenen Nummer
patch-ledger-error-large = sie ist zu groß
patch-ledger-error-newer = ein neueres gitcraft hat sie geschrieben
patch-ledger-error-changed = Das Verzeichnis wurde seit dem Lesen anderswo geändert. Nichts wurde gespeichert: Lies es neu ein und speichere dann.
patch-ledger-error-entry = Dieser Patch wurde anderswo geändert oder entfernt, nachdem du ihn geöffnet hast. Nichts wurde gespeichert, und was du geschrieben hast, steht noch hier: Kopiere, was du brauchst, brich ab und bearbeite den Patch, wie er jetzt ist.
patch-ledger-error-locked = Ein anderes gitcraft schreibt gerade das Verzeichnis, oder eines wurde dabei unterbrochen. Läuft keines, lösche { $file }.
patch-ledger-error-moved = Dieser Patch gehört inzwischen zu einem anderen Commit. Nichts wurde gespeichert: Warte die neue Prüfung ab.
patch-ledger-error-twice = Dieser Commit steht schon im Verzeichnis.
patch-ledger-error-commit = Der Commit konnte nicht gelesen werden.
patch-ledger-error-check = Der Patch konnte nicht geprüft werden.
