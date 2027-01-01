# SonarQube Server / Cloud: Verbindung, Repository-Zuordnung und Quality Gate (Issue #203).
analysis-error-not-configured = In Profil → Verbindungen ist keine SonarQube-Verbindung eingerichtet.
analysis-error-invalid-connection = Die Einstellungen der SonarQube-Verbindung sind ungültig.
analysis-error-missing-token = Auf diesem Computer ist kein SonarQube-Token gespeichert. Speichere eines in Profil → Verbindungen.
analysis-error-offline = Netzwerkarbeit ist pausiert (offline oder getaktete Verbindung).
analysis-error-cancelled = Die SonarQube-Anfrage wurde abgebrochen.
analysis-error-unauthorized = SonarQube hat das Token abgelehnt. Prüfe, ob es gültig und nicht abgelaufen ist.
analysis-error-forbidden = Dem Token fehlt die Berechtigung „Browse“ für dieses Projekt.
analysis-error-project-not-found = SonarQube kennt dieses Projekt nicht, oder das Token kann es nicht sehen.
analysis-error-wrong-organization = Das Projekt gehört zu einer anderen SonarQube-Cloud-Organisation als der eingestellten.
analysis-error-binding-mismatch = Dieses Repository wurde für eine andere SonarQube-Verbindung zugeordnet. Speichere die Zuordnung erneut.
analysis-error-rate-limited = SonarQube begrenzt die Anfragen. Gitcraft versucht es später erneut.
analysis-error-rate-limited-retry = SonarQube begrenzt die Anfragen. Gitcraft versucht es in { $seconds } Sekunden erneut.
analysis-error-unsupported-version = SonarQube { $version } ist zu alt: Quality Gates für Branches und Pull Requests brauchen 7.7 oder neuer.
analysis-error-pull-requests-unsupported = Diese SonarQube-Edition analysiert keine Pull Requests. Schalte die Pull-Request-Analyse in der Zuordnung aus.
analysis-error-http = SonarQube antwortete mit HTTP { $status }.
analysis-error-redirected = SonarQube hat die Anfrage umgeleitet. Gitcraft folgt mit einem Token keinen Umleitungen: Verwende die endgültige Adresse des Servers.
analysis-error-timeout = SonarQube hat nicht rechtzeitig geantwortet.
analysis-error-unreachable = SonarQube war nicht erreichbar. Prüfe Adresse, Proxy und Zertifikate.
analysis-error-malformed = SonarQube lieferte eine Antwort, die gitcraft nicht versteht.
analysis-error-busy = Die Hintergrundwarteschlange ist ausgelastet. Versuche es gleich noch einmal.
analysis-connection-control-characters = Die SonarQube-Einstellungen dürfen keine Steuerzeichen enthalten.
analysis-connection-origin = Verwende eine HTTPS-Adresse ohne Benutzername, Abfrage oder Fragment (einfaches HTTP nur für diesen Computer).
analysis-connection-server-organization = Organisationen gibt es nur bei SonarQube Cloud.
analysis-connection-cloud-origin = Wähle eine Region von SonarQube Cloud.
analysis-connection-organization = Gib den Schlüssel der SonarQube-Cloud-Organisation ein (Buchstaben, Ziffern, - und _).
analysis-connection-intro = SonarQube: Quality-Gate-Status, nur lesend. Gitcraft lädt niemals Quellcode hoch.
analysis-connection-server-url = Server-URL
analysis-connection-region = Region
analysis-connection-organization-label = Organisation
analysis-edition-server = SonarQube Server
analysis-edition-cloud = SonarQube Cloud
analysis-connection-check = Verbindung prüfen
analysis-connection-working = Wird ausgeführt…
analysis-connection-ok = Verbunden mit SonarQube { $version }.
analysis-connection-policy = Verwende ein Benutzer-Token mit der Berechtigung „Browse“ für die Projekte. Der Setup-Export enthält die Adresse und eine Referenz, nie das Token. Anfragen gehen nur an diese Adresse, lehnen Umleitungen ab und nutzen die Zertifikate und Proxy-Einstellungen des Systems. Ordne ein Repository über das Quality Gate in seiner Werkzeugleiste zu.
analysis-token-hint = Token – wird nur im Anmeldeinformationsspeicher dieses Computers gespeichert
analysis-token-save = Token sicher speichern
analysis-token-forget = Token vergessen
analysis-token-saved = Token im Anmeldeinformationsspeicher gespeichert.
analysis-token-forgotten = Token aus dem Anmeldeinformationsspeicher entfernt.
analysis-token-required = Gib zuerst eine gültige SonarQube-Adresse und ein Token ein.
analysis-token-portable = Im portablen Modus ist das Speichern von Anmeldeinformationen deaktiviert.
analysis-token-store-failed = Das Token konnte nicht im Anmeldeinformationsspeicher gespeichert werden.
analysis-token-forget-failed = Das Token konnte nicht aus dem Anmeldeinformationsspeicher entfernt werden.
analysis-gate-chip = Quality Gate: { $state }
analysis-gate-unbound = nicht eingerichtet
analysis-gate-checking = wird geprüft…
analysis-gate-passed = Bestanden
analysis-gate-failed = Nicht bestanden
analysis-gate-pending = Ausstehend
analysis-gate-unavailable = Nicht verfügbar
analysis-gate-stale = Veraltet
analysis-gate-detail-unbound = Ordne dieses Repository einem SonarQube-Projekt zu, um sein Quality Gate zu sehen.
analysis-gate-detail-no-connection = Richte zuerst SonarQube in Profil → Verbindungen ein.
analysis-gate-detail-no-target = HEAD steht auf keinem Branch, daher gibt es keine passende Analyse.
analysis-gate-detail-pending = SonarQube analysiert diesen Branch oder Pull Request noch.
analysis-gate-detail-not-analyzed = SonarQube hat diesen Branch oder Pull Request noch nicht analysiert.
analysis-gate-detail-no-gate = Dieser Analyse ist kein Quality Gate zugeordnet.
analysis-gate-detail-unrecognized = SonarQube meldete einen Quality-Gate-Status, den gitcraft nicht kennt.
analysis-stale-revision-unknown = Die Analyse nennt keinen Commit und lässt sich daher nicht dem geöffneten Commit zuordnen.
analysis-stale-head-unknown = Der geöffnete Commit ist noch nicht bekannt.
analysis-stale-task-failed = Der neueste Analyseversuch ist fehlgeschlagen; das Ergebnis stammt aus einer früheren Analyse.
analysis-stale-mismatch = Die Analyse betrifft Commit { $analyzed }, geöffnet ist aber { $open }.
analysis-stale-reported = { $reason } SonarQube meldete: { $reported }.
analysis-gate-open-dashboard = In SonarQube öffnen
analysis-gate-refresh = Aktualisieren
analysis-gate-cancel = Abbrechen
analysis-gate-reading = Wird aus SonarQube gelesen…
analysis-gate-last-known = Letztes bekanntes Ergebnis, derzeit nicht bestätigt: { $reported } bei Commit { $commit } (gelesen: { $when }).
analysis-gate-target-branch = Branch { $name }
analysis-gate-target-pr = Pull Request { $key }
analysis-gate-project = Projekt { $project }, { $target }
analysis-gate-revision-unknown = unbekannter Commit
analysis-gate-analysis = Analysiert { $date } bei Commit { $revision }
analysis-gate-open-commit = Geöffneter Commit: { $commit }
analysis-gate-refreshed = { $minutes ->
    [0] Gerade eben aktualisiert
    [one] Vor einer Minute aktualisiert
   *[other] Vor { $minutes } Minuten aktualisiert
    }
