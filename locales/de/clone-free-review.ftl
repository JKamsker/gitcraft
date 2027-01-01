clone-free-title = { $repository } #{ $number }
clone-free-unexpected = GitHub hat etwas geantwortet, das gitcraft nicht versteht
clone-free-about = Ohne Klon angezeigt. Kommentare und Reviews gehen von hier direkt an GitHub. Zum Bearbeiten, Ausführen oder Mergen lokal auschecken.
clone-free-check-out = Lokal auschecken …
clone-free-check-out-why = Auf diesem Rechner bearbeiten, ausführen und mergen: öffnet es im vorhandenen Klon oder klont das Repository zuerst. Auf den Branch wird dabei noch nicht gewechselt
clone-free-in-browser = Im Browser öffnen
clone-free-reload = Erneut laden
clone-free-again = Erneut versuchen
clone-free-settings = Verbindungseinstellungen …
clone-free-conversation = UNTERHALTUNG
clone-free-back = Zurück zum Pull Request
clone-free-changes = Änderungen
clone-free-after = Datei danach
clone-free-before = Datei davor
clone-free-added = Der Pull Request fügt diese Datei hinzu: Davor gibt es sie nicht.
clone-free-deleted = Der Pull Request löscht diese Datei: Danach gibt es sie nicht mehr.
clone-free-renamed = Die Datei wurde umbenannt. GitHub sendet keine Änderungen, aber ihr Inhalt kann trotzdem anders sein: Bei Binärdateien und in großen Pull Requests lässt GitHub sie weg.
clone-free-no-patch = GitHub sendet für diese Datei keine Änderungen: Sie ist leer oder binär, nur ihr Modus hat sich geändert, oder die Datei oder der Pull Request ist zu groß. Eine Textdatei lässt sich über „Datei danach“ und „Datei davor“ ganz anzeigen.
clone-free-no-history = Der Verlauf einer Datei braucht einen Klon
clone-free-file-not-listed = Diese Datei gehört nicht mehr zu denen, die der Pull Request ändert.
clone-free-no-files = Es sind keine Dateien geändert.
clone-free-more-files = Weitere Dateien anzeigen (noch { $count })
clone-free-files-left-out =
    { $count ->
        [one] GitHub führt 1 weitere Datei dieses Pull Requests nicht auf.
       *[other] GitHub führt { $count } weitere Dateien dieses Pull Requests nicht auf.
    }
clone-free-threads =
    { $count ->
        [one] 1 Diskussion zu dieser Datei
       *[other] { $count } Diskussionen zu dieser Datei
    }
clone-free-line = Zeile { $line }
clone-free-outdated = Zu einer früheren Version
clone-free-resolved = Gelöst
clone-free-more-comments = Es gibt mehr Kommentare, als hier angezeigt werden.
clone-free-sign-in = Das Kommandozeilenwerkzeug von GitHub ist bei { $host } nicht angemeldet. Anmelden mit: gh auth login --hostname { $host }
clone-free-refused = GitHub hat die Anmeldung abgelehnt: Sie ist abgelaufen oder wurde widerrufen. Mit gh auth login neu anmelden oder in den Verbindungseinstellungen ein anderes Konto wählen.
clone-free-forbidden = Dieses Konto darf das laut GitHub nicht lesen: { $reason }
clone-free-not-found = GitHub kennt diesen Pull Request oder diese Datei nicht, oder dieses Konto darf sie nicht sehen.
clone-free-rate-limit = GitHub nimmt von diesem Konto vorerst keine Anfragen mehr an. Später erneut versuchen.
clone-free-rate-limit-until = GitHub nimmt von diesem Konto bis { $time } keine Anfragen mehr an.
clone-free-moved = Der Pull Request hat sich geändert, seit er hier geöffnet wurde.
clone-free-too-large = Das ist zu groß für die Anzeige hier: Dateien werden bis 2 MiB angezeigt. Im Browser ansehen oder lokal auschecken.
clone-free-stopped = Das Laden wurde abgebrochen.
clone-free-failed = Laden fehlgeschlagen: { $reason }
clone-free-no-reason = Laden fehlgeschlagen, und GitHub hat keinen Grund genannt.
clone-free-review = Ohne Klonen ansehen
clone-free-review-why = Öffnet den Pull Request direkt von GitHub, zum Lesen und Reviewen: Es wird nichts geklont
clone-free-github-only = gitcraft erkennt { $host } nicht als GitHub, und nur Pull Requests auf GitHub lassen sich ohne Klonen ansehen. Falls es GitHub Enterprise ist: git config --global gitcraft.{ $host }.forge github
clone-free-files-listed = von insgesamt { $count } Dateien
clone-free-other-account = In den Verbindungseinstellungen ist das GitHub-Konto { $account } auf { $on } gewählt, das auf { $host } nicht gilt.
clone-free-sign-in-elsewhere = Das Kommandozeilenwerkzeug von GitHub ist bei { $host }, dem Host aus dem Link, nicht angemeldet. Nur wenn das dein GitHub-Enterprise-Server ist, melde dich an mit: gh auth login --hostname { $host }
clone-free-file-left-out = GitHub führt diese Datei nicht auf: Es listet höchstens 3.000 Dateien eines Pull Requests.
clone-free-threads-failed = Diskussionen zu dieser Datei fehlen möglicherweise: Die Unterhaltung konnte nicht vollständig gelesen werden.
clone-free-threads-loading = Die Diskussionen zu dieser Datei werden noch gelesen.
clone-free-whole-file = Zur ganzen Datei
clone-free-not-a-file = Das ist keine Datei, sondern ein Ordner, ein Submodul oder ein Link ins Leere.
clone-free-send-stopped = Das Senden wurde abgebrochen. Lade den Pull Request erneut, um zu sehen, ob es angekommen ist.
clone-free-not-current = Nach dem Senden konnten die Diskussionen nicht erneut gelesen werden. Danach geht es hier mit dem Review weiter.
