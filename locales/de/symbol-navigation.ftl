# Definitionen und Verwendungen eines Namens in einer bestimmten Version (#173 Punkt 7).

symbol-nav-title = Symbol in einer Version
symbol-nav-close = Schließen
symbol-nav-palette = Zu Symbol in einer Version…
symbol-nav-revision = Version
symbol-nav-name = Name
symbol-nav-find = Suchen
symbol-nav-cancel = Abbrechen
symbol-nav-inferred = Abgeleitet: Namen werden anhand der Syntax der Dateien dieses Commits verglichen, nicht von einem Compiler aufgelöst. Der Arbeitsbaum wird nicht gelesen.
symbol-nav-covered = Zuerst den geöffneten Editor fertigstellen oder schließen
symbol-nav-stopped = Die Suche wurde abgebrochen.

# Das Kontextmenü von Codezeilen.
symbol-nav-definition = Zur Definition
symbol-nav-references = Verwendungen suchen
symbol-nav-definition-of = Zur Definition von „{ $name }“
symbol-nav-references-of = Verwendungen von „{ $name }“ suchen
symbol-nav-no-word = Rechtsklick auf einen Namen, um ihm zu folgen
symbol-nav-uncommitted = Nur für committete Versionen: Diese ist in keinem Commit

# Warum einem Namen nicht gefolgt werden kann.
symbol-nav-disabled = Dieser Build enthält keine Quelltext-Parser. Aktiviere das Feature symbol-history, um Namen zu folgen.
symbol-nav-unsupported = { $path }: In dieser Sprache kann Namen nicht gefolgt werden. Unterstützt: { $languages }.
symbol-nav-not-a-word = Gib einen einzelnen Namen ein, etwa read_header.
symbol-nav-not-a-name = „{ $name }“ ist hier kein Name, sondern ein Wort der Sprache, ein Label oder eine Lifetime.
symbol-nav-no-revision = In diesem Repository gibt es keinen Commit „{ $rev }“.
symbol-nav-no-tree = Die Dateien von { $rev } sind nicht in diesem Klon.

# Woher die Antwort stammt.
symbol-nav-at = In { $rev }
symbol-nav-at-new = Nach der Änderung, in { $rev }
symbol-nav-at-old = Vor der Änderung, in { $rev }
symbol-nav-swap = { $rev } ansehen
symbol-nav-swap-hint = Auf der anderen Seite der Änderung suchen
symbol-nav-definitions = Definitionen ({ $count })
symbol-nav-references-count = Verwendungen ({ $count })
symbol-nav-local = Eine Variable oder ein Parameter von { $function }: Nur die Verwendungen dort sind aufgeführt.
symbol-nav-local-unnamed = Eine Variable oder ein Parameter des umgebenden Codes: Nur die Verwendungen dort sind aufgeführt.

# Was nicht erfasst wurde.
symbol-nav-read = { $count ->
        [one] { $count } Datei analysiert
       *[other] { $count } Dateien analysiert
    }
symbol-nav-limits = { $read } · { $count ->
        [0] was nicht aufgeführt ist
        [one] { $count } Datei nicht vollständig analysiert
       *[other] { $count } Dateien nicht vollständig analysiert
    }
symbol-nav-beyond = { $count ->
        [one] { $count } weitere Datei kann den Namen enthalten und wurde nicht gelesen: Es sind zu viele.
       *[other] { $count } weitere Dateien können den Namen enthalten und wurden nicht gelesen: Es sind zu viele.
    }
symbol-nav-cut = { $count ->
        [one] { $count } weiteres Vorkommen ist nicht aufgeführt: Es sind zu viele.
       *[other] { $count } weitere Vorkommen sind nicht aufgeführt: Es sind zu viele.
    }
symbol-nav-shadowed = { $count ->
        [one] { $count } Verwendung ist eine lokale Variable oder ein Parameter mit demselben Namen.
       *[other] { $count } Verwendungen sind lokale Variablen oder Parameter mit demselben Namen.
    }
symbol-nav-in-text = { $count ->
        [one] { $count } Vorkommen steht in einem Kommentar, einer Zeichenkette oder einem Makrotext.
       *[other] { $count } Vorkommen stehen in Kommentaren, Zeichenketten oder Makrotexten.
    }
symbol-nav-too-big = über 1 MiB: nicht gelesen
symbol-nav-not-text = kein UTF-8: nicht gelesen
symbol-nav-odd-path = Pfad ist kein einfacher UTF-8-Text: nicht gelesen
symbol-nav-missing-object = nicht in diesem Klon
symbol-nav-not-parsed = Analyse dauerte zu lange
symbol-nav-broken = Syntaxfehler: Etwas könnte fehlen
symbol-nav-other-language = { $count ->
        [one] andere Sprache, Text in { $count } Zeile: nicht analysiert
       *[other] andere Sprache, Text in { $count } Zeilen: nicht analysiert
    }
symbol-nav-more-files = { $count ->
        [one] und { $count } weitere Datei
       *[other] und { $count } weitere Dateien
    }

# Definitionen.
symbol-nav-kind-function = Funktion
symbol-nav-kind-declaration = Deklaration
symbol-nav-kind-type = Typ
symbol-nav-kind-alias = Typalias
symbol-nav-kind-constant = Konstante
symbol-nav-kind-variable = Variable
symbol-nav-kind-field = Feld
symbol-nav-kind-member = Enum-Wert
symbol-nav-kind-module = Modul
symbol-nav-kind-macro = Makro
symbol-nav-kind-local = Lokal
symbol-nav-none = Keine Definition dieses Namens in diesem Commit gefunden: Er kann aus einer Bibliothek stammen oder auf eine nicht erkannte Weise entstehen.
symbol-nav-none-in = Keine Definition dieses Namens in den { $language }-Dateien dieses Commits gefunden: Er kann aus einer Bibliothek stammen oder auf eine nicht erkannte Weise entstehen.
symbol-nav-every-language = In allen Sprachen suchen
symbol-nav-none-partial = Keine Definition gefunden, aber nicht jede Datei mit dem Namen konnte analysiert werden.
symbol-nav-none-but = { $count ->
        [one] { $rev } enthält { $count } Definition davon.
       *[other] { $rev } enthält { $count } Definitionen davon.
    }
symbol-nav-several = Mehrere Definitionen tragen diesen Namen; die nächstgelegene Datei steht zuerst.
symbol-nav-open = In { $rev } öffnen
symbol-nav-same = In { $rev } gleich.
symbol-nav-changed = Lautet in { $rev } anders.
symbol-nav-absent = In { $rev } nicht definiert.
symbol-nav-absent-partial = In { $rev } nicht gefunden; dort konnte nicht jede Datei analysiert werden.
symbol-nav-ambiguous = { $count ->
        [one] { $count } Definition in { $rev } könnte diese sein.
       *[other] { $count } Definitionen in { $rev } könnten diese sein.
    }
symbol-nav-other-partial = Nicht jede Datei dort konnte analysiert werden: Eine andere Definition könnte besser passen.
symbol-nav-was = Dort ist es { $name } in { $path }.
symbol-nav-changes = Änderungen
symbol-nav-text = Text

# Verwendungen.
symbol-nav-calls = Aufrufe ({ $count })
symbol-nav-imports = Importe und Exporte ({ $count })
symbol-nav-uses = Andere Verwendungen ({ $count })
symbol-nav-unused = Keine Verwendung dieses Namens in diesem Commit.
symbol-nav-unused-partial = Keine Verwendung gefunden, aber nicht jede Datei mit dem Namen konnte analysiert werden.