analysis-binding-title = SonarQube-Projekt für dieses Repository
analysis-binding-project = Projektschlüssel
analysis-binding-branches = Branch-Namen (optional)
analysis-binding-pull-requests = Die Analyse des Pull Requests verwenden, wenn der Branch einen offenen Pull Request hat
analysis-binding-save = Zuordnung speichern
analysis-binding-remove = Zuordnung entfernen
analysis-binding-project-invalid = Gib den Projektschlüssel so ein, wie SonarQube ihn zeigt (Buchstaben, Ziffern, - _ . :).
analysis-binding-branches-invalid = Schreibe Branch-Namen als lokal=sonar, durch Kommas getrennt.
# Neuer-Code-Metriken und Befunde (Issue #203, Teil 2).
analysis-new-code-title = Neuer Code
analysis-new-code-stale = Metriken und Befunde für neuen Code sind ausgeblendet: Die Analyse gilt nicht für den geöffneten Commit.
analysis-new-code-changed = Während die Befunde gelesen wurden, kam eine neuere Analyse hinzu. Aktualisiere, um sie erneut zu lesen.
analysis-metric-new-reliability = Zuverlässigkeitsprobleme
analysis-metric-new-security = Sicherheitsprobleme
analysis-metric-new-maintainability = Wartbarkeitsprobleme
analysis-metric-new-hotspots = Security Hotspots
analysis-metric-new-coverage = Abdeckung
analysis-metric-new-duplications = Duplizierte Zeilen
analysis-metric-new-lines = Zeilen
analysis-metric-overall = Gesamter Code
analysis-metric-coverage = Abdeckung
analysis-metric-duplications = Duplizierte Zeilen
analysis-metric-missing = nicht verfügbar
analysis-metric-count = { NUMBER($value, maximumFractionDigits: 0) }
analysis-metric-percent = { NUMBER($value, minimumFractionDigits: 1, maximumFractionDigits: 1) } %
analysis-severity-blocker = Blocker
analysis-severity-high = Hoch
analysis-severity-medium = Mittel
analysis-severity-low = Niedrig
analysis-severity-info = Info
analysis-severity-unknown = Unbekannt
analysis-quality-reliability = Zuverlässigkeit
analysis-quality-security = Sicherheit
analysis-quality-maintainability = Wartbarkeit
analysis-filter-severity = Mindestens:
analysis-filter-quality = Qualität:
analysis-filter-all = Alle
analysis-findings-none = Keine offenen Befunde im neuen Code.
analysis-findings-count = { $shown } von { $total } offenen Befunden im neuen Code
analysis-findings-capped = Nur die { $listed } schwersten werden aufgeführt. Öffne SonarQube für den Rest.
analysis-findings-read = Metriken und Befunde gelesen: { $when }. „Aktualisieren“ liest sie erneut.
analysis-finding-project = Projekt
analysis-finding-row = { $severity } · { $quality } · { $place } — { $message }
analysis-finding-hover = { $message }
    { $place } · { $rule } · { $status }
    Klicke, um die Datei an dieser Zeile zu öffnen, wie sie im analysierten Commit ist. Rechtsklick öffnet den Befund in SonarQube.
