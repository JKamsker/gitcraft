# Build-Ausgabe von Arbeitsverzeichnissen löschen, sie in den Ruhezustand versetzen und zurückholen (#173 Punkt 5).

worktree-storage-title = Arbeitsverzeichnis-Speicher
worktree-storage-palette = Arbeitsverzeichnis-Speicher: aufräumen oder Ruhezustand…
worktree-storage-palette-hint = Arbeitsverzeichnis
worktree-storage-menu = Speicher…
worktree-storage-menu-tip = Die Build-Ausgabe dieses Arbeitsverzeichnisses löschen oder es in den Ruhezustand versetzen: ganz weglegen und später zurückholen
worktree-storage-intro = Gibt den Platz von Arbeitsverzeichnissen frei, in denen gerade nicht gearbeitet wird. Build-Ausgabe ist, was Cargo im target-Ordner erzeugt hat; der nächste Build erzeugt sie wieder. Ein Arbeitsverzeichnis im Ruhezustand wird ganz weggelegt, samt ignorierten Dateien, und sein Branch bleibt.
worktree-storage-remote = Arbeitsverzeichnisse auf einem anderen Rechner können von hier weder aufgeräumt noch in den Ruhezustand versetzt werden.
worktree-storage-none = Dieses Repository hat keine verknüpften Arbeitsverzeichnisse.
worktree-storage-look = Ansehen
worktree-storage-build-kept = Build-Ausgabe nicht angeboten: { $why }
worktree-storage-build-scope = { $path } · { $count ->
        [one] { $count } Eintrag
       *[other] { $count } Einträge
    }
worktree-storage-build-left = { $count ->
        [one] { $count } weiterer Eintrag in target wurde nicht als Cargos erkannt und bleibt
       *[other] { $count } weitere Einträge in target wurden nicht als Cargos erkannt und bleiben
    }
worktree-storage-build-agree = Diese endgültig löschen und { $size } freigeben
worktree-storage-build-delete = Build-Ausgabe löschen
worktree-storage-hibernate-kept = Kein Ruhezustand möglich: { $why }
worktree-storage-untracked = { $count ->
        [one] { $count } nicht versionierte Datei: Committe, ignoriere oder entferne sie zuerst
       *[other] { $count } nicht versionierte Dateien: Committe, ignoriere oder entferne sie zuerst
    }
worktree-storage-hibernate-agree = Dieses Arbeitsverzeichnis weglegen ({ $size }, mit { $ignored ->
        [one] { $ignored } ignorierten Eintrag
       *[other] { $ignored } ignorierten Einträgen
    } von { $ignored-size }). Sein Platz wird erst frei, wenn der aufbewahrte Ordner gelöscht wird.
worktree-storage-hibernate = In den Ruhezustand
worktree-storage-hibernated-heading = Arbeitsverzeichnisse im Ruhezustand
worktree-storage-hibernated-none = Keine.
worktree-storage-stands-kept = In den Ruhezustand versetzt { $when }, bei { $commit }. Sein Ordner ist ganz aufbewahrt; ihn zu löschen gibt den Platz frei.
worktree-storage-stands-purged = In den Ruhezustand versetzt { $when }, bei { $commit }. Sein Ordner wurde gelöscht; Wiederherstellen checkt den Commit neu aus.
worktree-storage-returned = In den Ruhezustand versetzt { $when }, bei { $commit }. Er ist wieder an seinem Platz, aber das Wiederherstellen brach vorher ab: Stelle ihn noch einmal wieder her, um es abzuschließen.
worktree-storage-occupied = An seinem Platz liegt jetzt etwas, dorthin kann es nicht zurück.
worktree-storage-branch-gone = Seinen Branch gibt es nicht mehr: losgelöst bei seinem Commit.
worktree-storage-branch-moved = Sein Branch steht jetzt bei { $to }: losgelöst bei seinem Commit.
worktree-storage-branch-elsewhere = Sein Branch ist in { $path } ausgecheckt: losgelöst bei seinem Commit.
worktree-storage-restore = Wiederherstellen
worktree-storage-purge = Aufbewahrten Ordner löschen…
worktree-storage-purge-sure = { $ignored ->
        [0] Den aufbewahrten Ordner und sein Reflog endgültig löschen?
        [one] Den aufbewahrten Ordner, sein Reflog und seinen { $ignored } ignorierten Eintrag endgültig löschen?
       *[other] Den aufbewahrten Ordner, sein Reflog und seine { $ignored } ignorierten Einträge endgültig löschen?
    }
worktree-storage-repositories = Im aufbewahrten Ordner liegen eigene Repositorys, deren Commits vielleicht nirgends sonst sind: { $paths }
worktree-storage-forget = Vergessen…
worktree-storage-forget-sure = Endgültig vergessen?
worktree-storage-forget-tip = Entfernt diesen Eintrag und das, was seinen Commit hält, falls kein Branch ihn hat.
worktree-storage-changed = Nichts geschehen: Es hat sich seit dem Ansehen geändert. Sieh es erneut an.
worktree-storage-deleted = Build-Ausgabe gelöscht, { $freed } freigegeben.
worktree-storage-deleted-partly = { $freed } freigegeben, aber { $count ->
        [one] { $count } Eintrag konnte
       *[other] { $count } Einträge konnten
    } nicht gelöscht werden. Der erste: { $path }: { $error }
worktree-storage-hibernated = { $path } ist im Ruhezustand.
worktree-storage-purged = Der aufbewahrte Ordner wurde gelöscht. Das Arbeitsverzeichnis lässt sich weiter aus seinem Commit wiederherstellen.
worktree-storage-forgotten = Vergessen.
worktree-storage-back-whole = Wiederhergestellt, wie es war.
worktree-storage-back-new = Wiederhergestellt: neu ausgecheckt.

worktree-hibernate-unknown = Dieses Arbeitsverzeichnis im Ruhezustand ist nicht mehr verzeichnet, oder ein neueres gitcraft hat seinen Eintrag geschrieben
worktree-hibernate-still-kept = Sein Ordner ist noch aufbewahrt. Stelle ihn wieder her oder lösche zuerst den aufbewahrten Ordner.
worktree-hibernate-too-big = Sein Eintrag wäre zu groß, um wieder gelesen zu werden: Die Pfade darin sind zu lang.
worktree-hibernate-occupied = An { $path } liegt schon etwas
worktree-hibernate-own-refs = Es hat eine eigene Referenz (refs/worktree) auf ein Tag oder ein anderes Objekt, das kein Commit ist und nicht dafür aufbewahrt werden könnte. Lösche diese Referenz oder lass sie auf einen Commit zeigen.
worktree-hibernate-purged = Sein aufbewahrter Ordner wurde gerade gelöscht. Stelle es noch einmal wieder her, damit es neu ausgecheckt wird.
worktree-hibernate-moved = Es ist wieder an { $path }, aber nicht auf seinem Commit: Ein Hook hat vielleicht etwas anderes ausgecheckt. Stelle es noch einmal wieder her, um es so zu behalten, oder entferne zuerst das Arbeitsverzeichnis, damit es neu ausgecheckt wird.
