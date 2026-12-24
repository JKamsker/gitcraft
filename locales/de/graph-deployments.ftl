graph-deployments-toggle = Deployments
graph-deployments-toggle-tip = Eine Markierung am Commit, den jede Umgebung zuletzt bereitgestellt hat, laut den Deployment-Einträgen der Forge (GitHub und GitLab). Sie werden wie die Build-Status im Hintergrund gelesen, und nur solange dies eingeschaltet ist.
graph-deployments-palette = Deployment-Markierungen im Graphen ein- oder ausblenden
graph-deployments-palette-hint = deploy deployment umgebung production staging
graph-deployments-previews = { $count ->
    [one] 1 Vorschau
   *[other] { $count } Vorschauen
}
graph-deployments-more = +{ $count }
graph-deployments-heading = Bereitgestellt in { $environment }
graph-deployments-standing-current = aktuell
graph-deployments-standing-stale = veraltet: dort läuft womöglich nicht mehr dieser Stand
graph-deployments-standing-unknown = unbekannt: unter den gelesenen war kein erfolgreiches Deployment, dies ist der neueste Eintrag
graph-deployments-standing-undated = unbekannt: die Forge hat für dieses Deployment keine Zeit verzeichnet
graph-deployments-deployed = Bereitgestellt { $age }
graph-deployments-deployed-unknown = Keine Deployment-Zeit verzeichnet
graph-deployments-status = Status: { $status }, { $reported }
graph-deployments-reported = gemeldet { $age }
graph-deployments-reported-unknown = keine Meldezeit verzeichnet
graph-deployments-commit = Commit { $sha } aus { $reference }
graph-deployments-digest = Artefakt { $name }: { $digest }
graph-deployments-no-digest = Kein Artefakt-Digest verzeichnet
graph-deployments-source-github = Quelle: GitHub-Deployments-API (gh)
graph-deployments-source-gitlab = Quelle: GitLab-Deployments (glab)
graph-deployments-observed = Beobachtet { $age }
graph-deployments-read-failed = Das letzte Lesen ist fehlgeschlagen ({ $error }): dies hat ein früheres Lesen ergeben.
graph-deployments-read-old = Seitdem nicht erneut gelesen: aktualisiere das Repository, um es erneut zu lesen.
graph-deployments-partial = Unvollständig: { $why }
graph-deployments-not-here = Der bereitgestellte Commit ist nicht in diesem Repository (es wird nichts abgerufen).
graph-deployments-evidence = Nur die Deployment-Einträge der Forge zählen: ein grüner Build oder ein Release-Tag ist kein Deployment.
graph-deployments-click = Klicke, um den Commit auszuwählen; Rechtsklick, um Umgebungen zu vergleichen oder frühere Deployments zu sehen.
graph-deployments-state-success = erfolgreich
graph-deployments-state-in-progress = läuft
graph-deployments-state-queued = in der Warteschlange
graph-deployments-state-failed = fehlgeschlagen
graph-deployments-state-inactive = ersetzt
graph-deployments-state-cancelled = abgebrochen
graph-deployments-state-no-status = kein Status
graph-deployments-state-not-read = Status nicht gelesen
graph-deployments-menu-select = Bereitgestellten Commit auswählen
graph-deployments-menu-compare = { $environment } mit { $other } vergleichen
graph-deployments-menu-compare-tip = Jeder Unterschied zwischen den Commits, die die beiden Umgebungen zuletzt bereitgestellt haben
graph-deployments-menu-reached = Hat { $commit } { $environment } erreicht?
graph-deployments-menu-reached-tip = Fragt im Hintergrund die eigene Historie des Repositorys (merge-base --is-ancestor); es wird nichts abgerufen.
graph-deployments-menu-open = Deployment in der Forge öffnen
graph-deployments-reached-yes = Ja: { $deployed }, der für { $environment } verzeichnete Commit, enthält { $commit }.
graph-deployments-reached-no = Nein: { $deployed }, der für { $environment } verzeichnete Commit, enthält { $commit } nicht.
graph-deployments-reached-unknown = Ob { $commit } { $environment } erreicht hat, lässt sich nicht sagen: { $deployed } oder { $commit } ist nicht in diesem Repository (es wird nichts abgerufen).
graph-deployments-rollback = Rollback: { $from }, davor bereitgestellt, enthielt diesen Commit bereits.
graph-deployments-rollback-unknown = Ob dies ein Rollback von { $from } war, lässt sich nicht sagen: einer der beiden Commits oder die Historie dazwischen ist nicht in diesem Repository (es wird nichts abgerufen), oder Deployments dort haben sich überschnitten, sodass nicht sicher ist, was davor lief.
graph-deployments-history = Frühere erfolgreiche Deployments:
graph-deployments-history-none = Unter den gelesenen war kein früheres erfolgreiches Deployment eines anderen Commits.
graph-deployments-history-entry = { $sha } aus { $reference }, { $age }
graph-deployments-history-rollback = { $entry } (Rollback von { $from })
graph-deployments-history-undated = keine Zeit verzeichnet
graph-deployments-history-more = { $count ->
    [one] und 1 weiteres im Rechtsklick-Menü
   *[other] und { $count } weitere im Rechtsklick-Menü
}
graph-deployments-menu-history = Frühere Deployments
graph-deployments-menu-history-tip = Den Commit auswählen, den dieses Deployment dorthin gebracht hat
graph-deployments-history-rollback-unknown = { $entry } (ob es ein Rollback von { $from } war, lässt sich nicht sagen)
graph-deployments-history-oldest = { $entry } (was davor lief, wurde nicht gelesen)
graph-deployments-history-not-read = Frühere Deployments wurden noch nicht gelesen.
