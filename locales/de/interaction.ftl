interaction-operation-fetch = Abrufen
interaction-operation-pull = Pullen
interaction-operation-push = Pushen
interaction-operation-commit = Committen
interaction-operation-amend = Commit ändern
interaction-operation-stage = Vormerken
interaction-operation-stage-all = Alles vormerken
interaction-operation-unstage = Vormerkung aufheben
interaction-operation-unstage-all = Alle Vormerkungen aufheben
interaction-operation-discard = Verwerfen
interaction-operation-stash = Zwischenspeichern
interaction-operation-pop-stash = Stash anwenden und löschen
interaction-operation-apply-stash = Stash anwenden
interaction-operation-drop-stash = Stash löschen
interaction-operation-set-identity = Identität festlegen
interaction-operation-profile-author = Autor des Profils verwenden
interaction-operation-mark-resolved = Als gelöst markieren
interaction-operation-reload = Neu laden
interaction-operation-sync = Synchronisieren
interaction-operation-push-review = Zur Überprüfung pushen
interaction-operation-skip-hooks = Ohne Hooks pushen
interaction-operation-apply-patch = Patch anwenden
interaction-operation-cherry-pick = Cherry-Pick
interaction-operation-revert = Rückgängig-Commit
interaction-operation-rebase = Rebase
interaction-operation-merge = Zusammenführen
interaction-operation-dvc-pull = DVC: Abrufen
interaction-operation-abort-merge = Merge abbrechen
interaction-operation-abort-rebase = Rebase abbrechen
interaction-operation-abort-cherry-pick = Cherry-Pick abbrechen
interaction-operation-abort-revert = Revert abbrechen
interaction-operation-abort-am = Patch-Anwendung abbrechen
interaction-operation-continue-merge = Merge fortsetzen
interaction-operation-continue-rebase = Rebase fortsetzen
interaction-operation-continue-cherry-pick = Cherry-Pick fortsetzen
interaction-operation-continue-revert = Revert fortsetzen
interaction-operation-continue-am = Patch-Anwendung fortsetzen
interaction-operation-checkout-pull = { $value } auschecken und pullen
interaction-operation-checkout = { $value } auschecken
interaction-operation-create-branch = Branch { $value } erstellen
interaction-operation-delete-branch = Branch { $value } löschen
interaction-operation-rename-branch = Branch { $value } umbenennen
interaction-operation-release-tag = Release-Tag { $value } erstellen
interaction-operation-create-tag = Tag { $value } erstellen
interaction-operation-delete-tag = Tag { $value } löschen
interaction-operation-pick = Cherry-Pick von { $value }
interaction-operation-revert-item = { $value } durch Rückgängig-Commit aufheben
interaction-operation-stop-tracking = Tracking von { $value } beenden
interaction-operation-ignore = { $value } ignorieren
interaction-operation-track-lfs = { $value } in LFS verwalten
interaction-operation-apply-file = { $value } anwenden
interaction-operation-undo = Rückgängig: { $operation }
interaction-operation-redo = Wiederholen: { $operation }
interaction-operation-preparing = Vorbereitung: { $operation }
interaction-operation-push-after = Pushen nach { $operation }
interaction-operation-push-to = { $branch } nach { $remote } pushen
interaction-operation-merge-into = { $branch } in { $target } zusammenführen
interaction-operation-rebase-onto = Rebase von { $branch } auf { $target }
interaction-operation-fast-forward = { $branch } auf { $target } vorspulen
interaction-settings-compact-tip = Spuren liegen enger beieinander und verkleinern die Graph-Spalte

interaction-accounts-unnamed = Unbenanntes Profil

interaction-custom-display-failed = { $name } fehlgeschlagen (Exitstatus { NUMBER($code) })

interaction-custom-display-finished = { $name } abgeschlossen

interaction-custom-display-index = Befehl { NUMBER($index) }

interaction-custom-display-json = { $file } kann nicht gelesen werden: { $detail }

interaction-custom-display-large = { $file } ist größer als { NUMBER($limit) } KiB und wird daher nicht gelesen

interaction-custom-display-name = „{ $name }“

interaction-custom-display-problem = { $file }: { $command }: { $problem }

interaction-gerrit-amend-invalid = Ungültige Gerrit-Commit-Änderung

interaction-gerrit-amend-message = Nachricht zum Ändern des Commits fehlt

interaction-gerrit-ancestor = Der Zielbranch ist kein Vorfahr dieses Commits. Vor dem Push zur Prüfung abrufen und auf den Zielbranch rebasen.

interaction-gerrit-choose = Ein Remote, einen abgerufenen Zielbranch und ein gültiges Thema wählen

interaction-gerrit-duplicate = Zwei Commits haben dieselbe Change-Id ({ $id }); jede Änderung benötigt eine eigene

interaction-gerrit-empty = Über dem Zielbranch gibt es keine Commits zur Prüfung

interaction-gerrit-footer = Change-Id muss im letzten Trailer-Absatz stehen

interaction-gerrit-format = Change-Id muss aus I gefolgt von 40 Hexadezimalziffern bestehen (nicht nur Nullen)

interaction-gerrit-hook = { $commit }: { $reason }. Den commit-msg-Hook von Ihrem Gerrit-Server installieren und dann diesen Commit ändern, um seine Change-Id hinzuzufügen.

interaction-gerrit-keep = Beim Ändern einer Gerrit-Änderung die ursprüngliche Change-Id beibehalten

interaction-gerrit-merge = Merge-Commit { $commit } kann mit diesem Review-Ablauf nicht gepusht werden; zuerst die Serie rebasen

interaction-gerrit-missing = Change-Id fehlt im Nachrichtenfuß

interaction-gerrit-multiple = mehr als eine Change-Id im Nachrichtenfuß

interaction-gerrit-one-line = Change-Id muss in eine Zeile passen

interaction-gerrit-web = Ungültige gitcraft.gerritUrl: eine HTTP(S)-URL ohne Zugangsdaten, Abfrage oder Fragment verwenden. Die Webadresse des Remotes wird verwendet; Gerrit-Reviews können weiterhin eingereicht werden.

interaction-preferences-bad-variable = „{ $variable }“ ist kein Variablenname: Großbuchstaben, Ziffern und _, beginnend mit einem Buchstaben

interaction-preferences-built-in = ${ $variable } wird bereits von gitcraft gesetzt

interaction-preferences-empty-line = Die Befehlszeile ist leer

interaction-preferences-missing-name = Der Name fehlt

interaction-preferences-nul = Enthält ein NUL-Zeichen

interaction-preferences-reserved = ${ $variable } wird von der Shell oder Git verwendet; wähle einen anderen Namen

interaction-preferences-twice = ${ $variable } wird zweimal abgefragt

interaction-recipe-not-saved = Das Rezept wurde nicht gespeichert: { $problem }

interaction-recipe-path = { $path }: { $reason }

interaction-recipe-path-empty = leerer Pfad

interaction-recipe-path-line = ein Pfad muss in einer Zeile stehen

interaction-recipe-path-outside = ein Pfad darf den Worktree nicht verlassen (..)

interaction-recipe-path-relative = einen Pfad innerhalb des Worktrees angeben, relativ zu dessen oberstem Ordner

interaction-recipe-path-space = beginnt oder endet mit einem Leerzeichen

interaction-recipe-path-whole = das ist der gesamte Worktree

interaction-recipe-variable-duplicate = Variable „{ $name }“ wird zweimal gesetzt

interaction-recipe-variable-line = Variable „{ $name }“: ein Wert muss in einer Zeile stehen

interaction-recipe-variable-name = Variable „{ $name }“: Namen bestehen aus Buchstaben, Ziffern und _ und dürfen nicht mit einer Ziffer beginnen

interaction-recipe-variable-reserved = Variable „{ $name }“: gitcraft setzt sie selbst; einen anderen Namen wählen

interaction-key-row-discard-current-hunk-confirmation = Aktuellen Hunk verwerfen (mit Bestätigung)

interaction-key-row-unstage-current-hunk = Aktuellen Hunk aus Staging entfernen

interaction-key-row-stage-current-hunk = Aktuellen Hunk stagen

interaction-key-row-open-selected-file-diff = Diff der ausgewählten Datei öffnen

interaction-key-row-stage-or-unstage-selected-file = Ausgewählte Datei stagen oder aus Staging entfernen

interaction-key-row-previous-file = Vorherige Datei

interaction-key-row-next-file = Nächste Datei

interaction-key-row-previous-change-alternate-binding = Vorherige Änderung (alternative Belegung)

interaction-key-row-next-change-alternate-binding = Nächste Änderung (alternative Belegung)

interaction-key-row-previous-change = Vorherige Änderung

interaction-key-row-next-change = Nächste Änderung

interaction-key-row-settings-next-page = Einstellungen: nächste Seite

interaction-key-row-settings-previous-page = Einstellungen: vorherige Seite

interaction-key-row-settings-focus-search = Einstellungen: Suche fokussieren

interaction-key-row-rebase-drop = Rebase: verwerfen

interaction-key-row-rebase-fix-up = Rebase: als Fixup zusammenfassen

interaction-key-row-rebase-squash = Rebase: zusammenfassen

interaction-key-row-rebase-edit = Rebase: bearbeiten

interaction-key-row-rebase-reword = Rebase: Nachricht ändern

interaction-key-row-rebase-pick = Rebase: übernehmen

interaction-key-row-rebase-move-commit-down = Rebase: Commit nach unten verschieben

interaction-key-row-rebase-move-commit-up = Rebase: Commit nach oben verschieben

interaction-key-row-rebase-next-row = Rebase: nächste Zeile

interaction-key-row-rebase-previous-row = Rebase: vorherige Zeile

interaction-key-row-graph-lane-walk-cycle-merge-parent = Graph-Navigation: Merge-Elternteil wechseln

interaction-key-row-graph-lane-walk-jump-to-tip = Graph-Navigation: zur Spitze springen

interaction-key-row-graph-next-commit = Graph: nächster Commit

interaction-key-row-graph-previous-commit = Graph: vorheriger Commit

interaction-key-row-history-of-selected-lines = Verlauf der ausgewählten Zeilen

interaction-key-row-select-all-shown-lines = Alle angezeigten Zeilen auswählen

interaction-key-row-copy-selected-lines = Ausgewählte Zeilen kopieren

interaction-key-row-find-previous-match = Suche: vorheriger Treffer

interaction-key-row-find-next-match = Suche: nächster Treffer

interaction-key-row-files-copy-selected-path = Dateien: ausgewählten Pfad kopieren

interaction-key-row-files-view-selected-file = Dateien: ausgewählte Datei anzeigen

interaction-key-row-files-blame-selected-file = Dateien: Blame der ausgewählten Datei

interaction-key-row-files-history-of-selected-file = Dateien: Verlauf der ausgewählten Datei

interaction-key-row-graph-copy-selected-commit-s-first-branch = Graph: ersten Branch des ausgewählten Commits kopieren

interaction-key-row-graph-copy-selected-commit-message = Graph: Nachricht des ausgewählten Commits kopieren

interaction-key-row-graph-copy-selected-commit-hash = Graph: Hash des ausgewählten Commits kopieren

interaction-key-row-commit-with-nothing-staged-everything-with-no-summary-yet-go-to-the-message = Commit erstellen; ohne gestagte Änderungen alles übernehmen; ohne Zusammenfassung zur Nachricht wechseln. Im Notizeditor die Notiz speichern

interaction-key-row-stage-all-changes = Alle Änderungen stagen

interaction-key-row-show-or-hide-the-terminal-to-hide-it-from-inside-click-outside-it-first = Terminal anzeigen oder ausblenden (zum Ausblenden aus dem Terminal zuerst außerhalb klicken)

interaction-key-row-create-a-branch-at-head = Branch an HEAD erstellen

interaction-key-row-stash-all-changes = Alle Änderungen stashen…

interaction-key-row-push-the-current-branch = Aktuellen Branch pushen

interaction-key-row-pull-the-current-branch = Aktuellen Branch pullen

interaction-key-row-fetch-all-remotes = Alle Remotes abrufen

interaction-key-row-focus-the-right-pane-and-its-files = Rechten Bereich mit seinen Dateien fokussieren

interaction-key-row-focus-the-graph-or-diff = Graphen oder Diff fokussieren

interaction-key-row-focus-the-sidebar = Seitenleiste fokussieren

interaction-key-row-forward-through-recent-views = Zur nächsten Ansicht

interaction-key-row-back-through-recent-views = Zur vorherigen Ansicht

interaction-key-row-search-the-shown-diff-file-blame-or-commits = Angezeigten Diff, Datei, Blame oder Commits durchsuchen

interaction-key-row-timeline-and-undo-tree = Zeitleiste und Rückgängig-Baum

interaction-key-row-redo = Wiederholen

interaction-key-row-undo = Rückgängig

interaction-key-row-this-manual = Dieses Handbuch

interaction-key-row-reload-the-repository = Repository neu laden

interaction-key-row-settings = Einstellungen

interaction-key-row-command-palette-every-action-and-branch = Befehlspalette: alle Aktionen und Branches

interaction-key-row-go-to-the-last-tab = Zum letzten Tab wechseln

interaction-key-row-go-to-tab-1-to-8 = Zu Tab 1 bis 8 wechseln

interaction-key-row-next-previous-tab-wrapping-around-ctrl-on-macos-too = Nächster / vorheriger Tab, zyklisch (auch unter macOS mit Ctrl)

interaction-key-row-reopen-the-tab-closed-last = Zuletzt geschlossenen Tab wieder öffnen

interaction-key-row-close-the-tab-or-middle-click-it = Tab schließen (oder mit der mittleren Maustaste anklicken)

interaction-key-row-new-tab = Neuer Tab

interaction-key-action = Aktion

interaction-control-select-change-press-up-to-four-keys-in-the-capture-control-then-tab-to-save = Ändern wählen, im Aufnahmefeld bis zu vier Tasten drücken und mit Tab zu Speichern wechseln. Eine leere Belegung deaktiviert die Aktion. Escape bricht ab. Mit Tab-Taste hinzufügen oder Umschalt+Tab hinzufügen lassen sich Navigationstasten aufnehmen.

interaction-control-no-keys = Keine Tasten

interaction-control-save-binding = Belegung speichern

interaction-control-clear-captured-keys = Aufgenommene Tasten löschen

interaction-control-cancel = Abbrechen

interaction-control-add-tab-key = Tab-Taste hinzufügen

interaction-control-add-shift-tab-key = Umschalt+Tab hinzufügen

interaction-control-reset-all-shortcuts = Alle Tastenkürzel zurücksetzen

interaction-control-unbound = Nicht belegt

interaction-control-change = Ändern

interaction-control-unbind = Belegung entfernen

interaction-control-reset = Zurücksetzen

interaction-key-invalid-saved = Gespeicherte Belegungen sind ungültig; die Standardbelegung ist aktiv: { $detail }

interaction-key-capture = Tastenkürzel aufnehmen: { $keys }

interaction-control-invalid-key = Ungültige Taste

interaction-control-use-at-most-four-keys-in-a-chord = Eine Tastenfolge darf höchstens vier Tasten enthalten

interaction-control-escape-is-reserved-to-cancel-a-chord-or-editor = Escape ist zum Abbrechen einer Tastenfolge oder des Editors reserviert

interaction-key-unknown-action = Unbekannte Aktion: { $id }

interaction-key-unknown-key = Unbekannte Taste: { $key }

interaction-key-conflict = { $first } kollidiert mit { $second } (gleiche Tasten oder gleicher Anfang der Tastenfolge)

interaction-control-chord-pending-escape-cancels = Tastenfolge begonnen · Escape bricht ab

interaction-a11y-no-message = keine Nachricht

interaction-a11y-uncommitted-changes = Nicht committete Änderungen

interaction-a11y-added = hinzugefügt

interaction-a11y-untracked = nicht verfolgt

interaction-a11y-modified = geändert

interaction-a11y-deleted = gelöscht

interaction-a11y-renamed = umbenannt

interaction-a11y-copied = kopiert

interaction-a11y-type-changed = Typ geändert

interaction-a11y-conflicted = mit Konflikten

interaction-a11y-checked-out = ausgecheckt

interaction-a11y-open = aufgeklappt

interaction-a11y-closed = zugeklappt

interaction-a11y-detached-head = losgelöster HEAD

interaction-a11y-draft = Entwurf

interaction-a11y-commit = Commit { $hash }

interaction-a11y-conflicts = { $count ->
        [one] Ein Konflikt
       *[other] { $count } Konflikte
        }

interaction-a11y-staged = { $count } gestagt

interaction-a11y-unstaged = { $count } nicht gestagt

interaction-a11y-from = von { $path }

interaction-a11y-ahead = { $count } voraus

interaction-a11y-behind = { $count } zurück

interaction-a11y-branch = Branch { $name }

interaction-a11y-changes = { $count ->
        [one] 1 Änderung
       *[other] { $count } Änderungen
        }

interaction-a11y-worktree = Worktree { $path }

interaction-a11y-pull-request = Pull Request { $number }

interaction-a11y-submodule = Submodul { $path }

interaction-a11y-stash = Stash { $number }

interaction-control-show-gitcraft = gitcraft anzeigen

interaction-control-quit-gitcraft = gitcraft beenden

interaction-control-gitcraft-is-still-running = gitcraft läuft weiter

interaction-control-this-desktop-has-no-available-tray-host-open-gitcraft-from-the-launcher-to- = Dieser Desktop stellt keinen Infobereich bereit. gitcraft über den Anwendungsstarter öffnen, um das Fenster anzuzeigen. Zum Beenden im Tab-Menü gitcraft beenden wählen oder gitcraft --quit verwenden.

interaction-control-save-and-quit-the-running-instance = Speichern und die laufende Instanz beenden

interaction-control-recent-repositories = Zuletzt verwendete Repositorys

interaction-control-gitcraft-repository-watcher = gitcraft — Repository-Überwachung

interaction-watch-label-1 = Die Netzwerkaktivität im Hintergrund ist pausiert

interaction-watch-label-2 = Die Netzwerkaktivität im Hintergrund wurde pausiert

interaction-watch-label-3 = Das Remote hat keinen symbolischen Standard-Branch gemeldet

interaction-watch-label-4 = Die Hintergrundarbeit wurde beendet oder pausiert

interaction-watch-label-5 = Zeitlimit der Repository-Überwachung überschritten

interaction-watch-label-6 = Zeitlimit der Repository-Überwachung überschritten; vor dem nächsten Versuch wird auf den Abbruch gewartet

interaction-watch-label-7 = Der Hintergrundauftrag wurde abgebrochen

interaction-watch-label-8 = Repository-Überwachung pausiert: Das Intervall für automatisches Abrufen ist null

interaction-watch-label-9 = Repository-Überwachung deaktiviert

interaction-watch-label-10 = Prüfungen des Standard-Branches fehlgeschlagen

interaction-watch-label-11 = gitcraft: Repository-Aktualisierung

interaction-watch-advance = { $count ->
        [one] { $branch } ist um 1 Commit vorgerückt
       *[other] { $branch } ist um { $count } Commits vorgerückt
        }

interaction-watch-review = Review angefragt: #{ $number } { $title }

interaction-watch-checks = Prüfungen fehlgeschlagen: #{ $number } { $title }

interaction-watch-branch-failed = Prüfungen auf { $branch } fehlgeschlagen

interaction-watch-unknown-default = Standard-Branch ist unbekannt: { $detail }

interaction-watch-count = { $count ->
        [one] 1 Repository wird überwacht
       *[other] { $count } Repositorys werden überwacht
        }

interaction-watch-retry = { $path }: { $detail } (wird erneut versucht)

interaction-watch-checking = { $path } wird geprüft

interaction-watch-repo-notice = { $repo }: { $text }

interaction-watch-network-paused = { $reason } — Hintergrundprüfungen pausiert

interaction-watch-no-host = Kein StatusNotifierWatcher: { $detail }

interaction-network-label-1 = Offline

interaction-network-label-2 = Keine Verbindung

interaction-network-label-3 = Getaktete Verbindung

interaction-network-label-4 = Der Offline-Modus ist aktiviert

interaction-network-label-5 = Das System meldet keine Netzwerkverbindung

interaction-network-label-6 = Die Netzwerkverbindung ist getaktet

interaction-manual-tip-21 = Ein interaktiver Rebase sortiert Commits und ändert, bündelt oder verwirft sie.

interaction-manual-tip-20 = Im Kontextmenü eines Pull Requests öffnet In Worktree öffnen einen eigenen Ordner.

interaction-manual-tip-19 = Remote auf der Startseite öffnet Repositorys in WSL oder über SSH.

interaction-manual-tip-18 = Ctrl+Shift+T öffnet den zuletzt geschlossenen Tab wieder.

interaction-manual-tip-17 = Das Kontextmenü eines Tabs ändert dessen Symbol und Hervorhebungsfarbe.

interaction-manual-tip-16 = Jedes Profil hat eigene Tabs, ein Design, einen Git-Autor und eine Commit-Signatur.

interaction-manual-tip-15 = Konflikte öffnen einen Drei-Wege-Editor mit Unsere, Ihre und Beide.

interaction-manual-tip-14 = Im Diff zeigt die Auswahl Datei den vollständigen Dateiinhalt.

interaction-manual-tip-13 = Das Kontextmenü einer Datei öffnet Verlauf, Blame oder ihren ganzen Inhalt.

interaction-manual-tip-12 = Ctrl+P öffnet die Befehlspalette mit allen Aktionen und Branches.

interaction-manual-tip-11 = Ctrl+Z nimmt Commits, Merges, Rebases, Resets, Checkouts, Branches, Tags und Stashes zurück.

interaction-manual-tip-10 = Ein Doppelklick auf die Commit-Nachricht rechts öffnet die Bearbeitung.

interaction-manual-tip-9 = F7 und Alt+↓ gehen zur nächsten Änderung; Shift+F7 und Alt+↑ zur vorherigen.

interaction-manual-tip-8 = Im Diff ausgewählte Zeilen lassen sich einzeln stagen, unstagen oder verwerfen.

