# Analysatoren, die ein Repository selbst mitbringt (#173 Punkt 17): Fehler des Protokolls und die Datei.

analyzer-unsupported = Er analysiert diesen Vergleich nicht.
analyzer-unsupported-why = Er analysiert diesen Vergleich nicht: { $detail }
analyzer-error = Er meldete einen Fehler, ohne ihn zu nennen.
analyzer-error-why = Er meldete einen Fehler: { $detail }
analyzer-malformed = Seine Antwort folgt nicht dem Analysator-Protokoll und wurde verworfen: { $detail }
analyzer-exited = Er ist mit Exit-Code { $code } fehlgeschlagen.
analyzer-killed = Er wurde durch ein Signal beendet.
analyzer-timed-out = Er wurde nach seinem Zeitlimit von { $seconds } s gestoppt.
analyzer-changed = Er wurde nicht ausgeführt: .gitcraft/analyzers.json ist nicht mehr die, der du vertraut hast.
analyzer-cancelled = Er wurde abgebrochen.
analyzer-not-run = Er konnte nicht bis zum Ende ausgeführt werden: { $detail }
analyzer-file-invalid = Das ist keine gültige Liste von Analysatoren: { $error }
analyzer-file-count = Es müssen 1 bis { $max } Analysatoren aufgeführt sein.
analyzer-file-name = Analysator Nummer { $number } braucht einen Namen von höchstens 80 Bytes ohne Steuerzeichen.
analyzer-file-duplicate = Zwei Analysatoren heißen { $name }.
analyzer-file-command = Der Analysator { $name } hat keinen Befehl oder einen mit unsichtbaren Zeichen.
analyzer-file-timeout = Das Zeitlimit des Analysators { $name } muss 1 bis { $max } Sekunden betragen.
analyzer-file-unread = .gitcraft/analyzers.json konnte nicht gelesen werden: { $error }
analyzer-file-not-plain = es ist keine gewöhnliche Datei

# Im Diff (repo::diff::annotations).
diff-annotations-toggle = Analysatoren in Diffs: zeigen oder ausblenden
diff-annotations-setting-label = Analysatoren in Diffs
diff-annotations-setting = Zeigen, was die eigenen Analysatoren des Repositorys zu einem Diff sagen
diff-annotations-setting-tip = Ein Repository kann in .gitcraft/analyzers.json Analysatoren mitbringen. Ihre Anmerkungen stehen neben den Zeilen eines Diffs, ihre Zusammenfassungen darüber. Sie laufen nur, wenn du es verlangst, und erst, wenn du dieser Datei vertraust.
diff-annotations-error = Fehler
diff-annotations-warning = Warnung
diff-annotations-info = Hinweis
diff-annotations-mark = { $count ->
    [one] Analysator-Anmerkung: { $severity }
   *[other] { $count } Analysator-Anmerkungen, die schwerste: { $severity }
}
diff-annotations-unsupported = Analysatoren prüfen weder Konflikte noch das, was ein Merge aufgelöst hat.
diff-annotations-untrusted = { $count ->
    [one] Dieses Repository bringt einen Analysator mit: ein eigenes Programm. Es läuft erst, wenn du ihm vertraust.
   *[other] Dieses Repository bringt { $count } Analysatoren mit: eigene Programme. Keiner läuft, bevor du ihnen vertraust.
}
diff-annotations-review = Prüfen, was ausgeführt würde
diff-annotations-trust-scope = Diese Befehle laufen mit deinen Rechten im Ordner des Repositorys und können jedes Skript darin starten. Dein Vertrauen gilt genau diesem Text von .gitcraft/analyzers.json; die gestarteten Skripte können sich ändern, ohne dass du erneut gefragt wirst.
diff-annotations-trust = Diesen Analysatoren vertrauen
diff-annotations-distrust = Nicht mehr vertrauen
diff-annotations-distrust-tip = Beendet die laufenden; keiner läuft, bis du der Datei wieder vertraust.
diff-annotations-not-run = { $kind ->
    [staged] Die Analysatoren wurden für die gestagten Änderungen noch nicht ausgeführt.
    [unstaged] Die Analysatoren wurden für die nicht gestagten Änderungen noch nicht ausgeführt.
    [since] Die Analysatoren wurden für die Änderungen seit { $revisions } noch nicht ausgeführt.
   *[commits] Die Analysatoren wurden für { $revisions } noch nicht ausgeführt.
}
diff-annotations-checking = Es wird geprüft, ob das noch die Änderungen sind, für die die Analysatoren liefen …
diff-annotations-unchecked = Es ließ sich nicht prüfen, ob das noch die Änderungen sind, für die die Analysatoren liefen: { $why }
diff-annotations-stale = { $kind ->
    [staged] Die gestagten Änderungen sind nicht mehr die, für die die Analysatoren liefen.
    [unstaged] Die nicht gestagten Änderungen sind nicht mehr die, für die die Analysatoren liefen.
   *[since] Die Änderungen seit { $revisions } sind nicht mehr die, für die die Analysatoren liefen.
}
diff-annotations-run = Analysatoren ausführen
diff-annotations-run-again = Erneut ausführen
diff-annotations-running = { $kind ->
    [staged] Analysatoren laufen für die gestagten Änderungen: { $done } von { $count } fertig
    [unstaged] Analysatoren laufen für die nicht gestagten Änderungen: { $done } von { $count } fertig
    [since] Analysatoren laufen für die Änderungen seit { $revisions }: { $done } von { $count } fertig
   *[commits] Analysatoren laufen für { $revisions }: { $done } von { $count } fertig
}
diff-annotations-cancel = Abbrechen
diff-annotations-current = { $kind ->
    [staged] Analysatoren für die gestagten Änderungen: { $marked } an den gezeigten Zeilen markiert
    [unstaged] Analysatoren für die nicht gestagten Änderungen: { $marked } an den gezeigten Zeilen markiert
    [since] Analysatoren für die Änderungen seit { $revisions }: { $marked } an den gezeigten Zeilen markiert
   *[commits] Analysatoren für { $revisions }: { $marked } an den gezeigten Zeilen markiert
}
diff-annotations-summaries = Zusammenfassungen
diff-annotations-found = { $count ->
    [0] nichts gefunden
    [one] { $count } Anmerkung
   *[other] { $count } Anmerkungen
}
diff-annotations-listed = { $count ->
    [one] { $count } Anmerkung hat hier keine Markierung
   *[other] { $count } Anmerkungen haben hier keine Markierung
}
diff-annotations-row = { $analyzer } · { $severity } · { $place } — { $message } ({ $why })
diff-annotations-why-not-shown = ihre Zeile ist in diesem Diff nicht zu sehen
diff-annotations-why-converted = dieser Diff zeigt die Datei umgewandelt, mit anderen Zeilen
diff-annotations-why-other-file = in einer anderen Datei
