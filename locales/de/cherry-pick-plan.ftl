# Der Cherry-pick-Planer: welche früheren Commits ein Commit auf einem anderen Branch brauchen könnte (#173 Punkt 14).

cherry-plan-title = Cherry-pick-Planer
cherry-plan-blurb = Welche früheren Commits ein Cherry-pick brauchen könnte, warum, und ein Probelauf damit
cherry-plan-menu = Cherry-pick planen…
cherry-plan-menu-tip = Sucht die früheren Commits, die dieser auf einem anderen Branch brauchen könnte, und spielt deine Auswahl zur Probe durch. Nichts wird von selbst übernommen.
cherry-plan-what = die Commits dazwischen

cherry-plan-commit = Cherry-pick von
cherry-plan-commit-hint = Commit
cherry-plan-use-selected = Ausgewählten { $commit } nehmen
cherry-plan-onto = auf
cherry-plan-target-tip = Der Branch, auf den der Cherry-pick soll
cherry-plan-find = Voraussetzungen suchen

cherry-plan-landed = { $target } hat diesen Commit bereits.
cherry-plan-landed-as = { $target } hat dieselbe Änderung schon einmal bekommen, als { $commit }. Sie könnte dort seitdem zurückgenommen worden sein.
cherry-plan-summary = { $count ->
        [one] { $count } früherer Commit fehlt auf { $target }
       *[other] { $count } frühere Commits fehlen auf { $target }
    }; { $suggested ->
        [one] { $suggested } davon könnte nötig sein.
       *[other] { $suggested } davon könnten nötig sein.
    }
cherry-plan-already = { $count ->
        [one] { $count } weiterer, dessen Änderung dort schon ein anderer Commit gemacht hat
       *[other] { $count } weitere, deren Änderungen dort schon andere Commits gemacht haben
    }
cherry-plan-same = gleiche Änderung dort gemacht
cherry-plan-same-tip = In der Geschichte des Branches macht ein Commit dieselbe Änderung, von Leerraum abgesehen. Sie könnte seitdem zurückgenommen worden sein.
cherry-plan-caveat = Das sind Vorschläge, keine bewiesenen Abhängigkeiten: Ein Commit kann hier stehen, ohne nötig zu sein, und was sich weder an Zeilen noch an Namen zeigt (eine geänderte Signatur, eine Einstellung), wird nicht gefunden. Merges sind ausgelassen.
cherry-plan-legend-observed = aus Git gelesen
cherry-plan-legend-inferred = aus der Schreibweise eines Namens geschlossen
cherry-plan-choose-all = Alle vorgeschlagenen ankreuzen
cherry-plan-choose-none = Keinen ankreuzen
cherry-plan-others = { $count ->
        [one] { $count } anderer Commit dazwischen, für den nichts spricht
       *[other] { $count } andere Commits dazwischen, für die nichts spricht
    }
cherry-plan-tick = Auch { $commit } übernehmen: { $summary }
cherry-plan-show-commit = Den Commit im Graphen zeigen
cherry-plan-open-diff = Öffnen, was der Commit dort geändert hat
cherry-plan-weak = nur Nachbarzeilen
cherry-plan-weak-tip = Er hat Zeilen direkt neben den benötigten geändert: Git könnte dort einen Konflikt sehen, sonst spricht aber nichts für ihn.
cherry-plan-more = und { $count } weitere
cherry-plan-clue-file = Hat { $path } angelegt; { $by } ändert die Datei, und auf { $target } fehlt sie
cherry-plan-clue-symbol = Hat { $name } eingeführt ({ $defined }); { $by } verwendet es ({ $used }), und auf { $target } kommt es nirgends vor
cherry-plan-clue-lines = Hat geschrieben, was { $by } in { $path } ändert ({ $count ->
        [one] Zeile
       *[other] Zeilen
    } { $lines })
cherry-plan-clue-whole = Hat { $path } zuletzt geändert, eine Binärdatei oder ein Submodul, das { $by } als Ganzes ändert
cherry-plan-clue-beside = Hat Zeilen direkt neben dem geschrieben, was { $by } in { $path } ändert ({ $count ->
        [one] Zeile
       *[other] Zeilen
    } { $lines })
cherry-plan-column-picked = Gewählt
cherry-plan-column-commit = Commit
cherry-plan-column-summary = Zusammenfassung
cherry-plan-column-why = Warum er nötig sein könnte
cherry-plan-yes = ja
cherry-plan-no = nein