interaction-manual-tip-7 = Das Kontextmenü der Graph-Kopfzeile wählt Spalten und die kompakte Darstellung.

interaction-manual-tip-6 = Die Codesuche findet Commits, die einen bestimmten Text hinzugefügt haben.

interaction-manual-tip-5 = Das Kontextmenü eines Commits bietet Merge, Rebase, Cherry-Pick, Revert und Reset.

interaction-manual-tip-4 = Das Auge am Branch blendet ihn aus; Solo zeigt nur diesen Branch.

interaction-manual-tip-3 = Das Branch-Menü zeigt die Änderungen gegenüber main, wie ein Pull Request.

interaction-manual-tip-2 = Ctrl+Klick auf einen zweiten Commit zeigt die Unterschiede beider Commits.

interaction-manual-tip-1 = Ein Doppelklick auf ein Branch-Label checkt den Branch aus.

interaction-manual-shortcut-pick-lines-of-a-file-to-link-to-view-file-or-file-in-a-commit-s-diff = Dateizeilen für einen Link auswählen (Datei anzeigen oder Datei im Commit-Diff)

interaction-manual-shortcut-merge-rebase-fast-forward-cherry-pick-move-or-squash = Mergen, rebasen, vorspulen, cherry-picken, verschieben oder zusammenfassen

interaction-manual-shortcut-copy-the-selection-without-one-it-goes-to-the-shell = Auswahl kopieren (ohne Auswahl wird die Taste an die Shell weitergegeben)

interaction-manual-shortcut-pick-lines-in-a-diff-or-a-file-or-a-range-of-them = Zeilen oder einen Zeilenbereich im Diff oder in einer Datei auswählen

interaction-manual-shortcut-next-previous-match-while-the-find-bar-is-open = Nächster / vorheriger Treffer bei geöffneter Suchleiste

interaction-manual-shortcut-close-the-find-bar-diff-comparison-or-search = Suchleiste, Diff, Vergleich oder Suche schließen

interaction-manual-shortcut-preview-the-result-in-the-graph-ghost-run = Ergebnis im Graphen als Vorschau anzeigen

interaction-manual-shortcut-next-previous-button-row-or-field = Nächste / vorherige Schaltfläche, Zeile oder Eingabe

interaction-manual-shortcut-back-forward-through-recent-views = Zur vorherigen / nächsten Ansicht

interaction-manual-shortcut-alt-over-rebase-reset-hard-pull = Alt über Rebase, hartem Reset, Pull…

interaction-manual-shortcut-compare-with-the-selected-commit = Mit dem ausgewählten Commit vergleichen

interaction-manual-shortcut-click-the-focused-button-or-row = Fokussierte Schaltfläche oder Zeile aktivieren

interaction-manual-shortcut-pick-it-to-stash-or-unpick-it = Für den Stash auswählen oder die Auswahl aufheben

interaction-manual-shortcut-filter-the-recent-repositories = Zuletzt verwendete Repositorys filtern

interaction-manual-shortcut-next-previous-search-result = Nächstes / vorheriges Suchergebnis

interaction-manual-group-find-in-a-diff-file-or-blame = Suche im Diff, in einer Datei oder in Blame

interaction-manual-shortcut-check-out-that-branch-or-tag = Diesen Branch oder Tag auschecken

interaction-manual-shortcut-pick-a-recent-repository = Ein zuletzt verwendetes Repository auswählen

interaction-manual-shortcut-pick-a-search-suggestion = Einen Suchvorschlag auswählen

interaction-manual-shortcut-then-tab-or-enter = ↑ / ↓, dann Tab oder Enter

interaction-manual-shortcut-drag-a-pill-or-a-commit = Ein Label oder einen Commit ziehen

interaction-manual-shortcut-mouse-back-forward = Maus zurück / vor

interaction-manual-group-keyboard-navigation = Tastaturnavigation

interaction-manual-shortcut-open-the-one-picked = Ausgewähltes Repository öffnen

interaction-manual-shortcut-double-click-a-pill = Doppelklick auf ein Label

interaction-manual-shortcut-click-shift-click = Klick / Shift+Klick

interaction-manual-shortcut-close-the-find-bar = Suchleiste schließen

interaction-manual-shortcut-copy-the-selection = Auswahl kopieren

interaction-manual-shortcut-clear-the-filter = Filter leeren

interaction-manual-shortcut-cmd-click-a-file = Cmd+Klick auf eine Datei

interaction-manual-group-start-page = Startseite

interaction-manual-shortcut-cmd-click = Cmd+Klick

interaction-manual-group-terminal = Terminal

interaction-manual-group-changes = Änderungen

interaction-manual-group-graph = Graph

interaction-manual-shortcut-type = Tippen

interaction-manual-group-window = Fenster

interaction-manual-group-repository = Repository

interaction-manual-group-contextual-actions = Kontextaktionen

interaction-manual-shortcut-heading = Tastenkürzel für { $group }

interaction-error-title-trust = Git vertraut diesem Ordner nicht

interaction-error-title-lock = Hier scheint bereits ein Git-Prozess zu arbeiten

interaction-error-title-to-crlf = Git wandelt hier Zeilenenden um (LF in CRLF)

interaction-error-title-to-lf = Git wandelt hier Zeilenenden um (CRLF in LF)

interaction-error-title-path = Ein Pfad ist zu lang

interaction-error-title-certificate = Das Serverzertifikat konnte nicht geprüft werden

interaction-error-title-too-large = Der Server hat eine so große Anfrage abgelehnt (HTTP 413)

interaction-error-title-transfer = Die Verbindung wurde während der Übertragung unterbrochen

interaction-error-title-histories = Diese Historien haben keinen gemeinsamen Ursprung

interaction-error-title-shallow = Ein flacher Klon kann hier nicht pushen

interaction-error-title-ssh = Der SSH-Server hat deinen Schlüssel nicht akzeptiert

interaction-error-trust-advice = Diesem Ordner vertrauen fügt nur diesen Ordner zu safe.directory in deiner globalen Git-Konfiguration hinzu. Tue dies nur, wenn du die Herkunft des Repositorys kennst.

interaction-error-lock-advice = Entferne sie nur, wenn kein Git-Prozess in diesem Repository arbeitet.

interaction-error-long-windows = Windows begrenzt Pfade auf 260 Zeichen, sofern ein Programm keine längeren anfordert. Mit core.longpaths fordert Git längere Pfade an: Lange Pfade aktivieren setzt diese Einstellung für dieses Repository.

interaction-error-long-other = Ein Name ist länger, als das Dateisystem dieses Computers erlaubt (meist 255 Byte pro Name). Git kann das nicht ändern: Benenne die Datei auf einem Computer um, der sie auschecken kann, oder lasse ihren Ordner mit einem Sparse-Checkout aus.

interaction-error-large-advice = Der Server oder ein vorgeschalteter Proxy begrenzt die Größe einer Anfrage. Pushe weniger Commits auf einmal (zuerst einen älteren Commit: git push origin <commit>:refs/heads/<branch> im Terminal), verwalte große Dateien mit Git LFS oder bitte die Serveradministration, die Grenze zu erhöhen (client_max_body_size bei nginx).

interaction-error-transfer-advice = Der Server oder das Netzwerk hat die Übertragung vorzeitig beendet (RPC failed, early EOF). Häufig liegt dies an Proxy- oder Servergrenzen für lange HTTPS-Anfragen oder an einem unzuverlässigen Netzwerk. Versuche es erneut. Bei wiederholten Fehlern umgeht die SSH-Adresse des Repositorys den HTTP-Proxy und dessen Grenzen; beim Klonen überträgt git clone --depth 1 weniger auf einmal.

interaction-error-histories-why = Der einzuführende Branch hat keinen gemeinsamen Commit mit deinem Branch. Meist wurde das Repository zweimal angelegt (git init hier und ein neues Repository mit README auf der Forge), oder das falsche Remote wurde gewählt.

interaction-error-histories-advice = Wenn diese Historien zusammengeführt werden sollen, führe git pull --allow-unrelated-histories (oder git merge --allow-unrelated-histories) im Terminal aus. Prüfe andernfalls die URL des Remotes.

interaction-error-shallow-advice = Dieser Klon enthält nur einen Teil der Historie (er wurde mit --depth geklont). Das Remote nimmt Pushes nur von vollständigen Klonen an. Lade den Rest mit git fetch --unshallow im Terminal und pushe anschließend erneut.

interaction-error-autocrlf-advice = core.autocrlf gilt unabhängig vom Einstellungsort (siehe unten) für alle davon erfassten Repositorys: true wandelt beim Auschecken LF in CRLF und beim Committen zurück in LF um (unter Windows üblich). input wandelt beim Committen CRLF in LF um und ändert beim Auschecken nichts. false lässt Zeilenenden unverändert.

interaction-error-attributes-advice = .gitattributes wird mit dem Repository eingecheckt und gilt für alle, die es klonen: * text=auto speichert Textdateien mit LF (Git erkennt, welche Dateien Text enthalten). eol=lf oder eol=crlf für ein Muster gibt diesen Dateien beim Auschecken überall das entsprechende Zeilenende; -text lässt sie unverändert. eol= und -text haben Vorrang vor core.autocrlf. Bei text=auto allein bestimmt weiterhin core.autocrlf die Zeilenenden beim Auschecken.

interaction-error-safecrlf-advice = core.safecrlf ist gesetzt, daher hat Git den Vorgang abgelehnt, statt nur zu warnen: Ändere core.autocrlf oder die .gitattributes-Regel der Datei, oder entferne core.safecrlf.

interaction-error-windows-certificates = Git for Windows prüft Zertifikate standardmäßig anhand einer eigenen Liste. Mit http.sslBackend = schannel verwendet es stattdessen den Windows-Zertifikatspeicher, in dem deine IT-Abteilung ihr Zertifikat hinterlegt (ein selbstsigniertes Serverzertifikat muss dort zuerst importiert werden; http.sslCAInfo gilt dann nicht mehr). Windows-Zertifikate verwenden setzt dies in deiner globalen Git-Konfiguration.

interaction-error-other-certificates = Füge die Zertifizierungsstelle zu den vertrauenswürdigen Stellen dieses Computers hinzu oder verweise mit http.sslCAInfo darauf. Das Abschalten von http.sslVerify würde jeden Server akzeptieren, auch einen gefälschten.

interaction-error-remote-keys = Das Repository liegt auf einem anderen Computer. Daher zählen dessen Schlüssel und SSH-Agent.

interaction-error-server = Der Server

interaction-error-trust-why = { $path } gehört einem anderen Benutzerkonto (von einem anderen Computer kopiert, auf einem anderswo formatierten Laufwerk oder einer Netzwerkfreigabe). Git arbeitet nicht in solchen Ordnern, da deren Konfiguration Programme unter deinem Konto ausführen könnte.

interaction-error-lock-why = Git behält { $lock } während Änderungen am Repository und entfernt sie anschließend. Sie ist noch vorhanden: Entweder arbeitet ein anderer Git-Prozess in diesem Repository (ein von git commit geöffneter Editor, eine IDE, ein Terminal), oder ein Prozess ist abgestürzt und hat sie hinterlassen.

interaction-error-tls-why = TLS meldete: { $detail }. Meist liegt dies an einem Firmennetzwerk oder Proxy, der HTTPS mit seiner eigenen Zertifizierungsstelle signiert, oder an einem Server mit selbstsigniertem Zertifikat.

interaction-error-ssh-why = { $who } hat keinen der von SSH angebotenen Schlüssel akzeptiert. Prüfe die Ausgabe von { $test } im Terminal. Lade deinen Schlüssel in den Agenten (ssh-add) oder hinterlege seinen öffentlichen Schlüssel (~/.ssh/id_ed25519.pub) in deinem Konto auf der Forge.

interaction-error-files = { $more ->
        [0] Dateien: { $files }.
       *[other] Dateien: { $files } und { $more } weitere.
    }

interaction-error-age-short = weniger als einer Minute

interaction-error-age-minute = { $count ->
        [one] { $count } Minute
       *[other] { $count } Minuten
    }

interaction-error-age-hour = { $count ->
        [one] { $count } Stunde
       *[other] { $count } Stunden
    }

interaction-error-age-day = { $count ->
        [one] { $count } Tag
       *[other] { $count } Tagen
    }

interaction-error-age-week = { $count ->
        [one] { $count } Woche
       *[other] { $count } Wochen
    }

interaction-error-age-month = { $count ->
        [one] { $count } Monat
       *[other] { $count } Monaten
    }

interaction-error-age-year = { $count ->
        [one] { $count } Jahr
       *[other] { $count } Jahren
    }

interaction-error-remove-lock = Verwaiste Sperrdatei entfernen

interaction-error-trust-folder = Diesem Ordner vertrauen

interaction-error-long-paths = Lange Pfade aktivieren

interaction-error-use-certificates = Windows-Zertifikate verwenden

interaction-error-fix = Beheben

interaction-error-not-set = derzeit nicht gesetzt

interaction-error-cannot-undo = Das Entfernen einer Sperrdatei kann nicht rückgängig gemacht werden

interaction-error-no-git = Auf diesem Computer läuft kein anderer Git-Prozess.

interaction-error-repo-config = der Konfiguration des Repositorys

interaction-error-autocrlf-unset = core.autocrlf ist hier nicht gesetzt, das entspricht false: Git lässt Zeilenenden unverändert, sofern .gitattributes nichts anderes festlegt.

interaction-error-confirm-add = Fügt { $line } zu { $file } hinzu. Rückgängig auf dieser Karte entfernt den Eintrag wieder.

interaction-error-confirm-set = Setzt { $line } in { $file } ({ $previous }). Rückgängig auf dieser Karte stellt den vorherigen Wert wieder her.

interaction-error-confirm-remove = Entfernt { $lock }, zuletzt vor { $age } geschrieben. Eine Sperrdatei enthält keine aufzubewahrenden Daten, daher gibt es kein Rückgängig. Ein Git-Prozess, der sie noch verwendet, würde fehlschlagen.

interaction-error-removed = { $lock } wurde entfernt.

interaction-error-undo-add = { $line } wurde wieder aus { $file } entfernt.

interaction-error-undo-value = { $key } wurde in { $file } wieder auf { $value } gesetzt.

interaction-error-undo-unset = { $key } wurde in { $file } wieder entfernt.

interaction-error-already-trusted = { $file } führt diesen Ordner bereits unter safe.directory auf. Wenn Git ihn weiterhin ablehnt, ist der geprüfte Pfad anders geschrieben (abschließender Schrägstrich, Groß-/Kleinschreibung, %(prefix)/-Form einer Netzwerkfreigabe). Vergleiche ihn mit Was Git gemeldet hat.

interaction-error-lock-gone = { $lock } ist inzwischen verschwunden: Der zugehörige Git-Prozess ist fertig, es gibt nichts mehr zu entfernen.

interaction-error-lock-age = { $lock } wurde zuletzt vor { $age } geschrieben.

interaction-error-process-check-failed = Es konnte nicht geprüft werden, ob Git läuft: { $error }.

interaction-error-local-wins = { $key } ist in { $there } auf { $value } gesetzt. Dies hat Vorrang vor { $file }: Ändere die Einstellung dort.

interaction-error-already-set = { $key } ist in { $file } bereits auf { $value } gesetzt, daran liegt es also nicht.

interaction-error-autocrlf-value = core.autocrlf ist hier auf { $value } gesetzt (in { $origin }).

interaction-error-autocrlf-error = core.autocrlf konnte nicht gelesen werden: { $error }.

interaction-error-no-attributes = Keine .gitattributes-Regel gilt für { $file }.

interaction-error-attributes-value = .gitattributes legt für { $file } fest: { $attributes }.

interaction-error-attributes-error = Die .gitattributes-Regeln für { $file } konnten nicht gelesen werden: { $error }.

interaction-error-current-value = derzeit { $value }

interaction-error-added = { $line } wurde zu { $file } hinzugefügt.

interaction-error-set = { $line } wurde in { $file } gesetzt.

interaction-error-running = Auf diesem Computer läuft Git: { $processes }. Falls ein Prozess in diesem Repository arbeitet, lasse ihn fertig werden (oder schließe den von ihm geöffneten Editor).

interaction-error-running-with-ours = Auf diesem Computer läuft Git: { $processes }. Einige Prozesse können zu gitcraft gehören und das Repository lesen. Falls ein Prozess in diesem Repository arbeitet, lasse ihn fertig werden (oder schließe den von ihm geöffneten Editor).

interaction-error-close = Schließen

interaction-error-looking = Wird genauer geprüft…

interaction-error-git-said = Was Git gemeldet hat

interaction-error-retry = Erneut versuchen

interaction-error-cancel = Abbrechen

interaction-error-working = Wird ausgeführt…

interaction-error-undo = Rückgängig

interaction-error-back = Zurück

interaction-error-undo-earlier = Dies rückgängig machen

interaction-error-look-error = Genauere Prüfung fehlgeschlagen: { $error }

interaction-error-earlier = Zuvor: { $what }

interaction-error-undo-stopped = Interner Fehler: Das Rückgängigmachen wurde vorzeitig beendet

interaction-error-check-stopped = Interner Fehler: Die Prüfung wurde vorzeitig beendet

interaction-error-undo-failed = Rückgängigmachen fehlgeschlagen: { $error }

interaction-home-inbox-heading = PULL REQUESTS FÜR DICH

interaction-home-ask-again = Alle Forges erneut abfragen (verbindet sich mit anderen Computern)

interaction-home-all-clear = Es wartet nichts auf dich: Es wurden keine Reviews von dir angefordert, und deine Pull Requests haben weder fehlgeschlagene Prüfungen noch ungelesene Kommentare.

interaction-home-fewer = Weniger anzeigen

interaction-home-unread = Nicht alles wurde gelesen: Details beim Darüberfahren

interaction-home-open-tab = Klicken, um den Request im Tab seines Repositorys zu öffnen

interaction-home-open-browser = Klicken, um den Request im Browser zu öffnen

interaction-home-pick-existing = Git-Repository öffnen

interaction-home-pick-new = Ordner für das neue Repository auswählen

interaction-home-open = Öffnen

interaction-home-open-description = Ein vorhandenes lokales Repository

interaction-home-create = Erstellen

interaction-home-create-description = Ein neues, leeres Repository

interaction-home-clone = Klonen

interaction-home-clone-description = Ein entferntes Repository kopieren

interaction-home-remote = Entfernt

interaction-home-remote-description = In WSL oder über SSH

interaction-home-scan = Ordner nach Repositorys durchsuchen…

interaction-home-practice = Git üben…

interaction-home-practice-tip = Echte Übungsrepositorys mit Zielen und Prüfungen

interaction-home-export-setup = Einrichtung exportieren…

interaction-home-import-setup = Einrichtung importieren…

interaction-home-app-menu = gitcraft zum Anwendungsmenü hinzufügen

interaction-home-git-missing = Git wurde nicht gefunden

interaction-home-git-install = gitcraft verwendet die Git-Kommandozeile. Installiere Git und stelle sicher, dass `git` im PATH liegt.

interaction-home-git-recheck = Erneut prüfen

interaction-home-git-download = Git herunterladen

interaction-home-filter = Zum Filtern tippen

interaction-home-recent = ZULETZT GEÖFFNET

interaction-home-remove = Aus Liste entfernen

interaction-home-dirty = Nicht committete Änderungen

interaction-home-window-drag = Ziehen, um das Fenster zu verschieben; zum Maximieren doppelklicken

interaction-home-minimize = Minimieren

interaction-home-maximize = Maximieren

interaction-home-restore = Verkleinern

interaction-home-close = Schließen

interaction-home-connecting = Verbindung mit { $place } wird hergestellt…

interaction-home-init-error = git init fehlgeschlagen: { $error }

interaction-home-no-match = Kein zuletzt geöffnetes Repository passt zu „{ $query }“

interaction-home-show-more = { $count } weitere anzeigen

interaction-home-ask-failed = { $count ->
        [one] Eine Forge konnte nicht abgefragt werden: Grund beim Darüberfahren
       *[other] { $count } Forges konnten nicht abgefragt werden: Grund beim Darüberfahren
    }

interaction-home-inbox-a11y = { $forge } { $noun } { $number }: { $title }, von { $author }, { $project }. { $reasons }

interaction-home-pr-draft-title = #{ $number } Entwurf · { $title }

interaction-home-pr-title = #{ $number } { $title }

interaction-home-window-grip = Fenstergriff. Eingabe maximiert oder stellt die Größe wieder her; zum Verschieben ziehen

interaction-settings-label-ai = KI

interaction-settings-label-accent-colour = Akzentfarbe

interaction-settings-label-add-gitcraft-to-an-agent = gitcraft zu einem Agenten hinzufügen

interaction-settings-label-after-success = Nach erfolgreichem Abschluss

interaction-settings-label-agents = Agenten

interaction-settings-label-agents-may-change-repositories = Agenten dürfen Repositorys ändern

interaction-settings-label-also-fold = Zusätzlich einklappen

interaction-settings-label-appearance = Darstellung

interaction-settings-label-applications-menu = Anwendungsmenü

interaction-settings-label-avatars = Profilbilder

interaction-settings-label-behaviour = Verhalten

interaction-settings-label-branch-column-width = Breite der Branch-Spalte

interaction-settings-label-changed-files = Geänderte Dateien

interaction-settings-label-changes-by-agents = Änderungen durch Agenten

interaction-settings-label-channel = Kanal

interaction-settings-label-check-now = Jetzt prüfen

interaction-settings-label-code-colours = Codefarben

interaction-settings-label-columns = Spalten

interaction-settings-label-commit-graph = Commit-Graph

interaction-settings-label-commit-prompt = Anweisung für Commit-Nachrichten

interaction-settings-label-commit-signing = Commit-Signatur

interaction-settings-label-conflict-editor = Konflikteditor

interaction-settings-label-corners = Ecken

interaction-settings-label-custom-command = Eigener Befehl

interaction-settings-label-custom-commands = Eigene Befehle

interaction-settings-label-default-shell = Standardshell

