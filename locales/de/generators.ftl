# Generierte Dateien im Vergleich mit dem vorgemerkten Stand (#173, Punkt 11).

generators-title = Generierte Dateien
generators-open = Generierte Dateien prüfen…
generators-open-tip = Die Generatoren dieses Repositorys mit den vorgemerkten Dateien ausführen und das Ergebnis mit dem vorgemerkten Stand vergleichen
generators-palette-hint = generatoren codegen openapi protobuf veraltet vorgemerkt ausgabe
generators-intro = Generatoren laufen in einem Wegwerf-Snapshot der vorgemerkten Dateien. Deine Dateien und dein Index bleiben unverändert, bis du ein Ergebnis vormerkst.
generators-none = Es sind keine Generatoren vorgemerkt. Beschreibe sie in { $file } und merke die Datei vor, zum Beispiel:
generators-read-again = Erneut lesen
generators-ask = Diese Befehle stammen aus { $file }, wie die Datei vorgemerkt ist. Wer sie geschrieben hat, bestimmt, was sie tun. Erlaube sie nur, wenn du ihnen vertraust: Sie laufen unter deinem Konto und können auf alles zugreifen, was du erreichst.
generators-ask-limits = Deine Zustimmung wird in deinen Einstellungen gespeichert und gilt genau für diesen Text und die abgedeckten Dateien. Ändert sich etwas davon, wirst du erneut gefragt. Anderer Code, den die Befehle ausführen, etwa Pakete oder was eine Build-Datei einbindet, ist nicht abgedeckt.
generators-covered = Ebenfalls abgedeckt:
generators-more = und { $count } weitere
generators-open-files = Nicht abgedeckt, obwohl die Befehle sie nennen. Sie können sich ändern, ohne dass du erneut gefragt wirst. Prüfe daher, dass die Befehle nichts davon ausführen:
generators-allow = Erlauben und ausführen
generators-refuse = Nicht erlauben
generators-allowed = { $count ->
        [one] { $count } Generator, von dir erlaubt
       *[other] { $count } Generatoren, von dir erlaubt
    }
generators-withdraw = Zustimmung zurückziehen
generators-withdraw-tip = Die Generatoren laufen erst wieder, wenn du sie erneut erlaubst
generators-pinned = Benötigt Version { $version }
generators-outputs = Schreibt: { $paths }
generators-run = Generatoren ausführen
generators-running = Generatoren laufen im vorgemerkten Snapshot…
generators-stop = Abbrechen
generators-cancelled = Abgebrochen. Es wurde nichts verglichen.
generators-stale-result = Die vorgemerkten Dateien oder die Umgebung haben sich seit diesem Lauf geändert, etwa weil du generierte Dateien vorgemerkt hast. Führe die Generatoren erneut aus, um weitere vorzumerken.
generators-up-to-date = Aktuell
generators-stale = { $count ->
        [one] Veraltet: { $count } Datei weicht vom vorgemerkten Stand ab
       *[other] Veraltet: { $count } Dateien weichen vom vorgemerkten Stand ab
    }
generators-left-alone = Nicht sicher: Es gibt keine Abweichung, aber { $count ->
        [one] { $count } vorgemerkte Datei wurde
       *[other] { $count } vorgemerkte Dateien wurden
    } nicht geschrieben ({ $files })