analysis-finding-hover-project = { $message }
    { $place } · { $rule } · { $status }
    Klicke, um den Befund in SonarQube zu öffnen.
# Befunde in der Leiste des Diffs (Issue #203, Teil 3).
diff-findings-toggle = SonarQube-Befunde in Diffs: zeigen oder ausblenden
diff-findings-setting-label = SonarQube-Befunde in Diffs
diff-findings-setting = Geänderte Zeilen mit SonarQube-Befunden markieren
diff-findings-setting-tip = Zeigt die Befunde im neuen Code der Analyse des Quality Gates an den Zeilen, die ein Diff zeigt. Sie werden nur gezeigt, wenn diese Analyse vom ausgecheckten Commit ist und von einem der beiden Commits, die der Diff vergleicht. Verknüpfe das Repository zuerst im Quality-Gate-Chip mit einem SonarQube-Projekt.
diff-findings-mark = { $count ->
    [one] SonarQube-Befund, { $severity }
   *[other] { $count } SonarQube-Befunde, der schwerste { $severity }
}
diff-findings-mark-tip = Klicke, um den schwersten in SonarQube zu öffnen.
diff-findings-note = { $severity } · { $quality } — { $message }
    { $rule } · { $link }
diff-findings-checking = Das SonarQube-Quality-Gate wird gelesen …
diff-findings-checking-again = Die SonarQube-Befunde werden neu zugeordnet …
diff-findings-unavailable = Keine SonarQube-Befunde zu zeigen: Kein Projekt ist verknüpft, keine Verbindung ist eingerichtet, oder die Analyse hat keine für diesen Commit.
diff-findings-failed = SonarQube-Befunde konnten nicht gelesen werden: { $reason }
diff-findings-error = SonarQube-Befunde konnten diesem Diff nicht zugeordnet werden (für den Grund darüberfahren)
diff-findings-stale-gate = SonarQube-Befunde ausgeblendet: Die Analyse ist nicht vom ausgecheckten Commit
diff-findings-stale-changed = SonarQube-Befunde ausgeblendet: Während des Lesens kam eine neuere Analyse hinzu
diff-findings-stale-other = SonarQube-Befunde von { $sha } ausgeblendet: Dieser Diff vergleicht diesen Commit nicht
diff-findings-stale-commit = SonarQube-Befunde ausgeblendet: Dieser Diff vergleicht keinen Commit (den Index mit dem Arbeitsverzeichnis)
diff-findings-stale-tip = Befunde werden nur für eine Analyse gezeigt, die nachweislich vom ausgecheckten Commit ist, und nur in einem Diff, der diesen Commit vergleicht: als neue Seite (der gezeigte Commit, der Kopf eines Pull Requests) oder als alte Seite (die Basis, vorgemerkte oder nicht committete Änderungen).
diff-findings-current = SonarQube-Befunde von { $sha }: { $marked } an den gezeigten Zeilen markiert
diff-findings-none = SonarQube: keine Befunde im neuen Code dieser Datei ({ $sha })
diff-findings-legend = Rot: Blocker oder hoch. Orange: mittel. Grau: niedrig, Info oder unbekannt. Fahre über eine Markierung für ihre Befunde; klicke, um den schwersten in SonarQube zu öffnen.
diff-findings-listed = { $count ->
    [one] Ein Befund dieser Datei hat keine Markierung
   *[other] { $count } Befunde dieser Datei haben keine Markierung
}
diff-findings-row = { $severity } · { $place } — { $message } ({ $why })
diff-findings-row-tip = { $details }
    Klicke, um die Datei an dieser Zeile zu öffnen, wie sie in { $sha } ist.
diff-findings-why-whole-file = betrifft die ganze Datei
diff-findings-why-hidden = ihre Zeile wird in diesem Diff nicht als geändert gezeigt
diff-findings-why-project = betrifft das Projekt
diff-findings-why-not-in-diff = ihre Datei wird hier nicht geändert
diff-findings-why-deleted = die Änderung löscht ihre Datei
diff-findings-why-binary = ihre Datei ist binär
diff-findings-why-outside = ihre Zeile wird in diesem Diff nicht gezeigt
diff-findings-why-revision = die Analyse gehört nicht zu diesem Diff