interaction-settings-label-diff-algorithms = Diff-Algorithmen

interaction-settings-label-diff-context = Diff-Kontext

interaction-settings-label-diff-layout = Diff-Anordnung

interaction-settings-label-diff-tool = Diff-Werkzeug

interaction-settings-label-diffs = Diffs

interaction-settings-label-diffs-and-files = Diffs und Dateien

interaction-settings-label-editor-command = Editorbefehl

interaction-settings-label-email = E-Mail

interaction-settings-label-explanatory-motion = Erklärende Animationen

interaction-settings-label-external-tools = Externe Werkzeuge

interaction-settings-label-fetch-in-the-background = Im Hintergrund abrufen

interaction-settings-label-fold-generated-files = Generierte Dateien einklappen

interaction-settings-label-folder = Ordner

interaction-settings-label-font-size = Schriftgröße

interaction-settings-label-forgejo-gitea-login = Forgejo-/Gitea-Anmeldung

interaction-settings-label-format = Format

interaction-settings-label-general = Allgemein

interaction-settings-label-git = Git

interaction-settings-label-git-author = Git-Autor

interaction-settings-label-git-file-tools = Git-Dateiwerkzeuge

interaction-settings-label-git-merges = Git-Merges

interaction-settings-label-graph-feedback = Rückmeldungen im Graphen

interaction-settings-label-https-sign-ins = HTTPS-Anmeldungen

interaction-settings-label-host-namespace = Host / Namensraum

interaction-settings-label-identities = Identitäten

interaction-settings-label-in-use = In Verwendung

interaction-settings-label-installed = Installiert

interaction-settings-label-keyboard-shortcuts = Tastenkürzel

interaction-settings-label-lane-colours = Spurfarben

interaction-settings-label-lanes = Spuren

interaction-settings-label-history-map = Verlaufskarte

interaction-settings-label-largest-diff-sent = Maximale gesendete Diff-Größe

interaction-settings-label-merge-tool = Merge-Werkzeug

interaction-settings-label-mergiraf = Mergiraf

interaction-settings-label-name = Name

interaction-settings-label-needs = Voraussetzungen

interaction-settings-label-network = Netzwerk

interaction-settings-label-new-expectation = Neue Vorgabe

interaction-settings-label-new-versions = Neue Versionen

interaction-settings-label-notifications = Benachrichtigungen

interaction-settings-label-offline = Offline

interaction-settings-label-outgoing-author-per-host = Autor beim Pushen je Host

interaction-settings-label-pinned = Festgelegte Version

interaction-settings-label-portable-mode = Portabler Modus

interaction-settings-label-previous-version = Vorherige Version

interaction-settings-label-profile = Profil

interaction-settings-label-profile-s-commit-signing = Commit-Signatur des Profils

interaction-settings-label-profile-s-connections = Verbindungen des Profils

interaction-settings-label-github-account = GitHub-Konto

interaction-settings-label-gitlab-account = GitLab-Konto

interaction-settings-label-program = Programm

interaction-settings-label-pull = Pull

interaction-settings-label-quiet-celebrations = Dezente Erfolgsbestätigung

interaction-settings-label-register-gitcraft = gitcraft registrieren

interaction-settings-label-remote-machines = Entfernte Computer

interaction-settings-label-repository-commands = Repository-Befehle

interaction-settings-label-resident-watcher = Hintergrundüberwachung

interaction-settings-label-review-prompt = Anweisung für Reviews

interaction-settings-label-ssh-private-key = Privater SSH-Schlüssel

interaction-settings-label-ssh-sign-ins = SSH-Anmeldungen

interaction-settings-label-shortened-branch-names = Gekürzte Branch-Namen

interaction-settings-label-sign-by-default = Standardmäßig signieren

interaction-settings-label-sign-ins = Anmeldungen

interaction-settings-label-signing = Signieren

interaction-settings-label-signing-key = Signaturschlüssel

interaction-settings-label-stale-branches = Veraltete Branches

interaction-settings-label-submodules = Submodule

interaction-settings-label-terminal = Terminal

interaction-settings-label-theme = Design

interaction-settings-label-tips = Tipps

interaction-settings-label-title-bar = Titelleiste

interaction-settings-label-tool = Werkzeug

interaction-settings-label-topology-navigation = Topologienavigation

interaction-settings-label-updates = Aktualisierungen

interaction-settings-label-variables = Variablen

interaction-settings-label-version = Version

interaction-settings-label-worktrees = Worktrees

interaction-settings-label-your-themes = Deine Designs

interaction-settings-label-zoom = Zoom

interaction-settings-label-settings = Einstellungen

interaction-settings-label-search-results = Suchergebnisse

interaction-settings-install = Installieren

interaction-settings-other-ways = Weitere Möglichkeiten

interaction-settings-not-installed = Nicht installiert

interaction-settings-mergiraf-download = Die neueste Mergiraf-Version für dieses System von codeberg.org in den gitcraft-Ordner herunterladen. Mergiraf bleibt unter GPL-3.0 lizenziert; gitcraft führt es lediglich aus.

interaction-settings-mergiraf-offer = Mergiraf-Lösung anbieten

interaction-settings-mergiraf-editor = Mergiraf löst Konflikte anhand der Codesyntax vieler Sprachen. Seine Lösung erscheint im Editor; gespeichert wird erst, nachdem du sie geprüft hast.

interaction-settings-mergiraf-every-merge = Bei jedem Git-Merge verwenden

interaction-settings-mergiraf-global = Git-Merges, Rebases und Cherry-Picks verwenden Mergiraf in allen Repositorys dieses Computers, auch im Terminal. So bleiben weniger Konflikte übrig (nicht in WSL oder über SSH, wo das dortige Git arbeitet). Setzt merge.mergiraf in deiner globalen Git-Konfiguration und ergänzt einen markierten Block in deiner globalen Attributdatei (außerdem merge.conflictStyle = diff3, falls nichts gesetzt ist). Abwählen entfernt diese Einträge wieder.

interaction-settings-celebration-motion = Kurzer visueller Effekt

interaction-settings-celebration-sound = Dezenter Erfolgston

interaction-settings-celebration-note = Optionale Bestätigung für den ersten Commit eines Repositorys, einen als Release markierten Tag oder einen abgeschlossenen Merge. Animationen berücksichtigen die Systemeinstellung.

interaction-settings-audio-unavailable = Audio nicht verfügbar

interaction-settings-retry-audio = Audio erneut versuchen

interaction-settings-same-tab = Im selben Tab öffnen

interaction-settings-same-tab-tip = Der Tab wechselt zum Worktree und zeigt dessen Branch. Darüber lässt sich auch eine Liste zum Wechseln öffnen. Zurückgelassene Terminals und Vorgänge laufen weiter; eine angefangene Commit-Nachricht bleibt erhalten.

interaction-settings-notify-when = Wenn ein längerer Vorgang im Hintergrund endet

interaction-settings-resident = gitcraft beim Schließen des Fensters weiterlaufen lassen

interaction-settings-resident-policy = Hält zuletzt verwendete Repositorys aktuell und meldet neue Reviews, fehlgeschlagene Prüfungen und Änderungen am Standardbranch. Verwendet dieses Profil; Offline- und Datentarifregeln gelten weiterhin.

interaction-settings-tray-ready = Symbol im Infobereich verfügbar. Verwende dort Anzeigen oder Beenden.

interaction-settings-tray-starting = Systemsymbol wird gestartet…

interaction-settings-remove-app = gitcraft entfernen

interaction-settings-add-app = gitcraft hinzufügen

interaction-settings-appimage-note = Startet dieses AppImage und verwendet es auch nach dem Ersetzen

interaction-settings-check-updates = Nach Aktualisierungen suchen

interaction-settings-pinned-tip = Diese Version ist festgelegt: Hebe die Festlegung auf, um nach Aktualisierungen zu suchen

interaction-settings-looking = Wird gesucht…

interaction-settings-newest = Dies ist die neueste Version

interaction-settings-updates-start = Bei jedem Start auf GitHub nach einer neuen Version suchen

interaction-settings-updates-download = Im Hintergrund herunterladen und beim Neustart installieren

interaction-settings-theme-scope = Jedes Profil hat sein eigenes Design; Akzentfarbe und Ecken gelten für alle.

interaction-settings-tabs-title = Tabs in der Titelleiste

interaction-settings-tabs-title-tip = Die Tabs ersetzen wie in einem Browser die Systemtitelleiste: Ziehe den freien Bereich daneben, um das Fenster zu verschieben, oder doppelklicke zum Maximieren. Die Schaltflächen zum Minimieren, Maximieren und Schließen stehen am Ende der Leiste.

interaction-settings-button-place = Position der Schaltfläche: in der Titelleiste oder im Fußbereich des linken oder rechten Repository-Bereichs. Ziehe die Schaltfläche selbst, um sie dort frei zu platzieren.

interaction-settings-vscode-use = Farbschema von VS Code verwenden

interaction-settings-vscode-tip = Färbt Code in Diffs und Blame wie in deinem Editor

interaction-settings-vscode-missing = Kein VS-Code-Design gefunden

interaction-settings-avatars-load = Von der Forge oder Gravatar laden

interaction-settings-avatars-tip = Bei GitHub-, Forgejo- und Gitea-Repositorys nennt die Commit-Liste das Konto des Autors; bei GitLab wird der Host anhand der E-Mail-Adresse abgefragt. Für andere Autoren wird ein MD5-Hash der E-Mail-Adresse an gravatar.com gesendet. Die Bilder werden auf dem Datenträger zwischengespeichert.

interaction-settings-unified = Vereinigt

interaction-settings-side-by-side = Nebeneinander

interaction-settings-around-changes = Um die Änderungen herum

interaction-settings-whole-file = Die ganze Datei

interaction-settings-folders = In Ordnern

interaction-settings-one-list = Eine Liste

interaction-settings-ref-transitions = Kurze Ref-Übergänge und flüssige Navigation

interaction-settings-reduced-motion-note = Berücksichtigt die Systemeinstellung für reduzierte Bewegung. Markierungen eingehender Änderungen bleiben ohne Animation lesbar.

interaction-settings-walk-topology = Graph-Topologie durchlaufen

interaction-settings-graph-sounds = Dezente Töne bei Merges und Spurwechseln

interaction-settings-fit-refs = An sichtbare Refs anpassen

interaction-settings-keep-end = Ende behalten (…xyz)

interaction-settings-keep-start = Anfang behalten (xyz…)

interaction-settings-columns-tip = Oder mit der rechten Maustaste auf den Graph-Kopf klicken

interaction-settings-author = Autor

interaction-settings-when = Zeitabstand

interaction-settings-date = Datum

interaction-settings-hash = Hash

interaction-settings-tests = Tests

interaction-settings-diff-below = Diffs unter dem Graphen anzeigen

interaction-settings-diff-below-tip = Der Diff eines Commits oder des Arbeitsverzeichnisses öffnet sich unter dem Graphen statt an dessen Stelle. Die Schaltfläche im Diff-Kopf schaltet diese Ansicht ebenfalls um.

interaction-settings-compact = Kompakter Graph

interaction-settings-history-map-large = Groß

interaction-settings-history-map-small = Klein

interaction-settings-history-map-hidden = Ausblenden

interaction-settings-fetch-off = 0 deaktiviert den Abruf

interaction-settings-offline = Offline-Modus

interaction-settings-metered = Hintergrundarbeit bei getakteter Verbindung pausieren

interaction-settings-submodules-update = Submodule aktuell halten

interaction-settings-submodules-tip = Nach Checkout, Pull, Merge oder Rebase in einem Repository mit Submodulen git submodule update --init --recursive ausführen, damit jedes Submodul auf dem nun verzeichneten Commit steht.

interaction-settings-days = { " " }Tage

interaction-settings-stale-tip = Ein lokaler Branch ohne Commit in diesem Zeitraum wird in der Seitenleiste als veraltet markiert und unter Veraltete oder gemergte Branches auswählen… angeboten.

interaction-settings-stale-off = 0 markiert keine

interaction-settings-editor-hint = Öffnet einen Ordner oder eine Datei

interaction-settings-editor-tip = Wird mit einem Ordner- oder Dateipfad aufgerufen, z. B. code, subl, idea

interaction-settings-mergiraf-intro = Löst Merge-Konflikte anhand der Codesyntax.

interaction-settings-git-tools-intro = gitcraft als Git-difftool und -mergetool verwenden.

interaction-settings-remote-intro = Repositorys in WSL oder über SSH führen Git auf dem dortigen Computer mit dessen Git-Konfiguration aus. Die obigen Einstellungen für die globale Git-Konfiguration dieses Computers sowie Autor und Signatur eines Profils gelten dort nicht.

interaction-settings-remember-hint = Mit „Verbindung merken“ gespeichert

interaction-settings-forget-logins = Gespeicherte Anmeldungen vergessen

interaction-settings-forget-tip = Entfernt alle von gitcraft gespeicherten SSH-Passwörter und Passphrasen aus dem Anmeldedatenspeicher des Systems

interaction-settings-system-default = Systemstandard

interaction-settings-identities-intro = Paare aus Name und E-Mail-Adresse, die du im Commit-Feld eines Repositorys übernehmen kannst. Sie werden in dessen eigener Konfiguration gesetzt und haben dort Vorrang vor dem Autor des Profils.

interaction-settings-work-hint = Arbeit

interaction-settings-name-hint = Name

interaction-settings-remove = Entfernen

interaction-settings-add-identity = Identität hinzufügen

interaction-settings-none-yet = Noch keine

interaction-settings-unpin = Festlegung aufheben

interaction-settings-unpin-tip = Gemäß den Aktualisierungseinstellungen wieder nach neuen Versionen suchen

interaction-settings-generated = Anfangs eingeklappt anzeigen

interaction-settings-generated-tip = In .gitattributes mit linguist-generated oder -diff markierte Dateien, Lockdateien (Cargo.lock, package-lock.json, yarn.lock…) und minimierte Dateien sind anfangs in Dateilisten und Diffs eingeklappt. Ein Klick öffnet sie.

interaction-settings-fold-hint = Eigene Glob-Muster

interaction-settings-fold-pattern-tip = Durch Kommas oder Leerzeichen getrennt. Ein Muster ohne / gilt für den Dateinamen, eines mit / für den ganzen Pfad. Dabei bleibt * innerhalb eines Ordners, ** erfasst Unterordner; ein abschließendes / erfasst alles in diesem Ordner.

interaction-settings-diff-default = Git-Standard für jeden Dateityp; im Diff-Kopf lässt sich ein Algorithmus auswählen

interaction-settings-forget = Vergessen

interaction-settings-diff-note = Ab jetzt gelesene Diffs verwenden die aufgeführten Einstellungen

interaction-settings-tips-show = Tipps anzeigen

interaction-settings-hints-again = Hinweise erneut anzeigen

interaction-settings-hints-again-tip = Bereits gezeigte Einführungshinweise werden noch einmal eingeblendet

interaction-settings-portable-folder = Einstellungen, offene Tabs, Profile und ihre Git-Konfigurationsdateien, der Bildcache, heruntergeladene Aktualisierungen und Mergiraf liegen hier neben gitcraft.

interaction-settings-portable-credentials = SSH-Anmeldungen im Anmeldedatenspeicher dieses Computers merken

interaction-settings-portable-credentials-note = Aus: SSH-Passwörter und Passphrasen werden nach einem Neustart erneut abgefragt. Bereits gespeicherte Einträge bleiben erhalten, bis du sie vergisst (Gespeicherte SSH-Anmeldungen vergessen, während diese Option aktiv ist).

interaction-settings-agent-register-intro = Führe einen dieser Befehle einmal aus; er fügt gitcraft für alle Projekte hinzu. Der Agent startet anschließend gitcraft mcp im bearbeiteten Repository und kann Graph, Status, Diffs, Blame, Konflikte, Builds und Pull Requests lesen.

interaction-settings-copy-command = Befehl kopieren

interaction-settings-agent-changes-intro = Jede Änderung ist ein mit einem Roboter markierter Schritt in der Rückgängig-Liste des Repositorys. Pushes, das Löschen eines Branches, Hard-Resets, das Entfernen eines Commits und das Vormerken einer konfliktbehafteten Datei warten auf deine Freigabe.

interaction-settings-agent-writes = Vormerken, committen, Branches anlegen, auschecken, zwischenspeichern und mehr

interaction-settings-agent-writes-tip = Jeder Vorgang läuft im Repository-Tab als mit einem Roboter markierter Schritt der Rückgängig-Liste: Ctrl+Z nimmt ihn zurück. Pushes, das Löschen eines Branches, Hard-Resets und das Entfernen eines Commits warten zuerst auf deine Freigabe. Ohne Häkchen dürfen Agenten nur lesen.

interaction-settings-agent-needs = Für Änderungen muss das Repository in einem Tab dieses Fensters geöffnet sein; Lesen funktioniert auch ohne offenen Tab

interaction-settings-finder-note = Historie in gitcraft und Blame in gitcraft erscheinen unter Schnellaktionen im Dateimenü des Finders, möglicherweise erst nach erneuter Anmeldung.

interaction-settings-files-note = Historie in gitcraft und Blame in gitcraft erscheinen unter Skripte im Dateimenü von Dateien. Dolphin erhält diese Aktionen aus den .deb- und .rpm-Paketen.

interaction-settings-remove-file-menu = Historie und Blame entfernen

interaction-settings-add-file-menu = Historie und Blame hinzufügen

interaction-settings-open-page = Diese Seite öffnen

interaction-settings-clear = Leeren (Esc)

interaction-settings-offline-tip = Nichts greift von selbst auf das Netzwerk zu (Hintergrundabruf, Profilbilder, Aktualisierungssuche sowie Build- und Pull-Request-Abfragen). Abrufen, Pull, Push und ähnliche Aktionen erklären, warum sie nicht laufen, statt auf ein nicht verfügbares Netzwerk zu warten.

interaction-settings-metered-tip = Wenn das System eine getaktete Verbindung meldet (Windows: getaktetes oder Roaming-Netzwerk; Linux: NetworkManager), pausieren Hintergrundabruf, Profilbilder, Aktualisierungssuche und Downloads sowie Build- und Pull-Request-Abfragen. Repositorys über SSH rufen weiterhin über das Netzwerk des entfernten Computers ab. Von dir angeforderte Aktionen laufen weiter.

interaction-settings-tips-tooltip = Eine „Schon gewusst?“-Zeile unter dem Graphen und ein einzeiliger Hinweis beim ersten Ausführen einer Aktion mit Tastenkürzel

interaction-settings-mergiraf-version = { $version } (von gitcraft heruntergeladen)

interaction-settings-tray-fallback = Infobereich nicht verfügbar: { $why }. Über den Programmstarter erneut öffnen; über das Tab-Menü oder gitcraft --quit beenden.

interaction-settings-update-channel = Sucht auf GitHub nach einer neueren Version im Kanal { $channel }

interaction-settings-update-found = gitcraft { $version } ist verfügbar: siehe Leiste oben

interaction-settings-network-paused = { $reason }: Hintergrundarbeit pausiert.

interaction-settings-forward = Zu { $version } vorwärts wechseln

interaction-settings-back = Zu { $version } zurückkehren

interaction-settings-forward-tip = Startet gitcraft { $version }, die beim Zurückkehren aufbewahrte neuere Version. Offene Tabs bleiben erhalten und Aktualisierungen werden wieder angeboten.

interaction-settings-back-tip = Startet die bei der letzten Aktualisierung aufbewahrte Version { $version }. Offene Tabs bleiben erhalten. Bis zum Aufheben der Festlegung werden keine Aktualisierungen angeboten.

interaction-settings-staying = gitcraft { $version } bleibt festgelegt

interaction-settings-file-menu-error = Änderung fehlgeschlagen: { $error }

interaction-settings-open-page-a11y = Seite { $page } öffnen

interaction-settings-hints-seen = { $count ->
        [one] { $count } Hinweis gesehen
       *[other] { $count } Hinweise gesehen
    }

interaction-settings-vscode-dark = { $theme } ist dunkel: vorübergehend gitcraft-Farben

interaction-settings-vscode-light = { $theme } ist hell: vorübergehend gitcraft-Farben

interaction-settings-search-matches = { $count ->
        [0] Keine Einstellung passt zu „{ $query }“.
        [one] Eine Einstellung passt zu „{ $query }“.
       *[other] { $count } Einstellungen passen zu „{ $query }“.
    }

interaction-settings-search = Suchen

interaction-tools-external-intro = „Im Diff-Werkzeug öffnen“ und „Im Merge-Werkzeug lösen“ (im Kontextmenü einer Datei und im Konflikteditor) starten eines dieser Programme und aktualisieren die Ansicht nach dem Schließen. In WSL verwendet eine Voreinstellung das Windows-Programm und übergibt Dateien über \\wsl.localhost. Über SSH läuft das Werkzeug auf dem entfernten Computer und muss dort installiert sein.

interaction-tools-git-tool = Wie in Git konfiguriert ({ $key })

interaction-tools-diff-fallback = Das Werkzeug aus diff.tool in deiner Git-Konfiguration, ersatzweise aus merge.tool

interaction-tools-merge-fallback = Das Werkzeug aus merge.tool in deiner Git-Konfiguration

interaction-tools-program-help = Das Programm auf diesem Computer, falls es nicht automatisch gefunden wird (über PATH oder unter Windows und für WSL-Repositorys in Program Files, wo die Windows-.exe verwendet wird). Über SSH wird diese Angabe nicht verwendet: Git auf dem entfernten Computer findet das Werkzeug über mergetool.<tool>.path.

interaction-tools-program-hint = Automatisch gefunden oder vollständiger Pfad zu { $program }

interaction-tools-off = Aus

interaction-tools-custom = Eigener Befehl

interaction-tools-no-tool = kein Werkzeug

interaction-tools-your-command = dein Befehl