cherry-plan-gap-commits = { $count ->
        [one] Nur der neueste { $count } Commit dazwischen wurde gelesen.
       *[other] Nur die neuesten { $count } Commits dazwischen wurden gelesen.
    }
cherry-plan-gap-large = { $count ->
        [one] { $count } Datei mit zu vielen geänderten Zeilen wurde nicht nach Namen durchsucht.
       *[other] { $count } Dateien mit zu vielen geänderten Zeilen wurden nicht nach Namen durchsucht.
    }
cherry-plan-gap-untraced = { $count ->
        [one] Die Zeilen von { $count } Datei wurden nicht zurückverfolgt.
       *[other] Die Zeilen von { $count } Dateien wurden nicht zurückverfolgt.
    }
cherry-plan-gap-shallow = Dieses Repository hat nur einen Teil der Geschichte (ein flacher Klon): Die ältesten Commits darin scheinen geschrieben zu haben, was älter ist.
cherry-plan-gap-unfollowed = { $count ->
        [one] Was { $count } vorgeschlagener Commit selbst braucht, wurde nicht gesucht.
       *[other] Was { $count } vorgeschlagene Commits selbst brauchen, wurde nicht gesucht.
    }

cherry-plan-rehearse-heading = Probelauf
cherry-plan-command = Testbefehl
cherry-plan-command-hint = keiner: nur sehen, ob sie sich anwenden lassen
cherry-plan-rehearse = { $count ->
        [one] { $count } Commit zur Probe übernehmen
       *[other] { $count } Commits zur Probe übernehmen
    }
cherry-plan-rehearse-tip = Übernimmt sie nacheinander in einem temporären Worktree, der danach entfernt wird. Deine Branches und Dateien bleiben, wie sie sind.
cherry-plan-stop = Anhalten
cherry-plan-stopping = Wird angehalten…
cherry-plan-outdated = Dieser Probelauf galt einer anderen Auswahl, einem anderen Testbefehl oder einem früheren Stand des Branches. Bitte erneut proben.
cherry-plan-clean = { $count ->
        [one] { $count } Commit lässt sich ohne Konflikt anwenden
       *[other] { $count } Commits lassen sich ohne Konflikt anwenden
    } und ändert { $files ->
        [one] { $files } Datei.
       *[other] { $files } Dateien.
    }
cherry-plan-empty = { $count ->
        [one] { $commits } hat dort nichts mehr zu ändern und bleibt weg.
       *[other] { $commits } haben dort nichts mehr zu ändern und bleiben weg.
    }
cherry-plan-stopped = Commit { $step } von { $of } hat Konflikte:
cherry-plan-failed = Git hat Commit { $step } von { $of } abgelehnt:
cherry-plan-left = Der temporäre Worktree ist noch da: { $why }
cherry-plan-untested = Es wurde kein Testbefehl ausgeführt.
cherry-plan-not-run = Der Testbefehl lief nicht: { $why }
cherry-plan-tests-pass = Der Testbefehl besteht mit dem Ergebnis.
cherry-plan-tests-fail = Der Testbefehl schlägt mit dem Ergebnis fehl.
cherry-plan-output = Ausgabe
cherry-plan-patch = Gesamter Patch
cherry-plan-open-patch = Öffnen, was alle zusammen an dieser Datei ändern
cherry-plan-pick = { $count ->
        [one] Diesen Commit cherry-picken…
       *[other] Diese { $count } Commits cherry-picken…
    }
cherry-plan-submodules = { $files } lässt sich hier nicht beurteilen: Im Probelauf sind keine Submodule ausgecheckt, daher ist nicht zu erkennen, ob eine Seite nur weiter ist. In deinem eigenen Checkout könnte der Cherry-pick gelingen.
cherry-plan-pick-moved = Der Branch steht nicht mehr dort, wo geplant wurde. Suche die Voraussetzungen erneut und probe dann.
cherry-plan-pick-elsewhere = Nur auf den Branch, für den geplant wurde, wenn er ausgecheckt ist und noch dort steht, wo geprobt wurde. Checke ihn aus oder kopiere den Befehl.
cherry-plan-copy = Befehl kopieren
cherry-plan-pick-body = Übernimmt { $commits } in dieser Reihenfolge auf { $onto }, wie geprobt.
cherry-plan-pick-button = Cherry-pick

cherry-plan-error-merge = Das ist ein Merge: Plane stattdessen die Commits, die er bringt.
cherry-plan-error-unreadable = Der Commit konnte nicht gelesen werden.
cherry-plan-error-stopped = Angehalten.
