use super::*;
#[test]
fn inactive_missing_and_nested_include_targets_are_dependencies() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("staged-watch-includes")?;
    let outside = tempfile::tempdir().map_err(|e| e.to_string())?;
    let nested = outside.path().join("nested config");
    let missing = outside.path().join("absent").join("config");
    std::fs::write(&nested, "[include]\n path = absent/config\n").map_err(|e| e.to_string())?;
    repo.git(&[
        "config",
        "includeIf.onbranch:never-active.path",
        &nested.to_string_lossy(),
    ])?;
    let files = paths(repo.path());
    assert!(contains(&files, &nested), "inactive includes need watches");
    assert!(
        contains(&files, &missing),
        "missing nested includes need watches"
    );
    assert!(contains(&parents(&files), outside.path()));
    assert!(changed(&files, &outside.path().join("absent"), true));
    assert!(!changed(&files, &outside.path().join("unrelated"), true));
    std::fs::create_dir(missing.parent().ok_or("missing parent")?).map_err(|e| e.to_string())?;
    assert!(contains(
        &parents(&paths(repo.path())),
        missing.parent().ok_or("missing parent")?
    ));
    Ok(())
}
#[test]
fn rediscovery_follows_new_includes_and_condition_activation() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("staged-watch-new-include")?;
    repo.commit("base", &[])?;
    let outside = tempfile::tempdir().map_err(|e| e.to_string())?;
    let first = outside.path().join("first");
    let second = outside.path().join("second");
    assert!(!contains(&paths(repo.path()), &first));
    repo.git(&[
        "config",
        "includeIf.onbranch:future.path",
        &first.to_string_lossy(),
    ])?;
    assert!(contains(&paths(repo.path()), &first));
    std::fs::write(&first, "[include]\n path = second\n").map_err(|e| e.to_string())?;
    assert!(contains(&paths(repo.path()), &second));
    repo.git(&["checkout", "-b", "future"])?;
    assert!(contains(&paths(repo.path()), &second));
    assert!(changed(&paths(repo.path()), &second, false));
    Ok(())
}

#[cfg(unix)]
#[test]
fn symlinked_config_and_nested_missing_parents_keep_consistent_keys() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("staged-watch-symlink-config")?;
    let outside = tempfile::tempdir().map_err(|e| e.to_string())?;
    let real = outside.path().join("real");
    let alias = outside.path().join("alias");
    std::fs::create_dir(&real).map_err(|e| e.to_string())?;
    std::os::unix::fs::symlink(&real, &alias).map_err(|e| e.to_string())?;
    let target = real.join("gitconfig");
    std::fs::write(&target, "[include]\npath = missing/nested/config\n")
        .map_err(|e| e.to_string())?;
    let link = outside.path().join("config-link");
    std::os::unix::fs::symlink(&target, &link).map_err(|e| e.to_string())?;
    repo.git(&["config", "include.path", &link.to_string_lossy()])?;
    repo.git(&[
        "config",
        "includeIf.onbranch:inactive.path",
        &alias.join("absent/nested/config").to_string_lossy(),
    ])?;
    let files = paths(repo.path());
    assert!(contains(&files, &link), "keep link replacement events");
    assert!(contains(&files, &target), "watch actual config contents");
    assert!(contains(&parents(&files), &real));
    assert!(changed(&files, &target, false));
    let missing = alias.join("absent/nested/config");
    assert_eq!(key(&missing), key(&real.join("absent/nested/config")));
    assert!(changed(&files, &real.join("absent"), true));
    assert!(covers(&missing, &real));
    std::fs::create_dir(real.join("absent")).map_err(|e| e.to_string())?;
    assert!(changed(&files, &real.join("absent"), true));
    assert_eq!(key(&missing), key(&real.join("absent/nested/config")));
    Ok(())
}

/// Git is asked only about the files that can include another.
#[test]
fn a_file_is_read_by_git_only_when_it_may_include_another() -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = dir.path().join("config");
    assert!(!may_include(&file), "not there");
    assert!(may_include(dir.path()), "not a file: Git's to judge");
    for (text, expected) in [
        ("", false),
        ("[user]\n name = Ada\n", false),
        ("[include]\n path = other\n", true),
        ("[user]\n name = Ada\n[InClUdE]path=other\n", true),
        ("[includeIf \"gitdir:~/work/\"]\n path = work\n", true),
    ] {
        std::fs::write(&file, text).map_err(|e| e.to_string())?;
        assert_eq!(may_include(&file), expected, "{text:?}");
    }
    Ok(())
}

/// What came while the watches were set up calls for a new watcher only when there is more to
/// watch.
#[test]
fn more_to_watch_is_a_new_include_or_a_nearer_folder() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("staged-watch-grew")?;
    let outside = tempfile::tempdir().map_err(|e| e.to_string())?;
    let first = outside.path().join("first");
    let add = |file: &Path| repo.git(&["config", "--add", "include.path", &file.to_string_lossy()]);
    add(&first)?;
    let origins = origins(repo.path());
    let files = paths(repo.path());
    let watched = parents(&files);
    assert!(!grew(repo.path(), origins.clone(), &files, &watched));
    repo.git(&["config", "user.name", "Ada"])?;
    assert!(
        !grew(repo.path(), origins.clone(), &files, &watched),
        "nothing included"
    );
    std::fs::write(&first, "[include]\n path = new/second\n").map_err(|e| e.to_string())?;
    assert!(
        grew(repo.path(), origins.clone(), &files, &watched),
        "by an included file"
    );
    let files = paths(repo.path());
    let watched = parents(&files);
    assert!(!grew(repo.path(), origins.clone(), &files, &watched));
    std::fs::create_dir(outside.path().join("new")).map_err(|e| e.to_string())?;
    assert!(
        grew(repo.path(), origins.clone(), &files, &watched),
        "a folder nearer to it"
    );
    let files = paths(repo.path());
    add(&outside.path().join("third"))?;
    assert!(
        grew(repo.path(), origins.clone(), &files, &parents(&files)),
        "by the config"
    );
    Ok(())
}

/// A dotfile linked to from where Git looks: what it includes is beside the link, not beside the
/// file, also when it is looked at again. Else each setup of the watching would call for another.
#[cfg(unix)]
#[test]
fn a_linked_config_with_a_relative_include_is_no_more_to_watch() -> Result<(), String> {
    let repo = crate::git::fixture::Repo::new("staged-watch-grew-link")?;
    let outside = tempfile::tempdir().map_err(|e| e.to_string())?;
    let dotfiles = outside.path().join("dotfiles");
    std::fs::create_dir(&dotfiles).map_err(|e| e.to_string())?;
    let target = dotfiles.join("gitconfig");
    std::fs::write(&target, "[include]\n path = private\n").map_err(|e| e.to_string())?;
    let link = outside.path().join("gitconfig");
    std::os::unix::fs::symlink(&target, &link).map_err(|e| e.to_string())?;
    repo.git(&["config", "include.path", &link.to_string_lossy()])?;
    let files = paths(repo.path());
    assert!(contains(&files, &target) && contains(&files, &outside.path().join("private")));
    let origins = origins(repo.path());
    assert!(!grew(repo.path(), origins, &files, &parents(&files)));
    Ok(())
}