interaction-tools-ai-intro = Die Funkeln-Schaltfläche im Commit-Feld lässt ein bereits vorhandenes KI-Kommandozeilenwerkzeug eine Commit-Nachricht schreiben. „Diesen Branch prüfen“ im Branch-Menü fordert ein Review an. Das Werkzeug läuft mit seiner eigenen Anmeldung auf dem Computer des Repositorys (hier, in WSL oder über SSH); gitcraft speichert keinen API-Schlüssel. Für eine Nachricht erhält es die vorgemerkten Änderungen und die letzten Commit-Zusammenfassungen, für ein Review die Commits und Änderungen des Branches, jeweils mit der untenstehenden Anweisung.

interaction-tools-off-choice = Aus

interaction-tools-not-found = { $tool } — auf diesem Computer nicht gefunden

interaction-tools-looking = Werkzeuge auf diesem Computer werden gesucht…

interaction-tools-none-found = Weder claude noch codex noch gh copilot ist im PATH dieses Computers vorhanden

interaction-tools-found = Auf diesem Computer: { $tools }

interaction-tools-again = Erneut suchen

interaction-tools-reads-prompt = Liest die Anweisung und gibt die Antwort aus

interaction-tools-custom-help = Wird mit sh (unter Windows mit cmd) im Repository-Ordner auf dessen Computer ausgeführt. Die Anweisung wird über die Standardeingabe übergeben; die Ausgabe ist die Antwort.

interaction-tools-off-until = Ausgeschaltet, bis ein Befehl festgelegt ist

interaction-tools-rest-named = Übrige Dateien werden mit ihren Zeilenzahlen aufgeführt

interaction-tools-conventions = { "{conventions}" } beschreibt den Stil der letzten Commit-Zusammenfassungen des Repositorys (Conventional Commits, wenn die meisten diesem Stil folgen); { "{left_out}" } listet die Dateien auf, deren Diff nicht mehr hineinpasste.

interaction-tools-restore = Standard wiederherstellen

interaction-tools-no-diff = Kein { "{diff}" }: Die Änderungen werden am Ende angefügt

interaction-tools-ssh-key = ~/.ssh/id_ed25519.pub oder key::ssh-ed25519 …

interaction-tools-certificate = Zertifikats-ID

interaction-tools-key-id = Schlüssel-ID oder Fingerabdruck

interaction-tools-identity = Leer: aus deiner Identität gewählt

interaction-tools-key-help = user.signingkey; bei leerem Feld wählt Git einen Schlüssel anhand deiner Identität

interaction-tools-path = Leer: das Programm im PATH

interaction-tools-program = { $key }; bei leerem Feld wird { $program } aus dem PATH ausgeführt

interaction-tools-commits = Commits

interaction-tools-tags = Tags

interaction-tools-tag-help = tag.gpgSign: annotierte Tags

interaction-tools-global = Deine globale Git-Konfiguration auf diesem Computer. Die eigene Konfiguration eines Repositorys oder ein Profil mit eigenen Signatur-Einstellungen kann sie überschreiben. Repositorys in WSL oder über SSH verwenden die Konfiguration des jeweiligen Computers.

interaction-tools-profile-override = Das Profil „{ $profile }“ verwendet eigene Signatur-Einstellungen (Einstellungen → Profil). Solange es aktiv ist, gelten die hier festgelegten Werte nicht.

interaction-preferences-browse = Designs durchsuchen, eigene importieren…

interaction-preferences-all = Alle

interaction-preferences-dark = Dunkel

interaction-preferences-light = Hell

interaction-preferences-own = Vorgabe des Designs

interaction-preferences-any = Beliebige Farbe

interaction-preferences-your-accent = Deine Farbe, unabhängig vom Design

interaction-preferences-square = Eckig

interaction-preferences-as-theme = Wie im Design

interaction-preferences-your-themes = VS Code, Base16 oder gitcraft-eigene Designs

interaction-preferences-import = Design-Datei importieren…

interaction-preferences-import-help = Ein VS-Code-Farbdesign (.json, etwa aus dem Design-Ordner einer Erweiterung), ein Base16- oder Base24-Schema (.yaml) oder ein von gitcraft gespeichertes Design. Es wird in den Design-Ordner kopiert und ausgewählt.

interaction-preferences-import-title = Design importieren

interaction-preferences-theme-files = Design-Dateien

interaction-preferences-copy = Kopie zum Bearbeiten speichern

interaction-preferences-copy-help = Speichert dieses Design mit allen Farben als Datei im Design-Ordner und verwendet es. Bearbeite die Datei in einem beliebigen Editor; gitcraft übernimmt die Änderungen beim Speichern.

interaction-preferences-open-folder = Design-Ordner öffnen

interaction-preferences-more = Weitere Designs:

interaction-preferences-vscode = VS-Code-Designs

interaction-preferences-base16 = Base16-Schemata

interaction-preferences-count = { $count ->
        [one] { $count } Design
       *[other] { $count } Designs
    }

interaction-preferences-imported = Importiert als { $file }

interaction-preferences-not-imported = Nicht importiert: { $error }

interaction-preferences-saved = Gespeichert als { $file }

interaction-preferences-not-saved = Nicht gespeichert: { $error }

interaction-preferences-colour = Farbe { $hex }

interaction-preferences-group-dark = Dunkel

interaction-preferences-group-light = Hell

interaction-preferences-group-yours = Deine Designs

interaction-preferences-group-editor = Dein Editor

interaction-preferences-commands-intro = Eigene Befehle im Menü eines Commits, Branches oder einer Datei sowie in der Befehlspalette. Sie laufen mit sh im Repository-Ordner auf dessen Computer (hier, in WSL oder über SSH). Bei Ausgabe als Kurzmeldung läuft ein Befehl unbeaufsichtigt: Weder Editor noch Passwortabfrage können antworten. Wähle Terminal für Befehle mit Eingaben oder längerer Laufzeit.

interaction-preferences-variables-intro = Werden für jeden Befehl gesetzt. Verwende sie als Shell-Variablen in doppelten Anführungszeichen: "$FILE". Ihre Werte werden nie in die Befehlszeile eingefügt. So bleibt auch ein Name mit Leerzeichen, Anführungszeichen oder $(…) ein einziges Wort.

interaction-preferences-repo-intro = Ein Repository kann eigene Befehle in .gitcraft/commands.json mitbringen. Sie werden angeboten, sobald du die Datei gelesen und ihr vertraut hast. Bei jeder Änderung wirst du erneut gefragt.

interaction-preferences-add-command = Befehl hinzufügen

interaction-preferences-none = Noch keine

interaction-preferences-name = Name

interaction-preferences-remove = Entfernen

interaction-preferences-up = Nach oben

interaction-preferences-confirm = Vor dem Ausführen nachfragen

interaction-preferences-add-prompt = Abfrage hinzufügen

interaction-preferences-question = Frage

interaction-preferences-default = Vorgabe

interaction-preferences-remove-prompt = Abfrage entfernen

interaction-preferences-forget = Vergessen

interaction-preferences-forget-help = Die Befehle werden erst nach erneutem Vertrauen wieder angeboten

interaction-preferences-none-trusted = Den Befehlen keines Repositorys wird vertraut

interaction-preferences-output = Ausgabe: { $destination }

interaction-preferences-problem = Erst nach Korrektur verfügbar: { $problem }

interaction-preferences-commit-menu = Commit-Menü

interaction-preferences-branch-menu = Branch-Menü

interaction-preferences-file-menu = Dateimenü

interaction-preferences-palette = Befehlspalette

interaction-preferences-toast = Kurzmeldung

interaction-preferences-terminal = Terminal

interaction-preferences-text = Text

interaction-preferences-branch = Branch

interaction-preferences-variable-sha = vollständiger Commit-Hash (HEAD außerhalb eines Commit-Menüs)

interaction-preferences-variable-short_sha = die ersten 8 Zeichen davon

interaction-preferences-variable-branch = der Branch aus dem Menü (origin/x bei entfernten Branches), dem Commit-Abzeichen oder sonst der ausgecheckte Branch

interaction-preferences-variable-remote = Remote dieses Branches: bei entfernten Branches deren eigenes, bei lokalen das des Upstreams, sonst origin

interaction-preferences-variable-file = Dateipfad relativ zum Repository (nur im Dateimenü)

interaction-preferences-variable-repo = Repository-Ordner auf dessen Computer

interaction-accounts-profiles-intro = Jedes Profil hat eigene Tabs, zuletzt verwendete Repositorys, ein Design, einen Git-Autor und eigene Commit-Signaturen. Die anderen Seiten gelten gemeinsam. Beim Wechsel werden die Tabs dieses Profils geschlossen und die des anderen geöffnet.

interaction-accounts-new = Neu

interaction-accounts-new-help = Ein neues Profil ohne Tabs erstellen und dorthin wechseln

interaction-accounts-duplicate = Duplizieren

interaction-accounts-duplicate-help = Eine Kopie der Einstellungen dieses Profils ohne dessen Tabs erstellen und dorthin wechseln

interaction-accounts-work = Arbeit

interaction-accounts-appearance = Weitere Optionen auf der Seite „Darstellung“

interaction-accounts-author-intro = Commits aus gitcraft verwenden diesen Autor. Leer: wie in deiner globalen Git-Konfiguration (grau angezeigt). Eigene Werte für user.name oder user.email eines Repositorys (git config --local oder „Committen als…“ im Commit-Feld) bleiben erhalten: Die Repository-Konfiguration hat Vorrang vor dem Profil. Ein Repository in WSL oder über SSH verwendet stattdessen die Git-Konfiguration seines Computers.

interaction-accounts-host-intro = Die Push-Vorabprüfung vergleicht ausgehende Autoren mit diesen Vorgaben. Verwende einen Host (github.com) oder Host/Namensraum (github.com/company). Der längste passende Namensraum hat Vorrang. Diese Regeln ändern die Git-Konfiguration des Repositorys nicht.

interaction-accounts-author-name = Name des Autors

interaction-accounts-remove = Entfernen

interaction-accounts-add-rule = Autorenregel für einen Host hinzufügen

interaction-accounts-global = Wie in deiner globalen Git-Konfiguration

interaction-accounts-signing-page = Auf der Seite „Commit-Signatur“ festgelegt

interaction-accounts-just-profile = Nur für dieses Profil

interaction-accounts-signing-note = Wird im Profil gespeichert und hat Vorrang vor deiner globalen Git-Konfiguration; leere Felder lassen deren Werte unverändert. Die eigene Konfiguration eines Repositorys kann diese Werte weiterhin überschreiben.

interaction-accounts-delete-it = Löschen bestätigen

interaction-accounts-keep = Behalten

interaction-accounts-delete = Löschen

interaction-accounts-delete-help = Löscht dieses Profil und seine Tab-Liste; gitcraft wechselt zu einem anderen Profil

interaction-accounts-only = Das einzige Profil

interaction-accounts-unset = { $key }, nicht festgelegt

interaction-accounts-old-git = Dieses Git ({ $version }) ist älter als 2.32 und ignoriert die Git-Einstellungen eines Profils: Der oben festgelegte Autor und die Signatur werden nicht verwendet. Aktualisiere Git, um sie zu nutzen.

interaction-accounts-connections-intro = Wähle die Identität für Pushes und Reviews. Leere Kontonamen verwenden das übliche Konto der CLI. Diese Auswahl gilt für gitcraft-Befehle, ohne das global aktive Konto einer CLI zu wechseln. Git in WSL oder über SSH verwendet weiterhin die Schlüssel und Zugangsdaten des jeweiligen Computers; Forge-Anfragen laufen hier mit dem Konto dieses Profils.

interaction-accounts-ssh-config = Wie in deiner SSH-Konfiguration

interaction-accounts-browse = Durchsuchen…

interaction-accounts-ssh-policy = Ein absoluter Pfad auf diesem Computer, unabhängig vom Schlüssel für Commit-Signaturen. Verbindungen authentifizieren sich direkt mit dieser Schlüsseldatei; gemeinsame SSH-Master, Agent-Identitäten und Zertifikate werden nicht ersatzweise verwendet. Verschlüsselte Schlüssel können ihre Passphrase abfragen. Andere IdentityFile-/CertificateFile-Einträge des Hosts werden abgewiesen. Ein eigenes core.sshCommand des Repositorys hat weiterhin Vorrang.

interaction-accounts-tea-usual = Übliche tea-Anmeldung für diesen Server

interaction-accounts-https-server = HTTPS-Server

interaction-accounts-tea-policy = Der Anmeldename aus tea login add --name …. Eine ausgewählte Anmeldung wird nur für ihren eigenen HTTPS-Server verwendet, ohne auf ein anderes Konto zurückzufallen.

interaction-accounts-cli-usual = Übliches Konto der CLI

interaction-accounts-server = Server

interaction-accounts-config-folder = Konfigurationsordner des Kontos (optional)

interaction-accounts-normal-folder = Üblicher Konfigurationsordner der CLI

interaction-accounts-gh-policy = gh wählt dieses benannte, angemeldete Konto direkt aus. Ein separater Ordner ist optional.

interaction-accounts-glab-policy = glab speichert in einem Konfigurationsordner ein Konto je Server. Wähle für ein zweites Konto auf demselben Server einen eigenen Ordner und melde dich mit entsprechend gesetztem GLAB_CONFIG_DIR an. gitcraft prüft den Benutzernamen vor dem Senden von Änderungen.

interaction-accounts-copy-login = Anmeldebefehl kopieren

interaction-accounts-checking = Wird geprüft…

interaction-accounts-check-account = Konto prüfen

interaction-accounts-https-intro = Prüfe den wirksamen Helper und das gespeicherte Konto für jedes HTTPS-Remote. Geheimnisse werden nie angezeigt. Ein Zugangsdaten-Speicher kann mit anderen Profilen und Anwendungen geteilt werden.

interaction-accounts-doctor-intro = Prüfe den tatsächlichen Verbindungsweg eines Repositorys einschließlich Proxys, eigener Zertifizierungsstellen und des ausgewählten Profils. SSH- und WSL-Repositorys werden auf ihrem eigenen Computer geprüft. Die Prüfungen fragen keine Anmeldung ab.

interaction-accounts-choose-repo = Repository auswählen

interaction-accounts-open-repo = Öffne ein Repository oder wähle eines aus den zuletzt verwendeten Repositorys dieses Profils.

interaction-accounts-inspect-routes = Verbindungswege und Remotes untersuchen

interaction-accounts-choose-remote = Remote auswählen

interaction-accounts-inspect-helper = Helper und Konto untersuchen

interaction-accounts-no-account = Es wurde kein gespeichertes Konto geprüft, oder der Helper hat ohne Rückfrage keines geliefert.

interaction-accounts-sign-out = Abmelden / Konto wechseln…

interaction-accounts-reject-help = Führt git credential reject für diese Remote-URL unter Beachtung von credential.useHttpPath aus. Ein gemeinsam genutzter Helper kann das Konto dieses Hosts auch für andere Anwendungen entfernen.

interaction-accounts-forget-login = Diese Anmeldung vergessen

interaction-accounts-keep-login = Behalten

interaction-accounts-test = Verbindung prüfen

interaction-accounts-cancel = Prüfung abbrechen

interaction-accounts-stored-account = Gespeichertes Konto: { $account }

interaction-accounts-doctor = Verbindungsdiagnose

interaction-accounts-https-accounts = HTTPS-Konten

interaction-accounts-repo-network = Repository-Netzwerk

interaction-accounts-secondary = Diese LFS-/sekundäre Anmeldung ist von der fehlgeschlagenen Git-Operation getrennt. Untersuche oder vergiss nur den hier ausdrücklich ausgewählten Endpunkt, wähle dessen Konto unter Profilverbindungen oder in deiner Zugangsdatenverwaltung und starte die Operation erneut. Es wurde kein automatischer Wiederholungsversuch erlaubt.

interaction-accounts-working = Wird ausgeführt…

interaction-accounts-stopped = Verbindungsprüfung beendet

interaction-accounts-unchanged = Es wurde keine Konfiguration geändert.

interaction-accounts-rejected = Die wirksamen Zugangsdaten-Helper dieses Repositorys wurden aufgefordert, die ausgewählte HTTPS-Anmeldung zu vergessen. Bei der nächsten Netzwerkoperation ist eine erneute Anmeldung möglich. Im Profil ausgewählte benannte Forge-Konten müssen unter Profilverbindungen geändert werden.

interaction-accounts-invoked = Von Git für diese Abfrage tatsächlich aufgerufene Helper (in Reihenfolge):

interaction-accounts-none-invoked = keine aufgerufen

interaction-accounts-cancelled = Prüfung abgebrochen

interaction-accounts-last-helper = Letzter konfigurierter Helper mit passender URL:

interaction-accounts-reset = Helper-Kette zurücksetzen

interaction-accounts-custom-helper = Eigener oder Profil-Helper (Befehl und Argumente ausgeblendet)

interaction-accounts-none-configured = keiner konfiguriert

interaction-presentation-settings = Einstellungen

interaction-presentation-palette = Befehlspalette

interaction-presentation-theme = Design

interaction-presentation-manual = Handbuch

interaction-presentation-title-bar = Titelleiste

interaction-presentation-bottom-left = Unten links

interaction-presentation-bottom-right = Unten rechts

interaction-presentation-move = Verschieben nach (oder ziehen)

interaction-presentation-manual-tip = Handbuch und Tastenkürzel

interaction-presentation-lane-theme = Farben des Designs

interaction-presentation-lane-classic = Klassisch

interaction-presentation-lane-colorblind = Für Farbenblindheit geeignet

interaction-presentation-releases = Main (Veröffentlichungen)

interaction-presentation-dev = Dev (ein Build jeder Änderung)

interaction-presentation-busy = Eine andere Operation wird ausgeführt

interaction-preview-theme = Die Farben des ganzen Fensters: Tabs, Bereiche, Graph, Diffs und Terminal. Zeige auf ein Design, um es hier zuerst zu sehen.

interaction-preview-accent = Schaltflächen, Auswahl, fokussierte Felder und Links. Deine eigene Farbe oder die Vorgabe des Designs.

interaction-preview-corners = Wie stark Schaltflächen, Felder, Abzeichen und Bereiche abgerundet sind.

interaction-preview-code = Code in Diffs und Blame, eingefärbt wie in deinem Editor.

interaction-preview-avatars = Neben dem Autor jedes Commits im Graphen und in den Details.

interaction-preview-diff-layout = Wie die Änderungen einer Datei angezeigt werden: alter und neuer Stand in einer Spalte oder nebeneinander.

interaction-preview-context = Nur die Zeilen um jede Änderung oder die ganze Datei mit den Änderungen an ihrer Position.

interaction-preview-files = Die geänderten Dateien eines Commits oder des Arbeitsverzeichnisses.

interaction-preview-columns = Die Spalten rechts neben jeder Commit-Beschreibung. Ihre Breite lässt sich durch Ziehen im Graph-Kopf ändern.

interaction-preview-lanes = Der Abstand zwischen den Spuren des Graphen. Kompakte Spuren halten auch einen verzweigten Verlauf schmal.

interaction-preview-lane-colours = Die Farbe jeder Spur des Graphen und ihrer Abzeichen.

interaction-preview-terminal = Das integrierte Terminal mit den Farben des Designs.

interaction-preview-heading = VORSCHAU

interaction-preview-refs = Der Platz links vom Graphen für Branch- und Tag-Abzeichen: { $width } px. Zu lange Namen behalten { $part ->
        [end] ihr Ende (…xyz)
       *[start] ihren Anfang (xyz…)
    }. Ziehe die Spaltenkante im Graph-Kopf, um die Breite dort zu ändern.

interaction-preview-pull-merge = Wenn sich sowohl dein Branch als auch sein Remote weiterentwickelt haben, führt „Pull“ in der Werkzeugleiste Folgendes aus: ein Fast-forward, wenn möglich, sonst ein Merge.

interaction-preview-pull-fastforwardonly = Wenn sich sowohl dein Branch als auch sein Remote weiterentwickelt haben, führt „Pull“ in der Werkzeugleiste Folgendes aus: ausschließlich ein Fast-forward.

interaction-preview-pull-rebase = Wenn sich sowohl dein Branch als auch sein Remote weiterentwickelt haben, führt „Pull“ in der Werkzeugleiste Folgendes aus: ein Rebase.

interaction-preview-push = Pushen

interaction-preview-branches = BRANCHES

interaction-preview-gallery = Design-Galerie

interaction-preview-merge-tab = fix/tabs zusammenführen

interaction-preview-settings-previews = Vorschauen in den Einstellungen

interaction-preview-tabs-scroll = Tabs scrollen

interaction-preview-message = Commit-Nachricht

interaction-preview-commit = Committen

interaction-preview-summary = Zusammenfassung

interaction-preview-radii = { $small } · { $medium } · { $large } px

interaction-preview-mock-summary-1 = Einstellungen mit Vorschau daneben

interaction-preview-mock-summary-2 = Pull Request #212 aus fix/tab-overflow zusammenführen

interaction-preview-mock-summary-3 = Design-Galerie mit Live-Vorschaubildern

interaction-preview-mock-summary-4 = Bei vielen Tabs kann gescrollt werden

interaction-preview-mock-summary-5 = Version 0.9.0 veröffentlichen

interaction-preview-mock-summary-6 = Base16-Farbschemata einlesen

interaction-preview-mock-summary-7 = Erster Commit

interaction-preview-mock-when-1 = vor 5 Minuten

interaction-preview-mock-when-2 = vor 2 Stunden

interaction-preview-mock-when-3 = gestern

interaction-preview-mock-when-4 = vor 2 Tagen

interaction-preview-mock-when-5 = letzte Woche

interaction-preview-mock-when-6 = vor 2 Wochen

interaction-preview-mock-when-7 = vor einem Monat

interaction-preview-mock-date = { $date } um { $time }

interaction-preview-refs-header = BRANCH / TAG

interaction-preview-graph = GRAPH

interaction-preview-description = BESCHREIBUNG

interaction-preview-commit-header = COMMIT

interaction-preview-author = AUTOR

interaction-preview-when = ZEIT

interaction-preview-date = DATUM

interaction-preview-no-columns = Keine Spalten: Die Beschreibungen nutzen die gesamte Breite

