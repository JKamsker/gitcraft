# A workspace's commits as a file, and such a file opened (#173 item 10).

workspace-manifest-menu = In einem Manifest festhalten…
workspace-manifest-link = Manifest öffnen…
workspace-manifest-link-tip = Öffnet genau die Commits eines gespeicherten Arbeitsbereichs, jeden in einem neuen Worktree
workspace-manifest-filter = Arbeitsbereich-Manifest

workspace-manifest-pin-title = „{ $name }“ festhalten
workspace-manifest-pin-intro = Speichert den ausgecheckten Commit jedes Repositorys, woher er zu bekommen ist und Pfad und Commit jedes Submoduls darin. Dateien kommen nicht hinein, auch nicht, wo die Repositorys auf diesem Computer liegen, und Webadressen verlieren Benutzer, Passwort und Abfrage.
workspace-manifest-unborn = Es hat noch keine Commits, also gibt es nichts festzuhalten.
workspace-manifest-uncommitted = { $count ->
        [one] { $count } nicht committete Änderung ist nicht im Commit: Wer ihn öffnet, bekommt sie nicht.
       *[other] { $count } nicht committete Änderungen sind nicht im Commit: Wer ihn öffnet, bekommt sie nicht.
    }
workspace-manifest-no-remote = Es hat kein für andere erreichbares Remote. Nur ein Repository, das den Commit schon hat, kann ihn öffnen.
workspace-manifest-unpublished = Von keinem Remote ist bekannt, dass es diesen Commit hat. Pushe ihn zuerst, damit andere ihn bekommen.
workspace-manifest-submodules = { $count ->
        [one] mit { $count } Submodul-Commit
       *[other] mit { $count } Submodul-Commits
    }
workspace-manifest-submodules-unpublished = { $count ->
        [one] Von keinem Remote ist bekannt, dass es den Commit des Submoduls { $paths } hat. Pushe ihn dort zuerst.
       *[other] Von keinem Remote ist bekannt, dass es die Commits der Submodule { $paths } hat. Pushe sie dort zuerst.
    }
workspace-manifest-unreadable = Es kann nicht gespeichert werden: Ein Manifest enthält jedes Repository des Arbeitsbereichs. Behebe, was oben steht, und prüfe erneut, oder nimm das Repository aus dem Arbeitsbereich.
workspace-manifest-label = Kennzeichnung
workspace-manifest-label-none = Keine
workspace-manifest-label-known-working = Funktioniert nachweislich
workspace-manifest-label-customer-reproduction = Kundenfall
workspace-manifest-save = Speichern…
workspace-manifest-save-title = Manifest speichern
workspace-manifest-saved = Gespeichert unter { $path }.
workspace-manifest-again = Erneut prüfen
workspace-manifest-close = Schließen

workspace-manifest-open-title = Manifest öffnen
workspace-manifest-open-named = „{ $name }“ öffnen
workspace-manifest-open-intro = Jedes Repository wird beim Commit aus dem Manifest geöffnet, losgelöst, in einem neuen Worktree. Ein fehlender Commit wird nicht abgerufen, kein Branch springt ein, und deine Checkouts bleiben, wie sie sind.
workspace-manifest-branch-tip = Der Branch, auf dem es beim Festhalten war. Nur der Commit zählt.
workspace-manifest-ready = { $path } hat den Commit.
workspace-manifest-lacks = { $path } hat diesen Commit nicht. Rufe dort ab und prüfe erneut.
workspace-manifest-other-submodule = In { $path } hält dieser Commit einen anderen Commit des Submoduls { $submodule } fest als das Manifest.
workspace-manifest-no-repository = Kein gitcraft hier bekanntes Repository hat dieses Remote. Klone es zuerst oder wähle seinen Ordner.
workspace-manifest-failed = { $path } konnte nicht gelesen werden: { $detail }
workspace-manifest-remote = Aus einem Manifest können keine Worktrees eines Repositorys auf einem anderen Rechner angelegt werden.
workspace-manifest-choose = Ordner wählen…
workspace-manifest-folder = Neue Worktrees in
workspace-manifest-folder-whole = Gib den vollständigen Pfad eines Ordners auf diesem Rechner an.
workspace-manifest-browse = Durchsuchen…
workspace-manifest-create = { $count ->
        [0] Worktrees anlegen
        [one] { $count } Worktree anlegen
       *[other] { $count } Worktrees anlegen
    }
workspace-manifest-made = Geöffnet in { $path }
workspace-manifest-submodules-empty = { $count ->
        [one] Sein { $count } Submodul ist noch nicht ausgecheckt: Öffne den Worktree und aktualisiere es dort.
       *[other] Seine { $count } Submodule sind noch nicht ausgecheckt: Öffne den Worktree und aktualisiere sie dort.
    }
workspace-manifest-kept = Sie sind im Arbeitsbereich „{ $name }“.
workspace-manifest-occupied = Unter { $path } gibt es schon etwas
workspace-manifest-no-commit = Der Commit ist nicht mehr da
workspace-manifest-wait = Worktrees eines Manifests werden noch angelegt: Warte, bis das abgeschlossen ist, bevor du das Profil wechselst
workspace-manifest-moved = Der Worktree unter { $path } wurde angelegt, steht aber nicht auf dem Commit: Ein Hook hat vielleicht etwas anderes ausgecheckt. Entferne ihn, bevor du es noch einmal versuchst.
workspace-manifest-made-other-submodule = Der Worktree unter { $path } wurde auf dem Commit angelegt, dieser hält aber einen anderen Commit des Submoduls { $submodule } fest als das Manifest.
workspace-manifest-hook = Er ist vollständig, aber git hat danach ein Problem gemeldet, vermutlich aus einem Hook: { $detail }

workspace-manifest-not-one = Das ist kein gitcraft-Arbeitsbereich-Manifest.
workspace-manifest-too-big = Diese Datei ist zu groß für ein Arbeitsbereich-Manifest.
workspace-manifest-newer = Dieses Manifest hat Version { $version } und braucht ein neueres gitcraft.
workspace-manifest-damaged = Dieses Manifest kann nicht verwendet werden: { $detail }
