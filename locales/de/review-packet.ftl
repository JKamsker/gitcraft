# Review-Pakete: ein Pull Request als eine Offline-HTML-Datei (#173 Punkt 15).

# Das Fenster, das eines speichert.
review-packet-button = Review-Paket exportieren: dieser Pull Request als eine HTML-Datei
review-packet-title = Review-Paket exportieren
review-packet-intro = { $count ->
        [one] Speichert diesen Pull Request als eine HTML-Datei: Beschreibung, Prüfungen, Diskussionen, Commits und die Änderungen an { $count } Datei. Sie öffnet sich in jedem Browser, ohne gitcraft, Klon oder Verbindung.
       *[other] Speichert diesen Pull Request als eine HTML-Datei: Beschreibung, Prüfungen, Diskussionen, Commits und die Änderungen an { $count } Dateien. Sie öffnet sich in jedem Browser, ohne gitcraft, Klon oder Verbindung.
    }
review-packet-as-of = Eine Momentaufnahme, gelesen { $when }, bei Commit { $commit }. Die Datei aktualisiert sich nicht; für den neuesten Stand vorher die Seite neu laden.
review-packet-warning = Die Datei enthält den Code und die Kommentare im Klartext. Wer sie bekommt, kann alles lesen, ob mit oder ohne Zugriff auf das Repository.
review-packet-not-ready = Das Paket lässt sich speichern, sobald der Pull Request und seine Änderungen gelesen sind.
review-packet-context = Um jede Änderung
review-packet-context-lines = { $count ->
        [one] { $count } Zeile
       *[other] { $count } Zeilen
    }
review-packet-discussions = Diskussionen ({ $picked } von { $count })
review-packet-pick-all = Alle
review-packet-pick-none = Keine
review-packet-pick-open = Ohne erledigte
review-packet-pending = { $count ->
        [one] { $count } Kommentar deines offenen Reviews bleibt draußen: Noch hat ihn sonst niemand gesehen.
       *[other] { $count } Kommentare deines offenen Reviews bleiben draußen: Noch hat sie sonst niemand gesehen.
    }
review-packet-reading = Änderungen werden gelesen und auf Geheimnisse geprüft: { $done } von { $count } Dateien
review-packet-read-failed = Die Änderungen konnten nicht gelesen werden: { $error }
review-packet-stopped = Abgebrochen.
review-packet-again = Erneut versuchen
review-packet-no-secrets = Keine wahrscheinlichen Geheimnisse gefunden. Erkannt werden nur gängige Muster, also sieh auch selbst nach.
review-packet-secrets = { $count ->
        [one] { $count } Stelle könnte ein Geheimnis enthalten:
       *[other] { $count } Stellen könnten Geheimnisse enthalten:
    }
review-packet-secret-about = Titel, Beschreibung, Commits oder Prüfungen
review-packet-secret-said = Diskussion, begonnen von { $author }
review-packet-secret-line = { $old ->
        [yes] { $path }:{ $line } (entfernte Zeile)
       *[no] { $path }:{ $line }
    }
review-packet-more = … und { $count } weitere
review-packet-accept = Ich habe diese Stellen angesehen, sie dürfen weitergegeben werden
review-packet-save = Speichern unter…
review-packet-cancel = Abbrechen
review-packet-saved = Review-Paket gespeichert unter { $file }
review-packet-failed = Das Review-Paket konnte nicht gespeichert werden: { $error }

# Die Seite selbst.
review-packet-snapshot = Offline-Momentaufnahme, kein laufendes Review.
review-packet-snapshot-means = Der Pull Request kann sich seit dem Lesen geändert haben: Commits, Prüfungen und Diskussionen zeigen den damaligen Stand.
review-packet-open-live = Pull Request öffnen
review-packet-read-at = Gelesen
review-packet-saved-at = Gespeichert
review-packet-contents = Inhalt
review-packet-repository = Repository
review-packet-author = Autor
review-packet-head = Vorgeschlagen
review-packet-base = Nach
review-packet-merge-base = Verglichen mit (Merge-Basis)
review-packet-created = Eröffnet
review-packet-updated = Aktualisiert
review-packet-description = Beschreibung
review-packet-no-description = Keine Beschreibung.
review-packet-checks = Prüfungen
review-packet-checks-as-of = Für Commit { $commit }, gelesen
review-packet-checks-unread = Die Prüfungen konnten nicht gelesen werden, ihr Stand ist also unbekannt.
review-packet-no-checks = Es waren keine Prüfungen gemeldet.
review-packet-check-state = Stand
review-packet-check-name = Prüfung
review-packet-check-detail = Einzelheiten
review-packet-check-time = Zuletzt gemeldet
review-packet-check-no-time = nicht angegeben
review-packet-conversation = Unterhaltung
review-packet-no-conversation = Es war nichts gesagt worden.
review-packet-threads-unread = Die Kommentare an Zeilen konnten nicht gelesen werden und fehlen hier.
review-packet-left-out = { $count ->
        [one] { $count } Diskussion wurde beim Speichern dieser Datei weggelassen.
       *[other] { $count } Diskussionen wurden beim Speichern dieser Datei weggelassen.
    }
review-packet-on-lines = An Zeilen der Änderungen
review-packet-commits = Commits
review-packet-changes = Änderungen
review-packet-files = { $count ->
        [one] Änderungen an { $count } Datei
       *[other] Änderungen an { $count } Dateien
    }
review-packet-file-status = { $status ->
        [A] hinzugefügt
        [D] gelöscht
        [R] umbenannt
        [C] kopiert
        [T] Typ geändert
       *[M] geändert
    }
review-packet-file-from = War { $path }
review-packet-file-mode = Dateimodus { $old } → { $new }
review-packet-file-binary = Eine Binärdatei: Ihr Inhalt wird nicht gezeigt.
review-packet-file-unread = Die Änderungen konnten nicht gelesen werden und fehlen hier.
review-packet-file-too-long = Zu lang für diese Datei, die Änderungen fehlen daher. In einem Klon zeigt sie
review-packet-line-cut = … ({ $count } weitere Zeichen weggelassen)
review-packet-threads-loose = Diskussionen an Zeilen, die nicht gezeigt werden, oder an einer früheren Fassung der Datei:
review-packet-threads-elsewhere = Diskussionen an Dateien, die nicht mehr geändert werden
review-packet-thread-old = an der alten Fassung
review-packet-thread-resolved = erledigt
review-packet-thread-outdated = veraltet
review-packet-thread-more = Diese Diskussion hat mehr Kommentare, als gelesen wurden. Die übrigen stehen auf der Seite des Pull Requests.