interaction-preview-standard = Standard

interaction-preview-compact = Kompakt

interaction-preview-refs-width = { $width } px

interaction-preview-lane-distance = { $name } · { $width } px Abstand

interaction-preview-terminal-theme = Design-Vorschauen

interaction-preview-terminal-merge = fix/tab-overflow zusammenführen

interaction-preview-merge = Merge

interaction-preview-merge-dot = Merge

interaction-preview-theirs = entfernt

interaction-preview-yours = lokal

interaction-preview-ff = Nur Fast-forward

interaction-preview-rebase = Rebase

interaction-preview-yours-new = lokal, neu

interaction-preview-merge-note = Ein Merge führt beide zusammen

interaction-preview-ff-note = Hält an und ändert nichts

interaction-preview-rebase-note = Deine Commits auf dem entfernten Stand

interaction-preview-ff-all = Wenn sich nur das Remote weiterentwickelt hat, verschiebt jede Variante deinen Branch per Fast-forward dorthin.

interaction-preview-code-own = gitcraft-eigene Codefarben

interaction-preview-no-vscode = Kein VS-Code-Design gefunden: gitcraft-eigene Farben

interaction-preview-initials = Initialen

interaction-preview-pictures = Bilder

interaction-preview-unified = Vereint

interaction-preview-side = Nebeneinander

interaction-preview-around = Um die Änderungen

interaction-preview-whole = Die ganze Datei

interaction-preview-folders = In Ordnern

interaction-preview-list = Eine Liste

interaction-preview-code-editor = Eingefärbt wie in { $theme }

interaction-preview-code-mismatch = { $theme } ist { $mode ->
        [dark] dunkel
       *[light] hell
    }; vorübergehend gitcraft-eigene Farben

interaction-preview-unchanged = … 120 unveränderte Zeilen

interaction-dialogs-agent = { $agent } möchte Folgendes tun:

interaction-dialogs-repo = In { $repository }

interaction-dialogs-ghost = Vorschau der Auswirkungen

interaction-dialogs-leaving = Wird verlassen: { $commit }

interaction-dialogs-commands = Befehle:

interaction-dialogs-denied = Ohne Antwort wird die Anfrage in { $remaining } automatisch abgelehnt. Esc lehnt ab.

interaction-dialogs-approve = Genehmigen

interaction-dialogs-deny = Ablehnen

interaction-dialogs-trust-host = Diesem Host vertrauen?

interaction-dialogs-sign-in = Anmelden

interaction-dialogs-forgotten = Das gespeicherte Passwort wurde nicht akzeptiert und vergessen.

interaction-dialogs-remember = Verbindung merken

interaction-dialogs-portable = Nach einem Neustart wird erneut gefragt: Diese portable Kopie verwendet keinen Zugangsdaten-Speicher (Einstellungen → Allgemein).

interaction-dialogs-cancel = Abbrechen

interaction-dialogs-trust = Vertrauen und verbinden

interaction-dialogs-ok = OK

interaction-dialogs-remember-hint = Wird verschlüsselt in { $store } gespeichert, damit nach einem Neustart nicht erneut gefragt wird. Entfernen über { $palette }: Gespeicherte SSH-Anmeldungen vergessen.

interaction-dialogs-store-mac = dem macOS-Schlüsselbund

interaction-dialogs-store-win = der Windows-Anmeldeinformationsverwaltung

interaction-dialogs-store-linux = deinem Schlüsselbund (Secret Service: GNOME Keyring, KWallet)

interaction-dialogs-collecting = Diagnosedaten werden noch gesammelt

interaction-dialogs-collect = Diagnosedaten werden gesammelt (git, gh, glab und tea werden abgefragt)…

interaction-dialogs-copied = Diagnosedaten lokal kopiert. Prüfe den Bericht und entferne private Angaben, bevor du ein Issue öffnest.

interaction-dialogs-failed = Sammeln der Diagnosedaten fehlgeschlagen

interaction-dialogs-review = Diagnosedaten lokal prüfen

interaction-dialogs-review-help = Es wurde nichts gesendet. Prüfe den Inhalt und entferne private Angaben, auch aus Panic-Meldungen. Beim Öffnen des Issues wird dieser bearbeitete Bericht in der URL an GitHub gesendet; du kannst auch nur die lokale Zwischenablagekopie behalten.

interaction-dialogs-copy-reviewed = Geprüfte Diagnosedaten kopieren

interaction-dialogs-open-reviewed = Issue mit geprüften Diagnosedaten öffnen

interaction-dialogs-keep-local = Lokal behalten und schließen

interaction-dialogs-update-state = gitcraft { $version } { $state ->
        [ready] wurde heruntergeladen und ist bereit zur Installation
       *[out] ist verfügbar
    } (du verwendest { $current }).

interaction-dialogs-not-now = Nicht jetzt: beim nächsten Start erneut fragen

interaction-dialogs-skip = Diese Version überspringen

interaction-dialogs-release-notes = Versionshinweise

interaction-dialogs-update-now = Jetzt aktualisieren

interaction-dialogs-restart = gitcraft mit der neuen Version neu starten; offene Tabs bleiben erhalten

interaction-dialogs-download = Herunterladen

interaction-dialogs-release-page = Veröffentlichungsseite öffnen

interaction-dialogs-go-back = Zurückwechseln fehlgeschlagen: { $error }

interaction-palette-new-tab = Neuer Tab

interaction-palette-reopen = Geschlossenen Tab wieder öffnen

interaction-palette-open = Repository öffnen…

interaction-palette-create = Repository erstellen…

interaction-palette-clone = Repository klonen…

interaction-palette-remote = Entferntes Repository öffnen (WSL, SSH)…

interaction-palette-teleport = Auf einen anderen Computer übertragen…

interaction-palette-forget = Gespeicherte SSH-Anmeldungen vergessen

interaction-palette-settings = Einstellungen

interaction-palette-manual = Handbuch und Tastenkürzel

interaction-palette-diagnostics = Hilfe: Diagnosedaten kopieren

interaction-palette-my-work = Wo ist meine Arbeit? (nicht gepushte Commits, Stashes und Änderungen überall)

interaction-palette-themes = Designs durchsuchen…

interaction-palette-new-profile = Neues Profil

interaction-palette-theme = Design: { $theme }

interaction-palette-profile = Zu Profil wechseln: { $profile }

interaction-palette-app = Anwendung

interaction-palette-settings-kind = Einstellungen

interaction-palette-profile-kind = Profil

interaction-palette-tab = Tab

interaction-palette-dark = dunkles Design

interaction-palette-light = helles Design

interaction-palette-checkout = { $branch } auschecken

interaction-palette-query = Befehl oder Branch eingeben oder Forge-Link einfügen…

interaction-palette-nothing-pick = Nichts zur Auswahl

interaction-palette-nothing-match = Keine Treffer

interaction-palette-link = Link öffnen: { $target }

interaction-palette-target-repository = { $repository } auf { $host }

interaction-palette-target-pr = { $repository }, Pull Request #{ $number } auf { $host }

interaction-palette-target-commit = { $repository }, Commit { $hash } auf { $host }

interaction-palette-target-file-line = { $repository }, { $path } in Zeile { $line } auf { $host }

interaction-palette-target-file = { $repository }, { $path } auf { $host }

interaction-palette-paste = Link zu einem Pull Request, Commit oder einer Datei auf einer Forge einfügen…

interaction-palette-open-link = Öffnen

interaction-palette-clone-busy = Unter deinen Repositorys gibt es keinen Klon von { $url }. Klone es nach Abschluss des laufenden Klonvorgangs und öffne den Link erneut.

interaction-palette-clone-offer = Unter deinen Repositorys gibt es keinen Klon von { $url }. Klone es unten und öffne den Link erneut.{ $non_ascii ->
        [yes] { " " }Der Name enthält Zeichen außerhalb von ASCII: Prüfe, ob es das gewünschte Repository ist.
       *[no] { "" }
    }

interaction-palette-manual-caption = Handbuch

interaction-palette-close = Schließen (Esc)

interaction-palette-copy = Diagnosedaten kopieren

interaction-palette-collecting = Wird gesammelt…

interaction-palette-diagnostic-hint = Kopiert Diagnosedaten zur lokalen Prüfung: Versionen, System, Grafik, git, gh, glab und tea (Anmeldestatus, niemals Tokens) sowie wirksame Git-Einstellungen (ohne Namen oder E-Mail). Ein Issue öffnet sich erst nach deiner Prüfung und ausdrücklichen Auswahl.

interaction-tabs-running = einen laufenden Vorgang

interaction-tabs-terminal = ein geöffnetes Terminal

interaction-tabs-message = eine geschriebene Commit-Nachricht

interaction-tabs-editor = einen geöffneten Editor

interaction-tabs-review = einen Review-Entwurf

interaction-tabs-wait = Ein Repository wird noch geklont oder verbunden: Warte, bis das abgeschlossen ist, bevor du das Profil wechselst

interaction-tabs-setup = Dieses importierte Profil benötigt lokale Schlüssel und geprüfte Konten. Öffne „Import einrichten → Profileinrichtung abschließen“, bevor du es aktivierst.

interaction-tabs-profiles = PROFILE

interaction-tabs-manage = Profile verwalten…

interaction-tabs-new = Neues Profil

interaction-tabs-unfinished = { $name } hat { $work }: Schließe die Arbeit ab oder schließe den Tab, bevor du das Profil wechselst

interaction-tabs-switched = Zum Profil „{ $profile }“ gewechselt

interaction-tabs-profile-a11y = Profil { $profile }

interaction-tabs-profile-tip = Profil: { $profile }{ $author }

interaction-tabs-successor = In { $name } läuft noch Arbeit; der Tab zeigt sie jetzt an

interaction-tabs-home-tip = Ein Repository öffnen, erstellen oder klonen

interaction-tabs-settings = Einstellungen

interaction-tabs-close = Tab schließen

interaction-tabs-middle = Oder mit der mittleren Maustaste auf den Tab klicken

interaction-tabs-reopen = Geschlossenen Tab wieder öffnen

interaction-tabs-none-closed = Noch kein Tab geschlossen

interaction-tabs-quit = gitcraft beenden

interaction-tabs-tearoff = Tab in ein neues Fenster verschieben

interaction-tabs-embedded = Dieses Backend bettet Fenster ein; native Repository-Fenster sind nicht verfügbar

interaction-tabs-teleport = Teleportieren nach…

interaction-tabs-teleport-tip = Den Branch mit seinen nicht committeten Änderungen in einen neuen Worktree auf einem anderen Rechner übertragen

interaction-tabs-worktree = Worktree wechseln

interaction-tabs-close-worktree = Diesen Worktree schließen

interaction-tabs-close-worktree-tip = Diesen Worktree schließen und zum Haupt-Worktree zurückkehren. Er bleibt auf dem Datenträger.

interaction-tabs-move-target = Tab nach { $window } verschieben

interaction-tabs-switch-tip = { $worktree }
    Worktree wechseln

interaction-tabs-background = { $count ->
        [one] Ein Worktree mit Arbeit im Hintergrund
       *[other] { $count } Worktrees mit Arbeit im Hintergrund
    }

interaction-tabs-close-name = Tab { $name } schließen

interaction-tabs-busy = beschäftigt

interaction-tabs-new-tab = Neuer Tab

interaction-tabs-overflow = { $count ->
        [one] Neuer Tab und ein weiterer Tab
       *[other] Neuer Tab und { $count } weitere Tabs
    }

interaction-tabs-main-window = Hauptfenster

interaction-release-step-bump = Version aktualisieren

interaction-release-step-tag = Tag

interaction-release-step-push = Pushen

interaction-release-step-publish = Release auf der Forge erstellen

interaction-release-step-upload = Dateien anhängen

interaction-release-changelog = { $file } (Release Notes am Anfang)

interaction-release-bump = Committet { $files } auf { $branch }: „chore(release): { $tag }“

interaction-release-push-bump = Pusht den Versions-Commit nach { $branch } auf { $remote } und den Tag nach { $remote }, beide oder keinen (git push --atomic)

interaction-release-push-tag = Pusht den Tag nach { $remote }

interaction-release-publish = { $pre ->
        [yes] Erstellt das Vorab-Release { $tag } auf { $forge } mit den Release Notes
       *[no] Erstellt das Release { $tag } auf { $forge } mit den Release Notes
    }

interaction-release-forge = der Forge

interaction-release-upload = Hängt { $files } daran an

interaction-release-tag-version = { $kind ->
        [signed] Erstellt den signierten Tag { $tag } an diesem Commit mit den Release Notes als Nachricht (git tag -s { $tag })
       *[annotated] Erstellt den annotierten Tag { $tag } an diesem Commit mit den Release Notes als Nachricht (git tag -a { $tag })
    }

interaction-release-tag-object = { $kind ->
        [signed] Erstellt den signierten Tag { $tag } an { $commit } mit den Release Notes als Nachricht (git tag -s { $tag })
       *[annotated] Erstellt den annotierten Tag { $tag } an { $commit } mit den Release Notes als Nachricht (git tag -a { $tag })
    }

interaction-workspace-heading = ARBEITSBEREICHE

interaction-workspace-new = Neuer Arbeitsbereich

interaction-workspace-my-work = Wo ist meine Arbeit?

interaction-workspace-my-work-tip = Nicht gepushte Commits, Stashes und Änderungen in allen gitcraft bekannten Repositories

interaction-workspace-intro = Gruppiere Repositories, an denen du gemeinsam arbeitest, um ihren Status zu sehen und sie zusammen abzurufen oder zu öffnen. Mit + rechts erstellst du eine Gruppe.

interaction-workspace-browse-title = Repository zum Arbeitsbereich hinzufügen

interaction-workspace-name = Name des Arbeitsbereichs

interaction-workspace-rename = Umbenennen

interaction-workspace-create = Erstellen

interaction-workspace-cancel = Abbrechen

interaction-workspace-empty = Noch keine Repositories: Mit + auf dieser Karte fügst du eines hinzu.

interaction-workspace-delete = Löschen

interaction-workspace-open-all = Alle öffnen

interaction-workspace-more = Arbeitsbereich umbenennen, festhalten oder löschen

interaction-workspace-rename-menu = Umbenennen…

interaction-workspace-delete-menu = Arbeitsbereich löschen…

interaction-workspace-open-tip = Alle in Tabs öffnen

interaction-workspace-fetch-tip = Alle abrufen (ohne Passwortabfrage)

interaction-workspace-look-tip = Erneut prüfen (stellt Verbindungen zu anderen Rechnern her)

interaction-workspace-add = Repository hinzufügen

interaction-workspace-another = Anderer Ordner…

interaction-workspace-remove = Aus dem Arbeitsbereich entfernen

interaction-workspace-disconnected = nicht verbunden: zum Verbinden erneut prüfen

interaction-workspace-fetching = wird abgerufen…

interaction-workspace-looking = wird geprüft…

interaction-workspace-no-commits = keine Commits

interaction-workspace-no-remote = kein Remote

interaction-workspace-never = noch nie abgerufen

interaction-workspace-already = { $repository } ist bereits in diesem Arbeitsbereich.

interaction-workspace-failed-open = { $failed } von { $total } konnten nicht geöffnet werden: { $details }

interaction-workspace-delete-question = Arbeitsbereich „{ $name }“ löschen? Seine Repositories bleiben an ihrem Ort; nur die Gruppe wird entfernt.

interaction-workspace-open-question = { $count ->
        [one] Dieses Repository in einem Tab öffnen?
       *[other] Alle { $count } Repositories in Tabs öffnen?
    }

interaction-workspace-count = { $count ->
        [one] 1 Repository
       *[other] { $count } Repositories
    }

interaction-workspace-remove-name = { $repository } aus dem Arbeitsbereich entfernen

interaction-workspace-fetch-error = Abrufen: { $reason }

interaction-workspace-detached = losgelöst bei { $commit }

interaction-workspace-changed = { $count } geändert

interaction-workspace-fetched = abgerufen { $time }

interaction-workspace-look-error = Konnte nicht geprüft werden: { $reason }

interaction-workspace-fetch-failed = Der letzte Abruf ist fehlgeschlagen: { $reason }

interaction-workspace-tracks = Folgt { $upstream }

interaction-workspace-click-open = Zum Öffnen klicken

interaction-workspace-reason-signin = Anmeldung erforderlich

interaction-workspace-reason-timeout = Zeitlimit überschritten

interaction-workspace-reason-busy = noch beschäftigt

interaction-workspace-reason-folder = Ordner nicht gefunden

interaction-workspace-reason-repository = kein Repository

interaction-workspace-reason-connection = Verbindung nicht möglich

interaction-workspace-reason-failed = fehlgeschlagen

interaction-workspace-name-gone = Dieser Arbeitsbereich ist nicht mehr vorhanden

interaction-workspace-name-required = Gib dem Arbeitsbereich einen Namen.

interaction-workspace-name-controls = Der Name eines Arbeitsbereichs darf keine Zeilenumbrüche oder Tabulatoren enthalten.

interaction-workspace-name-length = Der Name eines Arbeitsbereichs darf höchstens { $limit } Zeichen lang sein.

interaction-workspace-name-duplicate = Ein Arbeitsbereich namens „{ $name }“ ist bereits vorhanden.

interaction-my-work-title = Wo ist meine Arbeit?

interaction-my-work-close = Schließen (Esc)

interaction-my-work-look = Erneut prüfen

interaction-my-work-intro = Nicht gepushte Commits, Stashes, nicht committete Änderungen und Branches ohne ihren Remote-Branch, in allen gitcraft bekannten Repositories.

interaction-my-work-connect-look = Verbinden und prüfen

interaction-my-work-clean = Hier gibt es keine ausschließlich lokalen Arbeiten: Alles ist committet und gepusht, und es gibt keine Stashes.

interaction-my-work-empty = gitcraft kennt noch keine Repositories: Öffne welche oder suche unten auf einem Rechner danach.

interaction-my-work-forget = Vergessen: Es wurde hier früher gefunden

interaction-my-work-open = Öffnen

interaction-my-work-open-push = zum Pushen öffnen

interaction-my-work-connect-push = Verbinden und pushen

interaction-my-work-push = Pushen

interaction-my-work-waiting = wartet auf den Push…

interaction-my-work-pushing = wird gepusht…

interaction-my-work-retry = Erneut versuchen

interaction-my-work-find = WEITERE REPOSITORIES FINDEN

interaction-my-work-progress = { $done } von { $total } geprüft…

interaction-my-work-unlooked = { $count ->
        [one] Ein Repository nicht geprüft: gitcraft ist dort nicht verbunden.
       *[other] { $count } Repositories nicht geprüft: gitcraft ist dort nicht verbunden.
    }

interaction-my-work-clean-looked = { $count ->
        [one] Im geprüften Repository gibt es keine ausschließlich lokalen Arbeiten.
       *[other] In den { $count } geprüften Repositories gibt es keine ausschließlich lokalen Arbeiten.
    }

interaction-my-work-clean-count = { $count ->
        [one] Ein Repository ohne ausschließlich lokale Arbeiten.
       *[other] { $count } Repositories ohne ausschließlich lokale Arbeiten.
    }

interaction-my-work-failed-look = { $count ->
        [one] Ein Repository konnte nicht geprüft werden
       *[other] { $count } Repositories konnten nicht geprüft werden
    }

interaction-my-work-push-error = Push: { $reason }

interaction-my-work-push-local = { $tracked ->
        [yes] Zum Upstream pushen (Git fragt nicht nach einem Passwort)
       *[no] Nach origin pushen und dort einen Upstream einrichten (Git fragt nicht nach einem Passwort)
    }

interaction-my-work-push-remote = { $tracked ->
        [yes] Mit { $host } verbinden (möglicherweise mit Passwortabfrage) und zum Upstream pushen
       *[no] Mit { $host } verbinden (möglicherweise mit Passwortabfrage), nach origin pushen und dort einen Upstream einrichten
    }

interaction-my-work-search-description = Durchsucht den persönlichen Ordner eines Rechners bis zu { $depth } Ordnerebenen tief (versteckte Ordner werden übersprungen); Funde werden gespeichert.

interaction-my-work-found-cut = { $machine } ({ $count }+ gefunden, Rest übersprungen)

interaction-my-work-found = { $machine } ({ $count } gefunden)

interaction-my-work-search-failed = { $machine } (fehlgeschlagen)

interaction-my-work-this-computer = Dieser Rechner

interaction-my-work-uncommitted = { $count ->
        [one] 1 Datei mit nicht committeten Änderungen
       *[other] { $count } Dateien mit nicht committeten Änderungen
    }

interaction-my-work-no-remote = kein Remote: Die Commits sind nur hier vorhanden

interaction-my-work-unpushed = { $count ->
        [one] { $branch }: 1 Commit nicht nach { $upstream } gepusht
       *[other] { $branch }: { $count } Commits nicht nach { $upstream } gepusht
    }

interaction-my-work-local-branch = { $count ->
        [one] { $branch }: 1 Commit auf keinem Remote (der Upstream ist ein Branch dieses Repositories)
       *[other] { $branch }: { $count } Commits auf keinem Remote (der Upstream ist ein Branch dieses Repositories)
    }

interaction-my-work-untracked = { $count ->
        [one] { $branch }: 1 Commit auf keinem Remote
       *[other] { $branch }: { $count } Commits auf keinem Remote
    }

interaction-my-work-stashes = { $count ->
        [one] 1 Stash: { $latest }
       *[other] { $count } Stashes, der neueste: { $latest }
    }

interaction-my-work-worktree = { $count ->
        [one] Worktree { $path }: 1 Datei mit nicht committeten Änderungen
       *[other] Worktree { $path }: { $count } Dateien mit nicht committeten Änderungen
    }

interaction-my-work-gone = { $count ->
        [one] { $branch }: Der Remote-Branch ist verschwunden, 1 Commit auf keinem Remote
       *[other] { $branch }: Der Remote-Branch ist verschwunden, { $count } Commits auf keinem Remote
    }

interaction-my-work-other-name = einem anders benannten Branch