generators-missing-tool = Das Werkzeug fehlt, daher wurde nichts verglichen. Installiere es und führe die Generatoren erneut aus.
generators-wrong-version = Benötigt Version { $expected }, gefunden wurde „{ $found }“. Es wurde nichts verglichen.
generators-failed = Fehlgeschlagen (Exit { $code }), daher wurde nichts verglichen.
generators-left-behind = Nicht ausgeführt: Was „{ $name }“ hinterlassen hat, konnte nicht aufgeräumt werden ({ $error })
generators-tampered = Nicht ausgeführt: Ein früherer Befehl hat { $path } geändert. Deine Zustimmung gilt für diese Datei nur, wie sie vorgemerkt ist. Merke die Änderung vor, wenn sie stimmt, und führe die Generatoren erneut aus.
generators-no-output = Unter { $paths } wurde nichts oder nur Ignoriertes geschrieben, und dort ist nichts vorgemerkt. Prüfe die angegebenen Ausgaben.
generators-output = Ausgabe (letzte 200 Zeilen)
generators-diff = Diff, vorgemerkt → generiert
generators-diff-large = Die Datei ist zu groß, um ihren Diff anzuzeigen.
generators-diff-folder = Auf einer der beiden Seiten ist das ein Ordner, daher gibt es keinen Diff.
generators-files = { $count ->
        [one] { $count } Datei
       *[other] { $count } Dateien
    }
generators-stage = { $count ->
        [one] { $count } ausgewählte Datei vormerken
       *[other] { $count } ausgewählte Dateien vormerken
    }
generators-stage-tip = Übernimmt die generierten Inhalte in den Index. Die Dateien in deinem Arbeitsverzeichnis bleiben unverändert.
generators-announced = { $path } steht ohne Inhalt im Index (git add -N). Merke die Datei vor oder nimm sie aus dem Index und führe die Generatoren erneut aus.
generators-in-the-way = { $added } kann nicht vorgemerkt werden, solange { $path } es ist: Ein Name ist entweder eine Datei oder ein Ordner. Wähle auch das Entfernen von { $path } aus oder nimm die Datei aus dem Index und führe die Generatoren erneut aus.
generators-pick-all = Alle auswählen
generators-pick-none = Keine auswählen
generators-operation-stage = { $count ->
        [one] { $count } generierte Datei
       *[other] { $count } generierte Dateien
    } in den Index übernehmen
generators-not-allowed = Die vorgemerkten Generatoren sind nicht die, die du erlaubt hast. Es wurde nichts ausgeführt.
generators-not-a-file = .gitcraft/generators.json muss eine reguläre Datei sein.
generators-unreadable = .gitcraft/generators.json kann nicht gelesen werden: { $error }
generators-empty = .gitcraft/generators.json enthält keine Generatoren.
generators-too-many = .gitcraft/generators.json enthält mehr als 50 Generatoren oder mehr als 500 Ausgaben und Skripte.
generators-invalid = .gitcraft/generators.json, „{ $name }“: { $problem }
generators-incomplete = Name, Befehl und mindestens eine Ausgabe sind erforderlich, bei „tool“ auch „check“ und „version“{ $what }
generators-too-long = der Befehl oder die Ausgaben sind länger als 12 KiB{ $what }
generators-hidden = enthält Zeichen, die unsichtbar sind, ungewöhnliche Leerzeichen oder solche, die die Reihenfolge des Textes ändern: { $what }
generators-path = „{ $what }“ ist kein Pfad innerhalb des Repositorys (mit „/“ und relativ zum Hauptordner angeben)
generators-overlap = die Ausgaben überschneiden sich mit „{ $what }“, das bereits als Ausgabe angegeben ist
generators-below-file = die Ausgaben liegen in „{ $what }“, das als Datei vorgemerkt ist
generators-script-missing = das Skript „{ $what }“ ist nicht vorgemerkt
generators-nested = Ein Generator hat { $path } zu einem eigenen Git-Repository gemacht, das nicht verglichen werden kann.
generators-too-much = Mehr als 5.000 generierte Dateien weichen ab. Prüfe, ob die Ausgaben nur generierte Dateien nennen.
generators-settings-title = Repository-Generatoren
generators-settings-intro = Ein Repository kann in .gitcraft/generators.json beschreiben, wie seine generierten Dateien entstehen. Sie laufen erst, nachdem du sie gelesen und erlaubt hast. Bei jeder Änderung wirst du erneut gefragt.
generators-settings-none = Es sind keine Generatoren eines Repositorys erlaubt