interaction-my-work-why-other = { $branch } folgt { $upstream }, einem anders benannten Branch: Öffne das Repository, um an die richtige Stelle zu pushen

interaction-my-work-why-local = { $branch } folgt einem Branch dieses Repositories: Öffne das Repository, um an die richtige Stelle zu pushen

interaction-across-home = Der persönliche Ordner konnte nicht ermittelt werden

interaction-across-stopped = unerwartet beendet

interaction-across-no-remote = Das Repository hat kein Remote zum Pushen

interaction-across-no-origin = Es gibt kein origin und mehrere Remotes: Öffne das Repository, um eines auszuwählen

interaction-across-busy = { $kind ->
        [look] Die letzte Prüfung läuft noch; versuche es erneut, sobald sie abgeschlossen ist
        [fetch] Der letzte Abruf läuft noch; versuche es erneut, sobald er abgeschlossen ist
       *[push] Der letzte Push läuft noch; versuche es erneut, sobald er abgeschlossen ist
    }

interaction-across-timeout = { $unit ->
        [minute] Keine Antwort innerhalb von { $count } Minuten; der Vorgang läuft möglicherweise noch
       *[second] Keine Antwort innerhalb von { $count } Sekunden; der Vorgang läuft möglicherweise noch
    }

interaction-across-timeout-one-minute = Keine Antwort innerhalb von 1 Minute; der Vorgang läuft möglicherweise noch

interaction-across-timeout-one-second = Keine Antwort innerhalb von 1 Sekunde; der Vorgang läuft möglicherweise noch

interaction-across-separate = { $branch } verwendet einen eigenen Push-Branch ({ $destination }): Öffne das Repository zum Pushen

interaction-across-local = { $branch } folgt einem lokalen Branch: Es gibt kein Ziel zum Pushen

interaction-across-other = { $branch } folgt { $upstream }, einem anders benannten Branch: Öffne das Repository, um an die richtige Stelle zu pushen

interaction-across-gone = { $branch }: Der Remote-Branch ist verschwunden (dort gelöscht?): Öffne das Repository, um erneut zu pushen

interaction-across-upstream = Für { $branch } ist kein Upstream mehr festgelegt

interaction-across-destination = { $branch } soll nach { $destination } statt nach { $remote } gepusht werden: Öffne das Repository zum Pushen

interaction-across-search = { $machine } konnte nicht durchsucht werden: { $reason }

interaction-tab-look-icon-0 = Repository

interaction-tab-look-icon-1 = Code

interaction-tab-look-icon-2 = Web

interaction-tab-look-icon-3 = Mobil

interaction-tab-look-icon-4 = Server

interaction-tab-look-icon-5 = Datenbank

interaction-tab-look-icon-6 = Bibliothek

interaction-tab-look-icon-7 = Werkzeug

interaction-tab-look-icon-8 = Start

interaction-tab-look-icon-9 = Spiel

interaction-tab-look-icon-10 = Experiment

interaction-tab-look-icon-11 = Dokumentation

interaction-tab-look-icon-12 = Design

interaction-tab-look-icon-13 = Konfiguration

interaction-tab-look-icon-14 = Favorit

interaction-tab-look-icon-15 = Persönlich

interaction-tab-look-blue = Blau

interaction-tab-look-teal = Türkis

interaction-tab-look-green = Grün

interaction-tab-look-yellow = Gelb

interaction-tab-look-orange = Orange

interaction-tab-look-red = Rot

interaction-tab-look-pink = Rosa

interaction-tab-look-purple = Violett

interaction-tab-look-gray = Grau

interaction-tab-look-icons = SYMBOL

interaction-tab-look-highlight = HERVORHEBUNG

interaction-tab-look-reset = Standarddarstellung wiederherstellen

interaction-tab-look-icon-name = Symbol { $description }

interaction-tab-look-highlight-color = Hervorhebung { $color }

interaction-forms-clone-title = Repository klonen

interaction-forms-clone = Klonen

interaction-forms-cancel = Abbrechen

interaction-forms-cancel-tip = Klonen stoppen und die bisher geklonten Daten entfernen

interaction-forms-url = URL

interaction-forms-parent = Im Ordner

interaction-forms-browse = Durchsuchen…

interaction-forms-clone-into = Klonen nach

interaction-forms-name = Name

interaction-forms-options = Klonoptionen

interaction-forms-depth = Tiefe (leer = vollständige Historie)

interaction-forms-blobless = Ohne Blobs: Dateiinhalte bei Bedarf herunterladen

interaction-forms-cone = Ausgewählte Ordner auschecken (Cone-Modus)

interaction-forms-folders = Ordner relativ zum Repository, einer pro Zeile. Dateien im Stammverzeichnis sind immer enthalten.

interaction-forms-download-policy = Beim Klonen wird der ausgewählte Checkout heruntergeladen. Späteres Lesen der Historie lädt nie automatisch Daten herunter; verwende „Graph-Werkzeuge → Sparse-Checkout und Downloads“, um Downloads zu erlauben. Passives Lesen von Objekten benötigt Git mit Unterstützung für --no-lazy-fetch.

interaction-forms-credentials = Das Remote benötigt eine Anmeldung. Die meisten Hosts akzeptieren ein persönliches Zugriffstoken als Passwort.

interaction-forms-username = Benutzername

interaction-forms-password = Passwort oder Token

interaction-forms-remote-title = Remote-Repository öffnen

interaction-forms-remote-explanation = Git läuft auf dem anderen Rechner; dieses Fenster zeigt dessen Ergebnisse.

interaction-forms-open = Öffnen

interaction-forms-folder = Ordner dort

interaction-forms-path-hint = /home/me/repo oder ~/repo

interaction-forms-browse-tip = Ordner auf dem anderen Rechner auswählen

interaction-forms-distro = Distribution

interaction-forms-looking-distros = Distributionen werden gesucht…

interaction-forms-no-distros = Es ist keine WSL-Distribution installiert.

interaction-forms-host = Host

interaction-forms-host-hint = ein Alias aus ~/.ssh/config oder user@host

interaction-forms-hosts-tip = Hosts aus ~/.ssh/config

interaction-forms-keys = Es werden Schlüssel und ein Agent verwendet; ein Passwort oder eine Passphrase wird hier abgefragt.

interaction-forms-cancel-progress = Klonen nach { $destination } wird abgebrochen…

interaction-forms-clone-progress = Klonen nach { $destination }… { $progress }

interaction-forms-cloning = Klonen nach { $destination }…

interaction-forms-depth-error = Die Tiefe muss eine positive Zahl sein oder für die vollständige Historie leer bleiben

interaction-forms-refused = Diese Zugangsdaten wurden abgelehnt.

interaction-forms-signin = Für dieses Repository musst du dich anmelden.

interaction-forms-wait = Warte, bis das Klonen nach { $destination } abgeschlossen ist, oder brich es auf der Startseite ab

interaction-forms-occupied = { $destination } existiert bereits und ist nicht leer

interaction-forms-cancelled = Klonen nach { $destination }: abgebrochen

interaction-forms-failed = Klonen fehlgeschlagen: { $reason }

interaction-forms-remote-path = Der Ordner muss als Pfad auf dem anderen Rechner angegeben werden: /home/me/repo oder ~/repo.

interaction-forms-remote-distro = Wähle eine WSL-Distribution aus.

interaction-forms-remote-host = Der Host wird wie bei ssh angegeben: ein Alias aus ~/.ssh/config oder user@host.

interaction-forms-remote-failed = Die Verbindung ist unerwartet fehlgeschlagen.

interaction-forms-connecting = Verbindung mit { $place } wird hergestellt…

interaction-forms-remote-home = Der persönliche Ordner auf { $machine } konnte nicht ermittelt werden

interaction-release-note-tip = Nur an der Spitze des ausgecheckten Branches kann die Version in den Dateien geändert werden

interaction-release-note-dirty = Committe oder stashe zuerst die Änderungen an den Dateien mit der Versionsangabe

interaction-release-nothing = keine Version zu ändern

interaction-release-no-remote = kein Remote zum Pushen vorhanden

interaction-release-unknown-forge = Das Repository liegt nicht auf einer Forge, die gitcraft kennt

interaction-release-tag-empty = Benenne die Version

interaction-release-tag-taken = { $tag } ist bereits ein Tag

interaction-release-tag-invalid = { $tag } ist kein gültiger Tag-Name

interaction-release-branch-moved = { $branch } ist nicht mehr bei { $commit } ausgecheckt: Plane das Release erneut

interaction-release-files-changed = { $files } wurden seit der Release-Planung geändert: Committe oder stashe zuerst diese Änderungen

interaction-release-version-missing = Die Version konnte in { $file } nicht gefunden werden

interaction-release-write-failed = { $file } konnte nicht geschrieben werden: { $reason }

interaction-startup-usage = Aufruf:
    { "  " }gitcraft [<folder>]             Repository des Ordners öffnen
    { "  " }gitcraft log <file>             Verlauf einer Datei
    { "  " }gitcraft blame <file>[:<line>]  Dateiverantwortung anzeigen, bis zur Zeile gescrollt
    { "  " }gitcraft blame -- <file>        Dateiverantwortung, Dateiname unverändert übernommen
    { "  " }gitcraft show <rev>             Commit des Repositorys dieses Ordners
    { "  " }gitcraft compare <a>..<b>       Unterschiede zwischen zwei Commits
    { "                                  " }(a...b: Änderungen in b seit der Abzweigung)
    { "  " }gitcraft <forge link>           Pull Request, Commit oder Datei einer Forge im Klon
    { "                                  " }(oder gitcraft://open?url=<link>)
    { "  " }gitcraft -- <folder>            Ordner mit einem Befehlsnamen
    { "  " }gitcraft --clone | --open     Klondialog oder Ordnerauswahl
    { "  " }gitcraft --quit               Laufende Instanz speichern und beenden
    { "  " }gitcraft --help | --version

interaction-setup-title = Neuer Rechner, gleiche Einrichtung

interaction-setup-retry-info = Wiederholungen bleiben in dieser Sitzung möglich, solange der zugehörige Klon und seine Konfiguration unverändert sind. Beim Beenden bleiben die Dateien erhalten; vervollständige sie manuell oder wähle ein neues Ziel. LFS-Inhalte und Submodule müssen nach dem Checkout gesondert eingerichtet werden.

interaction-setup-intro = Eine versionierte Einrichtungsdatei enthält öffentliche Einstellungen und Repository-Beschreibungen. Sie enthält keine Zugangsdaten, Schlüsseldateiinhalte, Authentifizierungsordner oder ausführbare Konfiguration. Alte Pfade dienen nur als Beschriftung; Arbeitsdateien, Stashes und ausschließlich lokale Objekte benötigen eine gesonderte Sicherung. Shell-, Editor- und Werkzeugbefehle, KI-Tokens und Vertrauensfreigaben müssen lokal eingerichtet werden. Die Repository-Konfiguration stellt Autor, Tracking-Branches, Zeilenenden, Pull-, Rebase-, Merge- und Push-Einstellungen sowie weitere ausdrücklich erlaubte Werte wieder her; ausführbare Einstellungen, Vertrauensfreigaben, Zugangsdaten und Pfade sind ausgeschlossen.

interaction-setup-export = Einrichtung exportieren

interaction-setup-import = Einrichtung importieren

interaction-setup-selection = Wähle einzubeziehende kürzlich verwendete oder offene Repositorys aus. Metadaten werden im Hintergrund auf dem jeweiligen Rechner des Repositorys gelesen. Aus einer importierten Datei wird immer auf diesen Rechner geklont.

interaction-setup-build = Exportvorschau erstellen

interaction-setup-load = Einrichtungsdatei laden…

interaction-setup-preferences = Anzeige-, Git-Workflow- und Netzwerkeinstellungen wiederherstellen

interaction-setup-add = Profile, Autoren und öffentliche Einstellungen hinzufügen

interaction-setup-save = Einrichtungsdatei speichern…

interaction-setup-detached = losgelöst

interaction-setup-select = Dieses Repository auswählen

interaction-setup-addresses = Adressen zur Wiederherstellung: Ersetze nicht exportierte SSH-Konfigurationsaliase durch konkrete Server-Hostnamen. Verwendet wird nur die ausdrücklich ausgewählte, unterstützte Authentifizierung des Profils; ein alleiniger Agent-Fallback und implizite URL-Umleitungen werden nicht verwendet.

interaction-setup-fetch = Fetch-Adresse

interaction-setup-confirm-ssh = Ich habe bestätigt, dass diese SSH-Adressen konkrete Hostnamen statt nicht exportierter SSH-Aliase verwenden

interaction-setup-ssh-pending = SSH-Wiederherstellung ausstehend: Schließe die Einrichtung des importierten Profils ab oder wähle in dessen Verbindungen ausdrücklich eine SSH-Schlüsseldatei aus. Ein passender Schlüssel kann vom lokalen Agenten bereitgestellt werden; reine Agent-Standardeinstellungen werden nicht wiederhergestellt.

interaction-setup-folder = Neuer Ordnername

interaction-setup-parent = Übergeordneten Zielordner auswählen…

interaction-setup-source = Lokalen Quellordner auf diesem Rechner verwenden…

interaction-setup-use-remote = Stattdessen exportiertes Remote verwenden

interaction-setup-activate-help = Füge die öffentlichen Profile hinzu, schließe ihre erforderliche Einrichtung ab und aktiviere anschließend vor dem Klonen ausdrücklich ein zugehöriges Profil.

interaction-setup-retry = Verbleibende Schritte wiederholen

interaction-setup-restore = Klonen und ausgewählte Einrichtung wiederherstellen

interaction-setup-new-destination = Stattdessen ein neues Ziel auswählen

interaction-setup-open = Wiederhergestelltes Repository öffnen

interaction-setup-finish = Profileinrichtung abschließen

interaction-setup-pending-help = Importierte Sicherheitsvorgaben bleiben inaktiv, bis alle erforderlichen lokalen Angaben und Kontoprüfungen erfolgreich sind. Es wird kein Konto automatisch gewechselt oder angemeldet.

interaction-setup-working = Wird im Hintergrund ausgeführt…

interaction-setup-cancel = Einrichtungsvorgang abbrechen

interaction-setup-close = Schließen

interaction-setup-previous = { $name } — bisheriger Speicherort: { $path }

interaction-setup-checkout = Checkout: { $branch } · { $worktrees } verknüpfte Worktrees · { $hidden } ausgeblendete Branches · { $config } exportierte Git-Konfigurationswerte

interaction-setup-push = Push: { $url }

interaction-setup-worktree = Worktree { $name }: { $branch } bei { $commit } ({ $path })

interaction-setup-remote = Remote { $name }

interaction-setup-push-address = Push-Adresse { $number }

interaction-setup-clone-source = Klonquelle in der Vorschau: { $source }

interaction-setup-destination = Neues Ziel: { $path }

interaction-setup-current-source = Quelle auf diesem Rechner: { $path }

interaction-setup-worktree-root = Neuer Worktree-Stammordner: { $path }

interaction-setup-activate = { $profile } aktivieren

interaction-setup-preview = Vorschau: { $profiles } Profile, { $authors } gespeicherte Autoren, { $repositories } Repositorys

interaction-setup-profile = Profil: { $name } — { $author } <{ $email }>
interaction-setup-author-rule-url = Die Autorenregel „{ $host }“ enthält ein URL-Schema und wird nicht angewendet. Verwende Host oder Host/Namensraum, zum Beispiel github.com/team. Prüfe sie in den Profileinstellungen.

interaction-setup-profile-pending = Profil: { $name } — { $author } <{ $email }> · lokale Authentifizierung und Schlüsseleinrichtung erforderlich

interaction-setup-account =   { $provider }: { $user } auf { $host }

interaction-setup-filter = Gitcraft-Einrichtung

interaction-setup-key-help = Wähle ausdrücklich die SSH-Schlüsseldatei dieses Rechners aus; der passende private Schlüssel kann im lokalen Agenten liegen. Reine Agent-Standardeinstellungen und SSH-Konfigurationsaliase werden nicht wiederhergestellt; in die Einrichtungsdatei werden keine Schlüssel eingelesen.

interaction-setup-choose-key = Lokalen SSH-Schlüssel auswählen…

interaction-setup-signing-help = Gib die Kennung des Signaturschlüssels oder den lokalen Pfad zum öffentlichen Schlüssel dieses Rechners ein

interaction-setup-cli-folder = Optionaler lokaler CLI-Authentifizierungsordner; leer lassen, um den CLI-Speicher dieses Rechners zu verwenden

interaction-setup-verify = Erforderliche Einrichtung prüfen und Profil freigeben

interaction-setup-required = Erforderlich für { $provider }: { $user } auf { $host }

interaction-setup-status-setup-worker-stopped-retained-destinations-are-available-for-insp = Der Einrichtungs-Worker wurde beendet; beibehaltene Ziele können überprüft werden

interaction-setup-status-setup-operation-cancelled-stale-results-were-discarded = Einrichtungsvorgang abgebrochen; veraltete Ergebnisse wurden verworfen

interaction-setup-status-preview-ready-only-successfully-read-selected-repositories-are-in = Vorschau bereit. Nur erfolgreich gelesene ausgewählte Repositorys sind enthalten; prüfe vor dem Speichern die Anzahl und die ausgelassenen Einträge.

interaction-setup-status-preview-loaded-no-settings-repositories-or-authentication-have-be = Vorschau geladen. Es wurden keine Einstellungen, Repositorys oder Authentifizierungsdaten geändert.

interaction-setup-status-profile-setup-verified-activate-it-explicitly-before-cloning-its = Profileinrichtung geprüft. Aktiviere das Profil ausdrücklich, bevor du seine Repositorys klonst.

interaction-setup-status-profile-changed-during-verification-check-the-current-profile-aga = Das Profil wurde während der Prüfung geändert; prüfe das aktuelle Profil erneut.

interaction-setup-status-load-an-import-preview-first = Lade zuerst eine Importvorschau

interaction-setup-status-profile-id-space-is-exhausted = Es sind keine weiteren Profil-IDs verfügbar

interaction-setup-status-public-settings-and-new-profiles-added-your-active-profile-is-unc = Öffentliche Einstellungen und neue Profile hinzugefügt. Das aktive Profil bleibt unverändert. Authentifizierung, Schlüssel und Signaturprogramme müssen lokal eingerichtet werden.

interaction-setup-status-previous-clone-worktrees-were-retained-choose-a-new-unused-destin = Der bisherige Klon und die Worktrees wurden beibehalten. Wähle ein neues, unbenutztes Ziel.

interaction-setup-status-import-cancelled = Import abgebrochen

interaction-setup-status-export-cancelled = Export abgebrochen

interaction-setup-status-choose-a-regular-setup-file-of-at-most-8-mib = Wähle eine reguläre Einrichtungsdatei mit höchstens 8 MiB

interaction-setup-status-select-a-local-absolute-ssh-key-path = Wähle einen lokalen absoluten Pfad zum SSH-Schlüssel

interaction-setup-status-selected-local-ssh-key-is-unavailable = Der ausgewählte lokale SSH-Schlüssel ist nicht verfügbar

interaction-setup-status-selected-ssh-key-must-be-a-local-file = Der ausgewählte SSH-Schlüssel muss eine lokale Datei sein

interaction-setup-status-profile-is-no-longer-pending = Die Profileinrichtung ist nicht mehr ausstehend

interaction-setup-status-choose-this-machine-s-signing-key = Wähle den Signaturschlüssel dieses Rechners

interaction-setup-status-profile-setup-cancelled = Profileinrichtung abgebrochen

interaction-setup-status-the-expected-local-tea-login-is-unavailable = Die erwartete lokale tea-Anmeldung ist nicht verfügbar

interaction-setup-status-the-tea-login-belongs-to-a-different-https-server = Die tea-Anmeldung gehört zu einem anderen HTTPS-Server

interaction-setup-status-the-imported-tea-expectation-has-no-public-owner-export-it-again = Der importierten tea-Kontovorgabe fehlt der öffentliche Kontoinhaber; exportiere sie erneut auf dem ursprünglichen Rechner

interaction-setup-status-the-selected-tea-alias-belongs-to-a-different-account-user = Der ausgewählte tea-Alias gehört zu einem anderen Kontobenutzer

interaction-setup-status-a-portable-url-needs-a-repository-path = Eine exportierbare URL benötigt einen Repository-Pfad

interaction-setup-status-invalid-remote-port = Ungültiger Remote-Port

interaction-setup-status-invalid-repository-url-path = Ungültiger Repository-URL-Pfad

interaction-setup-status-invalid-ssh-transport-username = Ungültiger SSH-Transportbenutzername

interaction-setup-status-use-an-explicit-ssh-username-in-scp-style-urls = Gib in URLs im scp-Stil ausdrücklich einen SSH-Benutzernamen an

interaction-setup-status-invalid-scp-style-repository-url = Ungültige Repository-URL im scp-Stil

interaction-setup-status-only-credential-free-https-and-ssh-remote-urls-can-be-imported-lo = Es können nur HTTPS- und SSH-Remote-URLs ohne Zugangsdaten importiert werden; lokale Quellen müssen auf diesem Rechner gesondert ausgewählt werden

interaction-setup-status-import-receipt-config-was-replaced-or-exceeds-limits = Importnachweis oder Konfiguration wurde ersetzt oder überschreitet die Grenzwerte

interaction-setup-status-import-receipt-config-exceeds-limits = Importnachweis oder Konfiguration überschreitet die Grenzwerte

interaction-setup-status-import-definition-changed-use-a-new-destination = Die Importdefinition wurde geändert; verwende ein neues Ziel

interaction-setup-status-the-import-repository-path-was-replaced = Der Pfad des importierten Repositorys wurde ersetzt

interaction-setup-status-the-import-clone-config-changed-finish-manually-instead-of-retryi = Der Importklon oder seine Konfiguration wurde geändert; schließe die Einrichtung manuell ab, statt sie zu wiederholen

interaction-setup-status-worktree-path-is-not-utf-8 = Der Worktree-Pfad ist nicht UTF-8-kodiert

interaction-setup-status-import-targets-must-be-local-absolute-folders-on-this-machine = Importziele müssen lokale Ordner mit absoluten Pfaden auf diesem Rechner sein

interaction-setup-status-choose-a-destination-with-a-utf-8-path = Wähle ein Ziel mit einem UTF-8-Pfad

interaction-setup-status-retry-destination-changed = Das Ziel für die Wiederholung wurde geändert

interaction-setup-status-choose-a-local-absolute-source-folder-on-this-machine = Wähle einen lokalen Quellordner mit absolutem Pfad auf diesem Rechner

interaction-setup-status-choose-a-local-source-with-a-utf-8-path = Wähle eine lokale Quelle mit einem UTF-8-Pfad

interaction-setup-status-no-portable-remote-select-a-local-source-folder-on-this-machine = Kein exportierbares Remote vorhanden; wähle einen lokalen Quellordner auf diesem Rechner

interaction-setup-status-missing-import-receipt = Importnachweis fehlt

interaction-setup-status-detached-commit-is-unavailable-no-substitute-was-used = Der losgelöste Commit ist nicht verfügbar; es wurde kein Ersatz verwendet

interaction-setup-status-the-named-branch-uses-the-selected-source-s-current-tip-local-onl = Der benannte Branch verwendet die aktuelle Spitze der ausgewählten Quelle. Ausschließlich lokale Commits und Arbeitsdateien sind nicht in Einrichtungsdateien enthalten.

interaction-setup-status-import-cancelled-completed-clone-worktrees-were-retained = Import abgebrochen; der fertige Klon und die Worktrees wurden beibehalten

interaction-setup-status-worktree-destination-root-was-replaced = Der Worktree-Zielstammordner wurde ersetzt

interaction-setup-status-selected-checkout-remotes-author-and-worktree-steps-completed-rev = Die ausgewählten Schritte für Checkout, Remotes, Autor und Worktrees sind abgeschlossen. Prüfe die obigen Hinweise.

interaction-setup-status-repository-metadata-is-not-utf-8 = Die Repository-Metadaten sind nicht UTF-8-kodiert

interaction-setup-status-more-than-32-remotes-narrow-the-repository-setup-first = Mehr als 32 Remotes; schränke zuerst die Repository-Einrichtung ein

interaction-setup-status-more-than-16-push-urls-narrow-the-repository-setup-first = Mehr als 16 Push-URLs; schränke zuerst die Repository-Einrichtung ein

interaction-setup-status-a-bare-worktree-descriptor-was-omitted = Eine Beschreibung eines Bare-Worktrees wurde ausgelassen

interaction-setup-status-more-than-64-linked-worktrees-narrow-the-export = Mehr als 64 verknüpfte Worktrees; schränke den Export ein

interaction-setup-status-cannot-export-the-selected-tea-account-local-public-ownership-is = Das ausgewählte tea-Konto kann nicht exportiert werden: Der lokale öffentliche Kontoinhaber ist nicht verfügbar

interaction-setup-status-the-selected-tea-alias-has-a-different-host-or-no-public-owner-ch = Der ausgewählte tea-Alias hat einen anderen Host oder keinen öffentlichen Kontoinhaber; prüfe vor dem Export die lokale Profileinrichtung

interaction-setup-status-setup-file-exceeds-8-mib = Die Einrichtungsdatei überschreitet 8 MiB

interaction-setup-status-unsupported-setup-format-version = Nicht unterstütztes Einrichtungsformat oder nicht unterstützte Version

interaction-setup-status-setup-contains-too-many-profiles-identities-or-repositories = Die Einrichtung enthält zu viele Profile, Identitäten oder Repositorys

interaction-setup-status-invalid-display-setting = Ungültige Anzeigeeinstellung

interaction-setup-status-display-setting-is-outside-supported-range = Die Anzeigeeinstellung liegt außerhalb des unterstützten Bereichs

interaction-setup-status-invalid-fold-patterns = Ungültige Einklappmuster

interaction-setup-status-too-many-portable-preference-values = Zu viele exportierbare Einstellungswerte

interaction-setup-status-invalid-portable-scheduling-setting = Ungültige exportierbare Zeitplanungseinstellung

interaction-setup-status-duplicate-profile-id = Doppelte Profil-ID

interaction-setup-status-only-built-in-themes-can-be-imported = Es können nur integrierte Designs importiert werden

interaction-setup-status-unsupported-signing-format = Nicht unterstütztes Signaturformat

interaction-setup-status-too-many-account-expectations = Zu viele Kontovorgaben

interaction-setup-status-duplicate-provider-expectation = Doppelte Anbietervorgabe

interaction-setup-status-expected-account-is-empty = Das erwartete Konto ist leer

interaction-setup-status-expected-account-owner-is-empty = Der erwartete Kontoinhaber ist leer

interaction-setup-status-a-portable-tea-alias-must-include-its-expected-public-account-own = Ein exportierbarer tea-Alias muss seinen erwarteten öffentlichen Kontoinhaber enthalten

interaction-setup-status-duplicate-repository-destination-name = Doppelter Repository-Zielname

interaction-setup-status-repository-references-an-unknown-profile = Das Repository verweist auf ein unbekanntes Profil

interaction-setup-status-too-many-profile-associations = Zu viele Profilzuordnungen

interaction-setup-status-repository-metadata-exceeds-limits = Die Repository-Metadaten überschreiten die Grenzwerte

interaction-setup-status-duplicate-remote-name = Doppelter Remote-Name

interaction-setup-status-remote-url-contains-credentials-or-nonportable-decorations = Die Remote-URL enthält Zugangsdaten oder nicht übertragbare Zusätze

interaction-setup-status-too-many-push-urls = Zu viele Push-URLs

interaction-setup-status-push-url-contains-credentials = Die Push-URL enthält Zugangsdaten

interaction-setup-status-duplicate-worktree-name = Doppelter Worktree-Name

interaction-setup-status-text-contains-control-characters-or-exceeds-its-limit = Der Text enthält Steuerzeichen oder überschreitet seine Längengrenze

interaction-setup-status-choose-a-plain-unique-folder-name = Wähle einen einfachen, eindeutigen Ordnernamen

interaction-setup-status-invalid-portable-ref-or-remote-name = Ungültiger exportierbarer Ref- oder Remote-Name

interaction-setup-status-only-branch-visibility-refs-are-portable = Nur Branch-Sichtbarkeits-Refs können exportiert werden

interaction-setup-status-invalid-expected-server-hostname = Ungültiger erwarteter Server-Hostname

interaction-setup-status-invalid-stored-commit-id = Ungültige gespeicherte Commit-ID

interaction-setup-status-too-many-portable-configuration-values = Zu viele exportierbare Konfigurationswerte

interaction-setup-status-invalid-portable-configuration-response = Ungültige Antwort zur exportierbaren Konfiguration

interaction-setup-status-saved = Einrichtung gespeichert unter { $detail }

interaction-setup-status-omitted = Ausgelassen: { $detail }

interaction-setup-status-new-filename = Wähle einen neuen, unbenutzten Dateinamen für die Einrichtung: { $detail }

interaction-setup-status-write-failed = Schreiben der Einrichtung fehlgeschlagen; prüfe die unvollständige Datei: { $detail }

interaction-setup-status-invalid-file = Ungültige Einrichtungsdatei: { $detail }

interaction-setup-status-invalid-key = Nicht unterstützter exportierbarer Konfigurationsschlüssel oder Wert: { $detail }

interaction-setup-status-new-destination = Wähle ein neues, unbenutztes Ziel: { $detail }

interaction-setup-status-clone-failed = Klonen fehlgeschlagen; das Ziel wurde zur Überprüfung beibehalten: { $detail }

interaction-setup-status-missing-branch = Branch { $name } fehlt; es wurde kein Ersatz ausgecheckt

interaction-setup-status-replaced-worktree = Der zuvor wiederhergestellte Worktree { $name } wurde ersetzt; schließe die Einrichtung manuell ab

interaction-setup-status-existing-worktree = Worktree { $name } ist bereits vorhanden und wurde nicht überschrieben

interaction-setup-status-missing-commit = Der Commit von Worktree { $name } ist nicht verfügbar; es wurde kein Ersatz verwendet

interaction-setup-status-omitted-source = { $name }: Lokale oder nicht unterstützte Quelle ausgelassen; wähle beim Import eine lokale Quelle auf dem Zielrechner

interaction-setup-status-fetch-cleaned = { $name }: Zugangsdaten, Abfrageparameter und Fragment aus der Fetch-URL entfernt

interaction-setup-status-push-cleaned = { $name }: Zugangsdaten aus der Push-URL entfernt

interaction-setup-status-push-omitted = { $name }: Nicht unterstützte Push-URL ausgelassen

interaction-teleport-title = Teleportieren

interaction-teleport-intro = Der Branch, seine vorgemerkten und nicht vorgemerkten Änderungen sowie die unversionierten Dateien kommen auf dem ausgewählten Rechner in einem neuen Worktree oder Repository an. Hier wird nichts geändert.

interaction-teleport-to = Nach

interaction-teleport-from = Von

interaction-teleport-looking = Wird dort gesucht…

interaction-teleport-cancel = Abbrechen

interaction-teleport-send = Senden

interaction-teleport-no-machine = Kein anderer Rechner gefunden: Gib unten einen SSH-Host ein oder füge einen zu ~/.ssh/config hinzu.

interaction-teleport-here = Dieser Rechner

interaction-teleport-distros = WSL-Distributionen werden aufgelistet…

interaction-teleport-host-hint = Anderer SSH-Host: user@host

interaction-teleport-use = Verwenden

interaction-teleport-into = Ziel

interaction-teleport-clones = Dort wird nach Klonen dieses Projekts gesucht…

interaction-teleport-other = Neuer Worktree eines anderen Repositorys dort

interaction-teleport-create = Neues Repository aus den übertragenen Daten

interaction-teleport-branch = Branch dort; leer für einen losgelösten Checkout

interaction-teleport-worktree = Neuer Worktree

interaction-teleport-cancelling = Wird abgebrochen…

interaction-teleport-stopping = Wird beim nächsten Schritt angehalten; erstellte Daten werden zurückgenommen.

interaction-teleport-unpacking = Die Arbeit wird dort entpackt; der Vorgang kann jetzt nicht mehr angehalten werden. Bei einem Fehler werden erstellte Daten zurückgenommen.

interaction-teleport-detached = losgelöst bei { $commit }

interaction-teleport-found = Neuer Worktree von { $path }

interaction-teleport-clone = Zuerst dort erstellter Klon von { $url }

interaction-teleport-confirm = Das Bundle ist { $size } groß und überschreitet { $threshold }. Ziel: { $machine }. Senden?

interaction-teleport-destination = Ziel: { $machine }

interaction-teleport-drop = Ziehe den Tab auf einen Rechner, um seine Arbeit zu teleportieren

interaction-teleport-review = Prüfe das Ziel vor dem Start.

interaction-teleport-finding = WSL-Rechner werden gesucht…

interaction-teleport-other-host = Über das Teleport-Menü des Tabs kannst du einen anderen SSH-Host eingeben.

interaction-teleport-machine = dieser Rechner

interaction-teleport-checking = Beide Rechner werden geprüft…

interaction-teleport-cloning = Das Projekt wird dort geklont…

interaction-teleport-snapshot = Eine Momentaufnahme der Arbeit wird erstellt…

interaction-teleport-bundling = Die Commits werden gebündelt…

interaction-teleport-landing = Wird entpackt und ausgecheckt…

interaction-teleport-cleaning = Wird aufgeräumt…

interaction-teleport-bundle-size = Das Bundle ist { $size } groß.

interaction-teleport-sending = { $sent } von { $total } werden gesendet…

interaction-teleport-bytes = { $value } B

interaction-teleport-scaled = { NUMBER($value, minimumFractionDigits: 1, maximumFractionDigits: 1) } { $unit }

interaction-teleport-error-stopped = Der Vorgang wurde unerwartet beendet.

interaction-teleport-error-stopped-lower = der Vorgang wurde unerwartet beendet.

interaction-teleport-error-pick-machine = Wähle einen Zielrechner für das Teleportieren aus.

interaction-teleport-error-pick-repo = Wähle das Repository aus, in das die Arbeit übertragen wird.

interaction-teleport-error-discovery = Die Rechnersuche wurde beendet; gib über das Teleport-Menü des Tabs einen Host ein.

interaction-teleport-error-host = Der Host wird wie bei ssh angegeben: ein Alias aus ~/.ssh/config oder user@host.

interaction-teleport-error-home = Der persönliche Ordner konnte nicht ermittelt werden

interaction-teleport-error-cancelled = Teleportieren abgebrochen: Es wurde nichts geändert.

interaction-teleport-error-worktree-machine = Der neue Worktree muss sich auf dem Rechner seines Repositorys befinden.

interaction-teleport-error-write-bundle = Das Bundle konnte nicht geschrieben werden.

interaction-teleport-error-no-commit = Hier wurde noch nichts committet: Erstelle zuerst einen Commit und teleportiere dann.

interaction-teleport-error-conflicts = Einige Dateien enthalten Konflikte: Löse diese zuerst.

interaction-teleport-error-shallow = Dies ist ein flacher Klon: Seine Historie ist unvollständig, sodass dem Repository am Ziel notwendige Vorgänger-Commits fehlen würden. Lade zuerst die vollständige Historie herunter (git fetch --unshallow).

interaction-teleport-error-submodules = Dieses Repository enthält Submodule; sie werden beim Teleportieren nicht übertragen.

interaction-teleport-error-head-changed = Der ausgecheckte Commit wurde während der Vorbereitung geändert: Versuche es erneut.

interaction-teleport-error-copy-machine = die Kopie befindet sich auf einem anderen Rechner

interaction-teleport-error-lfs = In Git LFS gespeicherte Dateien sind als Zeigerdateien angekommen; mit LFS: Pull in der Befehlspalette werden die gepushten Inhalte abgerufen.

interaction-teleport-error-folder-the-repository-there = Gib einen Ordner für das Repository dort an.

interaction-teleport-error-local-the-repository-there = Gib für das Repository dort einen absoluten Pfad auf diesem Rechner an.

interaction-teleport-error-folder-the-clone = Gib einen Ordner für den Klon an.

interaction-teleport-error-local-the-clone = Gib für den Klon einen absoluten Pfad auf diesem Rechner an.

interaction-teleport-error-folder-the-new-repository = Gib einen Ordner für das neue Repository an.

interaction-teleport-error-local-the-new-repository = Gib für das neue Repository einen absoluten Pfad auf diesem Rechner an.

interaction-teleport-error-folder-the-new-worktree = Gib einen Ordner für den neuen Worktree an.

interaction-teleport-error-local-the-new-worktree = Gib für den neuen Worktree einen absoluten Pfad auf diesem Rechner an.

interaction-teleport-error-failed = Teleportieren fehlgeschlagen: { $detail }

interaction-teleport-error-snapshot = Eine Momentaufnahme des Arbeitsbaums konnte nicht erstellt werden: { $detail }

interaction-teleport-error-snapshot-left = Ein Teil der Momentaufnahme blieb auf dem Rechner dieses Repositorys zurück: { $detail }

interaction-teleport-error-copy = Kopieren fehlgeschlagen: { $detail }

interaction-teleport-error-remove = Entfernen fehlgeschlagen: { $detail }

interaction-teleport-error-look = Überprüfen fehlgeschlagen: { $detail }

interaction-teleport-error-make = Erstellen fehlgeschlagen: { $detail }

interaction-teleport-error-write = Schreiben fehlgeschlagen: { $detail }

interaction-teleport-error-open = Öffnen fehlgeschlagen: { $detail }

interaction-teleport-error-read = Lesen fehlgeschlagen: { $detail }

interaction-teleport-error-ask = Abfragen fehlgeschlagen: { $detail }

interaction-teleport-error-clone = Klonen fehlgeschlagen: { $detail }

interaction-teleport-error-unpack = Das Bundle konnte am Ziel nicht entpackt werden: { $detail }

interaction-teleport-error-verify = Die Bundle-Prüfung am Ziel ist fehlgeschlagen: { $detail }

interaction-teleport-error-bundle-left = Das Bundle blieb am Ziel zurück: { $detail }

interaction-teleport-error-home-there = Der persönliche Ordner am Ziel konnte nicht ermittelt werden: { $detail }

interaction-teleport-error-hidden-changes = { $path } ist so markiert, dass Git seine Änderungen ignoriert (assume-unchanged oder skip-worktree); sie würden nicht übertragen. Entferne zuerst die Markierung.

interaction-teleport-error-operation-merge = Hier läuft ein Merge: Schließe den Vorgang zuerst ab oder brich ihn ab.

interaction-teleport-error-operation-rebase = Hier läuft ein Rebase: Schließe den Vorgang zuerst ab oder brich ihn ab.

interaction-teleport-error-operation-cherry-pick = Hier läuft ein Cherry-Pick: Schließe den Vorgang zuerst ab oder brich ihn ab.

interaction-teleport-error-operation-revert = Hier läuft ein Revert: Schließe den Vorgang zuerst ab oder brich ihn ab.

interaction-teleport-error-the-repository-there-ssh = Gib für das Repository dort einen absoluten Pfad an. Ziel: { $machine }: /home/me/x oder ~/x.

interaction-teleport-error-the-repository-there-wsl = Gib für das Repository dort einen absoluten Pfad an. Ziel: { $machine }: /home/me/x.

interaction-teleport-error-the-clone-ssh = Gib für den Klon einen absoluten Pfad an. Ziel: { $machine }: /home/me/x oder ~/x.

interaction-teleport-error-the-clone-wsl = Gib für den Klon einen absoluten Pfad an. Ziel: { $machine }: /home/me/x.

interaction-teleport-error-the-new-repository-ssh = Gib für das neue Repository einen absoluten Pfad an. Ziel: { $machine }: /home/me/x oder ~/x.

interaction-teleport-error-the-new-repository-wsl = Gib für das neue Repository einen absoluten Pfad an. Ziel: { $machine }: /home/me/x.

interaction-teleport-error-the-new-worktree-ssh = Gib für den neuen Worktree einen absoluten Pfad an. Ziel: { $machine }: /home/me/x oder ~/x.

interaction-teleport-error-the-new-worktree-wsl = Gib für den neuen Worktree einen absoluten Pfad an. Ziel: { $machine }: /home/me/x.

interaction-teleport-error-complete = Teleportiert. Ziel: { $machine } ({ $size }): { $path }

interaction-teleport-error-existing-folder = { $path } ist am Ziel bereits vorhanden. Ziel: { $machine }. Wähle einen anderen Ordner.

interaction-teleport-error-appeared-folder = { $path } wurde inzwischen am Ziel angelegt. Ziel: { $machine }. Wähle einen anderen Ordner.

interaction-teleport-error-appeared-branch = { $name } wurde inzwischen am Ziel angelegt. Ziel: { $machine }. Wähle einen anderen Branch-Namen.

interaction-teleport-error-diverged = { $name } enthält am Ziel Commits, die hier fehlen. Ziel: { $machine }. Wähle einen anderen Branch-Namen.

interaction-teleport-error-invalid-branch = { $name } ist kein Branch-Name, den Git akzeptiert.

interaction-teleport-error-checked-out = { $name } ist am Ziel bereits in { $path } ausgecheckt. Ziel: { $machine }. Wähle einen anderen Branch-Namen.

interaction-teleport-error-missing-work = Das am Ziel angekommene Bundle enthielt die Arbeit nicht. Ziel: { $machine }.

interaction-teleport-error-hash-format = Das Repository am Ziel verwendet { $theirs }-Hashes, dieses hier { $ours }-Hashes; ihre Commits können nicht kombiniert werden. Ziel: { $machine }.

interaction-teleport-error-partial = Am Ziel sind nur { $arrived } von { $total } des Bundles angekommen. Ziel: { $machine }.

interaction-teleport-error-exit = Exit-Status { $code }

interaction-teleport-error-operation-patch = Hier wird ein Patch angewendet: Schließe den Vorgang zuerst ab oder brich ihn ab.

interaction-scan-picker = Ordner nach Repositorys durchsuchen

interaction-scan-found = Gefundene Repositorys

interaction-scan-scanning = Repositorys werden gesucht…

interaction-scan-add = Zur Liste zuletzt verwendeter Repositorys hinzufügen

interaction-scan-close = Schließen

interaction-scan-stop = Anhalten

interaction-scan-open = Öffnen

interaction-scan-capacity = Fügt neue Einträge hinzu, soweit Platz ist; die Liste enthält höchstens { $max } Einträge

interaction-scan-repo-limit = Nach { $found } Repositorys angehalten: Wähle einen tiefer liegenden Ordner aus, um den Rest zu sehen.

interaction-scan-folder-limit = Nach dem Durchsuchen von { $folders } Ordnern angehalten: Wähle einen tiefer liegenden Ordner aus, um den Rest zu sehen.

interaction-scan-asked = Angehalten: Bisher { $found } gefunden.

interaction-scan-progress = { $folders } Ordner durchsucht, { $repositories } Repositorys gefunden…

interaction-scan-empty = Keine Repositorys innerhalb von { $depth } Ordnerebenen unter diesem Ordner gefunden. Versteckte Ordner sowie Ordner wie node_modules, target und build werden nicht durchsucht.

interaction-scan-added = { $added ->
        [one] 1 Repository zur Liste zuletzt verwendeter Repositorys hinzugefügt
       *[other] { $added } Repositorys zur Liste zuletzt verwendeter Repositorys hinzugefügt
    }

interaction-scan-added-existing = { $added ->
        [one] 1 Repository zur Liste zuletzt verwendeter Repositorys hinzugefügt
       *[other] { $added } Repositorys zur Liste zuletzt verwendeter Repositorys hinzugefügt
    } ({ $had } bereits vorhanden)

interaction-scan-added-full = { $added ->
        [one] 1 Repository zur Liste zuletzt verwendeter Repositorys hinzugefügt
       *[other] { $added } Repositorys zur Liste zuletzt verwendeter Repositorys hinzugefügt
    } ({ $room ->
        [one] 1 Repository hatte keinen Platz
       *[other] { $room } Repositorys hatten keinen Platz
    }: Die Liste enthält höchstens { $max } Einträge; entferne einige, um Platz zu schaffen)

interaction-scan-added-both = { $added ->
        [one] 1 Repository zur Liste zuletzt verwendeter Repositorys hinzugefügt
       *[other] { $added } Repositorys zur Liste zuletzt verwendeter Repositorys hinzugefügt
    } ({ $had } bereits vorhanden; { $room ->
        [one] 1 Repository hatte keinen Platz
       *[other] { $room } Repositorys hatten keinen Platz
    }: Die Liste enthält höchstens { $max } Einträge; entferne einige, um Platz zu schaffen)

interaction-scan-permission = gitcraft darf { $path } nicht durchsuchen.

interaction-scan-gone = { $path } ist nicht mehr vorhanden.

interaction-scan-read-error = Durchsuchen fehlgeschlagen: { $detail }

interaction-drop-folder-not-repo = { $name } liegt nicht in einem Git-Repository: Ziehe einen Repository-Ordner hierher, um ihn zu öffnen

interaction-drop-folder-error = { $name } konnte nicht geöffnet werden: { $error }

interaction-drop-not-applied = { $name } wurde nicht angewendet: { $error }

interaction-drop-closed = { $name } wurde nicht angewendet: Der Tab des zugehörigen Repositorys wurde geschlossen

interaction-drop-unsupported = { $name } kann nicht geöffnet werden: Ziehe einen Ordner hierher, um ihn zu öffnen, oder eine .patch-, .diff-, .eml- oder .mbox-Datei, um sie anzuwenden

interaction-drop-failed = { $name } ist fehlgeschlagen: { $error }

interaction-drop-failed-following = { $name } ist fehlgeschlagen: { $error } ({ $count ->
        [one] deshalb wurde der danach abgelegte Patch nicht angewendet
       *[other] deshalb wurden die { $count } danach abgelegten Patches nicht angewendet
    })

interaction-drop-show-repo = Zeige den Tab des zugehörigen Repositorys und lege { $name } dort ab, um den Patch anzuwenden

interaction-drop-open-repo = Um { $name } anzuwenden, muss zuerst ein Repository geöffnet sein: Öffne eines und lege den Patch dort ab

interaction-drop-hint-repo = Ziehe einen Ordner hierher, um ihn zu öffnen, oder einen Patch, um ihn hier anzuwenden

interaction-drop-hint-folder = Ziehe einen Ordner hierher, um sein Repository zu öffnen

interaction-draft-restored = gitcraft wurde unerwartet beendet: Deine Entwürfe und Tabs wurden wiederhergestellt

interaction-draft-cut = Ein Teil deiner Eingaben in { $name } ist zu lang für die Wiederherstellung nach einem Absturz: Nicht alles könnte danach wiederhergestellt werden

interaction-draft-failed = Deine Eingaben konnten nicht gespeichert werden: { $detail }

interaction-browser-select = Ordner auswählen

interaction-browser-select-current = Diesen Ordner auswählen

interaction-browser-back = Zurück

interaction-browser-hidden = Versteckte Ordner

interaction-browser-up = Übergeordneter Ordner

interaction-browser-home = Persönlicher Ordner

interaction-browser-reload = Erneut auflisten

interaction-browser-is-repo = Dieser Ordner ist ein Git-Repository.

interaction-browser-empty = Hier gibt es keine Ordner.

interaction-browser-repository = Repository

interaction-browser-repo-label = { $name }, Repository

interaction-browser-folder-label = { $name }, Ordner

interaction-browser-connecting = Verbindung zu { $host } wird hergestellt…

interaction-browser-limit = Nur die ersten { $max } Ordner werden aufgelistet.

interaction-browser-missing = Auf { $host } gibt es keinen Ordner { $dir }.

interaction-browser-list-failed = Der Ordner { $dir } auf { $host } konnte nicht aufgelistet werden: { $detail }

interaction-browser-list-invalid = Der Ordner { $dir } auf { $host } konnte nicht aufgelistet werden.

interaction-launch-unknown-option = unbekannte Option { $flag }

interaction-launch-with-usage = { $reason }

    { $usage }

interaction-launch-scheme-0 = Kein Link, den gitcraft öffnen kann (zu lang)

interaction-launch-scheme-1 = Kein Link, den gitcraft öffnen kann (gitcraft:// fehlt)

interaction-launch-scheme-2 = Kein Link, den gitcraft öffnen kann (?url= fehlt)

interaction-launch-scheme-3 = Kein Link, den gitcraft öffnen kann (unterstützt wird nur gitcraft://open?url=…)

interaction-launch-scheme-4 = Kein Link, den gitcraft öffnen kann (url ist zweimal angegeben)

interaction-launch-scheme-5 = Kein Link, den gitcraft öffnen kann (nur url= wird akzeptiert)

interaction-launch-scheme-6 = Kein Link, den gitcraft öffnen kann (url= fehlt)

interaction-launch-web-0 = gitcraft kann den Link { $url } nicht öffnen: der Link ist zu lang

interaction-launch-web-1 = gitcraft kann den Link { $url } nicht öffnen: der Link enthält Leerzeichen oder Steuerzeichen

interaction-launch-web-2 = gitcraft kann den Link { $url } nicht öffnen: nur https://- oder http://-Links werden geöffnet

interaction-launch-web-3 = gitcraft kann den Link { $url } nicht öffnen: der Host ist kein gültiger Hostname

interaction-launch-web-4 = gitcraft kann den Link { $url } nicht öffnen: der Pfad gehört nicht zu einer Forge

interaction-launch-web-5 = gitcraft kann den Link { $url } nicht öffnen: der Link verweist nicht auf ein Repository, einen Pull Request, einen Commit oder eine Datei

interaction-launch-line = { $value } ist keine Zeilennummer (die erste Zeile ist 1)

interaction-launch-compare = Gib die beiden Commits als a..b (oder a...b) an, statt { $value }

interaction-launch-rev-option = { $value } ist kein Commit: Die Angabe beginnt mit -

interaction-launch-rev-name = { $value } ist kein Commit-Name

interaction-launch-file = { $path } ist keine Datei

interaction-launch-folder = Ordner nicht gefunden: { $path }

interaction-launch-editor = { $name }: Beende oder schließe zuerst den Konflikt- oder Rebase-Editor und führe dann den Befehl erneut aus

interaction-launch-directory = { $path } ist ein Ordner: Gib eine Datei an (oder öffne den Ordner mit gitcraft { $path })

interaction-launch-missing-linked-file = { $path } ist nicht in { $root }: Führe Fetch aus und öffne den Link erneut

interaction-launch-missing-linked-commit = Commit { $hash } ist nicht in { $root }: Führe Fetch aus und öffne den Link erneut

interaction-launch-commits-text = Die zu vergleichenden Commits sind kein gültiger Text

interaction-launch-commit-text = Der Commit ist kein gültiger Text

interaction-launch-no-commit = Kein Commit angegeben

interaction-launch-too-many = zu viele Argumente

interaction-launch-log-count = log erwartet eine Datei

interaction-launch-blame-count = blame erwartet eine Datei und optional :<line>

interaction-launch-show-count = show erwartet einen Commit

interaction-launch-compare-count = compare erwartet zwei Commits als a..b

interaction-launch-dialog = Dieser Befehl öffnet einen Dialog im Fenster

interaction-launch-percent = eine ungültige %-Kodierung

interaction-launch-not-text = kein gültiger Text

interaction-launch-linked-pr = { $root } hat { $repo } nur als zusätzliches Remote; die Pull Requests werden für origin angezeigt: Öffne #{ $number } auf der Forge oder klone { $repo } selbst

interaction-start-error-unresponsive = gitcraft läuft bereits, antwortet aber nicht. Schließe es (oder beende es im Task-Manager) und starte gitcraft erneut.

interaction-start-error-cwd-text = gitcraft läuft bereits. Der Ordnername kann nicht übergeben werden, weil er kein gültiges UTF-8 ist.

interaction-start-error-arg-text = gitcraft läuft bereits. Ein Name in dieser Befehlszeile kann nicht übergeben werden, weil er kein gültiges UTF-8 ist. Öffne ihn stattdessen im laufenden Fenster.

interaction-start-error-native-supported = Das native Ereignis enthielt keinen unterstützten gitcraft-Link

interaction-start-error-native-link = Das native URL-Ereignis enthielt keinen gitcraft://-Link

interaction-start-error-native-long = Der gitcraft-Link ist zu lang (höchstens 4096 Bytes)

interaction-start-error-native-missing = Das native URL-Ereignis enthielt keinen URL-Text

interaction-start-error-native-thread = Native URL-Ereignisse erfordern den Anwendungsthread

interaction-start-error-native-installed = Der Handler für native URLs ist bereits installiert

interaction-start-error-open-first = Öffne zuerst ein Repository

interaction-start-error-no-version = keine Version

interaction-start-error-no-cmd = keine Befehlszeile

interaction-start-error-cmd-text = die Befehlszeile ist kein gültiger Text

interaction-start-error-no-kind = kein Anfragetyp

interaction-start-error-no-repo = kein oder kein gültiges Repository

interaction-start-error-unknown-op = dieses gitcraft kennt den Vorgang nicht

interaction-start-error-no-path = kein Pfad

interaction-start-error-path-long = der Pfad ist zu lang

interaction-start-error-path-control = der Pfad enthält Steuerzeichen

interaction-start-error-cmd-invalid = keine von gitcraft unterstützte Befehlszeile

interaction-start-error-cmd-long = die Befehlszeile enthält Steuerzeichen oder ist zu lang

interaction-start-error-cwd = gitcraft kann den Startordner nicht bestimmen: { $detail }

interaction-start-error-abs-path = { $path } ist kein absoluter Pfad

interaction-start-error-path-text = gitcraft läuft bereits. { $path } kann nicht übergeben werden, weil der Name kein gültiges UTF-8 ist. Öffne ihn stattdessen im laufenden Fenster.

interaction-start-error-dock-overflow = { $count } Dock-Aktionen überschritten die Warteschlangengrenze; wähle sie erneut aus

interaction-start-error-link-overflow = { $count } native Links überschritten die Warteschlangengrenze; öffne sie erneut

interaction-start-error-refused = Das laufende gitcraft konnte die Anfrage nicht übernehmen: { $reason }.

interaction-start-error-open-path = { $path } kann nicht geöffnet werden: { $reason }.

interaction-start-error-wire-version = dieses gitcraft verwendet Version { $version }, nicht { $other }

interaction-start-error-wire-kind = dieses gitcraft unterstützt "{ $kind }" nicht

interaction-start-error-portable-translocated = Der portable Modus ist aus: macOS führt diese heruntergeladene Kopie aus einem temporären Ordner aus. Führe xattr -dr com.apple.quarantine für gitcraft.app aus und starte die Anwendung erneut.

interaction-start-error-portable-write = Der portable Modus ist aus: gitcraft kann hier nicht schreiben: { $detail }. Die Einstellungen werden diesmal in deinen Anwendungsdaten gespeichert.

interaction-diagnostics-title = gitcraft-Diagnose

interaction-diagnostics-system = System

interaction-diagnostics-graphics = Grafik

interaction-diagnostics-unknown-adapter = unbekannt (kein wgpu-Adapter)

interaction-diagnostics-jobs = Hintergrundaufgaben

interaction-diagnostics-processes = Verwaltete Prozesse

interaction-diagnostics-backend = Git-Lese-Backend

interaction-diagnostics-missing-tool = nicht gefunden (oder keine Antwort)

interaction-diagnostics-channel = { $version } (Kanal { $channel })

interaction-diagnostics-jobs-count = { $active }/{ $workers } aktiv, { $queued }/{ $capacity } in der Warteschlange (Höchststand { $peak })

interaction-diagnostics-process-count = { $active } aktiv, { $queued } in der Warteschlange, { $started } gestartet, Höchststand { $peak }

interaction-diagnostics-backend-count = { $native } native Lesezugriffe, { $fallback } Lesezugriffe über Ersatzpfade, { $cli } CLI-Aufrufe

interaction-diagnostics-backend-fallback = Git-Ersatzpfad für { $operation }

interaction-diagnostics-auth-ok = { $version }, Anmeldestatus bestätigt

interaction-diagnostics-auth-failed = { $version }, Prüfung des Anmeldestatus fehlgeschlagen

interaction-diagnostics-signed-in = { $version }, angemeldet

interaction-diagnostics-signed-out = { $version }, nicht angemeldet

interaction-diagnostics-auth-unknown = { $version }, Anmeldung unbekannt

interaction-diagnostics-no-repo = Kein Repository geöffnet: keine Git-Einstellungen.

interaction-diagnostics-settings-failed = Git-Einstellungen konnten nicht gelesen werden.

interaction-diagnostics-settings-empty = Git-Einstellungen: Keine der aufgeführten Einstellungen ist gesetzt.

interaction-diagnostics-settings-heading = Wirksame Git-Einstellungen (Wert · Geltungsbereich · Dateiname):

interaction-diagnostics-panic-heading = Letzte Panic (lokales Protokoll; Pfade und bekannte Geheimnisformen entfernt):

interaction-diagnostics-recent-heading = Letzte Vorgänge (Argumente, Ausgabe und Pfade ausgelassen):

interaction-diagnostics-repository-here = # Repository auf diesem Rechner

interaction-diagnostics-repository-there = # Repository auf einem anderen Rechner (WSL oder SSH)

interaction-diagnostics-withheld-value = (konfiguriert; Wert zurückgehalten)

interaction-diagnostics-withheld-file = (Name der Ursprungsdatei zurückgehalten)

interaction-diagnostics-scope-system = System

interaction-diagnostics-scope-global = Global

interaction-diagnostics-scope-local = Repository

interaction-diagnostics-scope-worktree = Worktree

interaction-diagnostics-scope-command = Befehlszeile

interaction-diagnostics-git-missing = nicht gefunden ({ $detail })

interaction-diagnostics-issue-prompt = Bitte beschreibe, was passiert ist und wie es sich reproduzieren lässt.

interaction-diagnostics-issue-rest = [Die übrigen Diagnosedaten befinden sich in der Zwischenablage.]

interaction-diagnostics-issue-title = Fehlerbericht

interaction-doctor-invalid-config = Ungültige Antwort für die Netzwerkkonfiguration

interaction-doctor-tls-unverified = TLS-Zertifikatskette: NICHT geprüft — die Zertifikatsprüfung ist in der Git-Konfiguration oder -Umgebung deaktiviert

interaction-doctor-http-unencrypted = TLS-Zertifikatskette: bei einem unverschlüsselten HTTP-Remote nicht verwendet

interaction-doctor-ssl-env = Git GIT_SSL_NO_VERIFY: Zertifikatsprüfung deaktiviert

interaction-doctor-ssh-env = Git-SSH-Umgebungsüberschreibung: konfiguriert (Befehl zurückgehalten; kann die SSH-Konfiguration überschreiben)

interaction-doctor-cli-config = GitHub- und GitLab-CLI-Clients verwenden ihre eigene CLI-Konfiguration und -Umgebung.

interaction-doctor-ssh-unavailable = SSH ProxyJump / ProxyCommand: ssh -G nicht verfügbar; prüfe die SSH-Konfiguration auf dem Rechner des Repositorys

interaction-doctor-ssh-remotes = SSH ProxyJump / ProxyCommand: gilt für SSH-Remotes

interaction-doctor-endpoint-gone = Der ausgewählte Endpunkt existiert nicht mehr

interaction-doctor-fetch-only = Verbindungstests lesen den Fetch-Pfad. Push-Anmeldungen können auf der Seite für HTTPS-Konten geprüft und entfernt werden; Schreibrechte werden erst beim tatsächlichen Push geprüft.

interaction-doctor-network-only = Wähle ein HTTPS-, HTTP- oder SSH-Remote aus, um die Netzwerkverbindung zu testen

interaction-doctor-proxy-auth = 407: Der Proxy verlangt ein Passwort

interaction-doctor-dns-failed = DNS: Der Host oder Proxy konnte nicht aufgelöst werden

interaction-doctor-ssh-host = SSH-Hostprüfung fehlgeschlagen; prüfe den Hostschlüssel des Servers auf dem Rechner des Repositorys

interaction-doctor-tls-failed = TLS: Zertifikatskette oder Handshake fehlgeschlagen; prüfe die konfigurierte Zertifizierungsstelle und den Hostnamen

interaction-doctor-auth-failed = Authentifizierung: Der Server hat dieses Konto abgelehnt oder es ist keine unbeaufsichtigte Anmeldung verfügbar

interaction-doctor-tcp-failed = TCP: Keine Verbindung zum Server oder Proxy möglich, oder die Verbindung ist fehlgeschlagen

interaction-doctor-unknown-trace = Git konnte ls-remote nicht abschließen; prüfe das Vorgangsprotokoll des Repositorys auf Details. Es kann keine Transportphase zuverlässig abgeleitet werden.

interaction-doctor-stage-dns = DNS

interaction-doctor-stage-tcp = TCP

interaction-doctor-stage-tls = TLS-Zertifikatskette (von Git konfigurierte CA-Vertrauensstellung)

interaction-doctor-stage-ssh = SSH-Transport-Handshake

interaction-doctor-stage-authentication = Authentifizierung

interaction-doctor-state-accepted = für diesen Lesezugriff akzeptiert (das Repository ist möglicherweise öffentlich)

interaction-doctor-state-complete = über den konfigurierten Transport abgeschlossen

interaction-doctor-state-earlier = zuvor in diesem Ablauf abgeschlossen

interaction-doctor-state-before-failure = vor dem Fehler abgeschlossen

interaction-doctor-state-failed = fehlgeschlagen

interaction-doctor-state-unconfirmed = nicht bestätigt

interaction-doctor-stage-state = { $stage }: { $state }

interaction-doctor-value-none = keine

interaction-doctor-value-withheld = konfiguriert (Wert zurückgehalten)

interaction-doctor-value-proxy-env = nicht konfiguriert; die Umgebung gilt

interaction-doctor-value-disabled = ausdrücklich deaktiviert

interaction-doctor-value-direct = direkt (einschließlich NO_PROXY-Ausnahmen)

interaction-doctor-value-default = Git-Standard

interaction-doctor-value-ca = benutzerdefinierter CA-Speicherort konfiguriert

interaction-doctor-value-command = konfiguriert (Befehl zurückgehalten; kann die SSH-Konfiguration überschreiben)

interaction-doctor-value-bypass = Ausnahmeliste konfiguriert

interaction-doctor-proxy = Git http.proxy: { $value }

interaction-doctor-remote-proxy = Git-Remote-Proxyüberschreibung: { $value }

interaction-doctor-rest = Forge-REST-Client (dieser Rechner): { $value }

interaction-doctor-ssh-command = SSH-Befehlsüberschreibung: { $value }

interaction-doctor-ssh-jump = SSH proxyjump: { $value }

interaction-doctor-ssh-proxy = SSH proxycommand: { $value }

interaction-doctor-key-value = { $key }: { $value }

interaction-doctor-elapsed-ok = ls-remote: in { NUMBER($seconds, minimumFractionDigits: 2, maximumFractionDigits: 2) } s abgeschlossen

interaction-doctor-elapsed-failed = ls-remote: nach { NUMBER($seconds, minimumFractionDigits: 2, maximumFractionDigits: 2) } s fehlgeschlagen

interaction-theme-file-base16 = kein Base16- oder Base24-Farbschema

interaction-theme-file-json = kein lesbares JSON

interaction-theme-file-vscode = ein fehlerhaftes VS-Code-Farbschema

interaction-theme-file-extension = keine .json- oder .yaml-Datei

interaction-theme-file-base = kein Basisfarbschema

interaction-theme-file-folder = kein Ordner zum Speichern von Farbschemas

interaction-theme-file-extends = kein Farbschema „{ $name }“ zum Erweitern

interaction-theme-file-colour = „{ $key }“ ist keine Farbe wie #1e1e2e

interaction-theme-file-unknown = keine Farbe namens { $keys } (siehe die Schlüssel einer gespeicherten Kopie)

interaction-theme-file-list = „{ $key }“ ist keine Liste von Farben

interaction-theme-file-item = „{ $key }“ enthält einen Wert, der keine Farbe ist

interaction-theme-file-length = „{ $key }“ benötigt { NUMBER($needed) } Farben, enthält aber { NUMBER($actual) }

interaction-theme-file-credit-base16 = Base16-Farbschema

interaction-theme-file-credit-base16-author = Base16-Farbschema · { $author }

interaction-theme-file-credit-vscode = VS-Code-Farbschema

interaction-theme-file-credit-vscode-author = VS-Code-Farbschema · { $author }

interaction-theme-file-credit-own = Eigenes Farbschema

interaction-theme-file-credit-own-author = Eigenes Farbschema · { $author }

interaction-theme-file-file-error = { $file }: { $error }

interaction-recent-status-unborn = { $branch } · noch keine Commits

interaction-recent-status-detached = losgelöst bei { $hash }

interaction-recent-status-missing = Ordner nicht gefunden

interaction-recent-status-not-repo = kein Repository mehr

interaction-recent-status-timeout = hat nicht rechtzeitig geantwortet

interaction-recent-status-failed = konnte nicht gelesen werden

interaction-shell-prose-home = Kein Benutzerordner

interaction-shell-prose-files = Dateien (GNOME)

interaction-shell-prose-description = Ein kleiner visueller Git-Client

interaction-shell-prose-links = Öffnet gitcraft://-Links aus dem Browser in gitcraft

interaction-home-fullscreen = Vollbild aktivieren

interaction-setup-author-rule-syntax = Die Autorenregel „{ $host }“ passt möglicherweise nicht zum gewünschten Remote. Verwende Host/Namensraum, zum Beispiel github.com/team/x; behalte bei Bedarf einen numerischen Port hinter dem Host bei. Prüfe sie in den Profileinstellungen.
