//! Names followed in real repositories: at each side of a change, never in the working tree.
use super::*;
use crate::git::investigations::tests::Repo;

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn save(repo: &Repo, files: &[(&str, &str)]) -> Result<String, Box<dyn std::error::Error>> {
    for (path, text) in files {
        let path = repo.0.join(path);
        std::fs::create_dir_all(path.parent().ok_or("a parent")?)?;
        std::fs::write(path, text)?;
    }
    repo.git(&["add", "-A"])?;
    Ok(repo.commit("me@test.invalid", 1_700_000_000)?)
}

fn ask(name: &str, rev: &str, path: &str) -> Ask {
    Ask {
        name: name.into(),
        rev: rev.into(),
        path: Some(path.into()),
        at: None,
        other: None,
        old: false,
    }
}

#[test]
fn words_are_picked_by_character_with_their_place_on_the_line() {
    let line = "é foo = foo(2x, $foo);";
    assert_eq!(word_at("a.rs", line, 2), Some(("foo".into(), 0)));
    assert_eq!(word_at("a.rs", line, 4), Some(("foo".into(), 0)));
    assert_eq!(word_at("a.rs", line, 8), Some(("foo".into(), 1)));
    assert_eq!(word_at("a.rs", line, 17), Some(("foo".into(), 2)));
    // In JavaScript `$foo` is a name of its own; `2x` is one nowhere.
    if cfg!(feature = "symbol-history") {
        assert_eq!(word_at("a.js", line, 17), Some(("$foo".into(), 0)));
    }
    assert_eq!(word_at("a.rs", line, 12), None);
    // An accent of its own is part of the name, but starts none.
    let accent = "cafe\u{301}(\u{301}a)";
    assert_eq!(word_at("a.py", accent, 1), Some(("cafe\u{301}".into(), 0)));
    assert_eq!(word_at("a.py", accent, 6), None);
    assert!(is_name("cafe\u{301}"));
    assert_eq!(word_at("a.rs", line, 5), None);
    assert!(is_name("foo") && is_name("$foo") && is_name("größe"));
    for no in ["", "a b", "2x", "a.b", " a", "-x", "a\n"] {
        assert!(!is_name(no), "{no:?}");
    }
}

/// Base: `total` in lib.rs, called by main.rs. Head: `total` changed and lib.rs renamed, a
/// caller added; then the working tree changes both once more.
fn change(repo: &Repo) -> Result<(String, String), Box<dyn std::error::Error>> {
    let base = save(
        repo,
        &[
            (
                "src/lib.rs",
                "pub fn total(a: u32) -> u32 {\n    a\n}\npub fn gone() {}\npub fn kept() {}\n\
                 pub fn padding() -> &'static str {\n    \"so that git sees a rename\"\n}\n",
            ),
            ("src/main.rs", "fn main() {\n    total(1);\n}\n"),
            ("docs/total.md", "The total is\nthe total.\n"),
            ("tools/sum.py", "def total():\n    pass\n"),
        ],
    )?;
    repo.git(&["mv", "src/lib.rs", "src/sums.rs"])?;
    let head = save(
        repo,
        &[
            (
                "src/sums.rs",
                "pub fn total(a: u32) -> u32 {\n    a + 1\n}\npub fn kept() {}\n\
                 pub fn padding() -> &'static str {\n    \"so that git sees a rename\"\n}\n",
            ),
            ("src/more.rs", "fn more() {\n    total(2);\n}\n"),
        ],
    )?;
    std::fs::write(repo.0.join("src/more.rs"), "fn total() { total(); }\n")?;
    std::fs::write(repo.0.join("src/new.rs"), "fn total() { total(); }\n")?;
    Ok((base, head))
}

#[test]
fn each_side_is_read_at_its_own_commit_and_compared() -> Outcome {
    let repo = Repo::new()?;
    let (base, head) = change(&repo)?;
    let mut asked = ask("total", "HEAD", "src/sums.rs");
    asked.other = Some((format!("{head}^"), "src/lib.rs".into()));
    let answer = find(&repo.0, &asked, &|| true)?;
    assert_eq!(answer.rev, head, "pinned to the commit");
    assert_eq!(answer.local, None);
    let definitions: Vec<_> = answer
        .definitions
        .iter()
        .map(|d| (d.path.as_str(), d.line))
        .collect();
    assert_eq!(definitions, [("src/sums.rs", 1)]);
    let references: Vec<_> = answer
        .references
        .iter()
        .map(|r| (r.path.as_str(), r.line, r.inside.as_deref(), r.kind))
        .collect();
    assert_eq!(
        references,
        [
            ("src/main.rs", 2, Some("main"), Use::Call),
            ("src/more.rs", 2, Some("more"), Use::Call),
        ],
        "nothing of the working tree"
    );
    // Another language and the docs are named, not mixed in.
    assert_eq!(
        answer.limits.other_language,
        [("docs/total.md".into(), 2), ("tools/sum.py".into(), 1)]
    );
    let other = answer.other.ok_or("the other side")?;
    assert_eq!((other.rev.as_str(), other.definitions), (base.as_str(), 1));
    assert!(!other.partial);
    let [Pair::Changed(before)] = other.pairs.as_slice() else {
        return Err(format!("{:?}", other.pairs).into());
    };
    assert_eq!(before.path, "src/lib.rs");
    assert_eq!(before.body, "pub fn total(a: u32) -> u32 {\n    a\n}");

    // The same from the base: only its own caller.
    let mut asked = ask("total", &base, "src/lib.rs");
    asked.other = Some((head.clone(), "src/sums.rs".into()));
    let answer = find(&repo.0, &asked, &|| true)?;
    assert_eq!(answer.references.len(), 1);
    assert_eq!(answer.definitions[0].path, "src/lib.rs");

    // Unchanged in the renamed file, and gone from the head.
    for (name, same) in [("kept", true), ("gone", false)] {
        let mut asked = ask(name, &base, "src/lib.rs");
        asked.other = Some((head.clone(), "src/sums.rs".into()));
        let pairs = find(&repo.0, &asked, &|| true)?
            .other
            .ok_or("the other side")?
            .pairs;
        assert_eq!(
            matches!(pairs.as_slice(), [Pair::Same(_)]),
            same,
            "{pairs:?}"
        );
        assert_eq!(pairs == [Pair::Missing], !same);
    }
    Ok(())
}

#[test]
fn a_root_commit_has_no_other_side_and_a_missing_revision_is_refused() -> Outcome {
    let repo = Repo::new()?;
    let root = save(&repo, &[("a.go", "package a\nfunc Run() {}\n")])?;
    let mut asked = ask("Run", &root, "a.go");
    asked.other = Some((format!("{root}^"), "a.go".into()));
    let answer = find(&repo.0, &asked, &|| true)?;
    assert_eq!((answer.definitions.len(), answer.other), (1, None));
    // One that should be there is said not to have been read.
    asked.other = Some(("f".repeat(40), "a.go".into()));
    let answer = find(&repo.0, &asked, &|| true)?;
    assert_eq!(answer.definitions.len(), 1);
    assert!(answer.other.is_some_and(|other| other.partial));
    for rev in ["nowhere", "--all", "", "HEAD^"] {
        assert!(find(&repo.0, &ask("Run", rev, "a.go"), &|| true).is_err());
    }
    assert!(find(&repo.0, &asked, &|| false).is_err(), "cancelled");
    Ok(())
}

#[test]
fn a_local_stays_in_its_function() -> Outcome {
    let repo = Repo::new()?;
    let text = "fn a(size: u32) -> u32 { size + size }\nfn b() { let size = size(1); size; }\n";
    let rev = save(
        &repo,
        &[
            ("a.rs", text),
            ("b.rs", "pub fn size(n: u32) -> u32 { n }\n"),
        ],
    )?;
    let at = |at| {
        let mut asked = ask("size", &rev, "a.rs");
        asked.at = Some(at);
        find(&repo.0, &asked, &|| true)
    };
    // The parameter, and a use of it.
    for place in [(1, 0), (1, 1)] {
        let answer = at(place)?;
        assert_eq!(answer.local.as_deref(), Some("a"));
        assert_eq!(answer.definitions[0].kind, Kind::Local);
        assert_eq!(answer.references.len(), 2);
    }
    // `let size = size(1)`: the first is the variable, the second the function.
    assert_eq!(at((2, 0))?.local.as_deref(), Some("b"));
    let answer = at((2, 1))?;
    assert_eq!(answer.local, None);
    assert_eq!(answer.definitions[0].path, "b.rs");
    assert_eq!((answer.references.len(), answer.limits.shadowed), (1, 3));
    // A word of the language is no name.
    let mut asked = ask("u32", &rev, "a.rs");
    asked.at = Some((1, 0));
    assert!(find(&repo.0, &asked, &|| true).is_err());
    Ok(())
}

#[test]
fn what_could_not_be_analysed_is_said() -> Outcome {
    let repo = Repo::new()?;
    let big = format!("fn wanted() {{}}\n// {}\n", "x".repeat(search::MAX_TEXT));
    let rev = save(
        &repo,
        &[
            ("big.rs", &big),
            ("broken.rs", "fn wanted( {\n"),
            ("ok.rs", "fn wanted() {}\n"),
            // Not diffed by its attributes, which is no reason to leave it out.
            (".gitattributes", "made.rs -diff\n"),
            ("made.rs", "fn wanted() {}\n"),
            ("a.java", "class A { void wanted() {} }\n"),
            // A picture is not looked into.
            ("wanted.PNG", "wanted\n"),
        ],
    )?;
    let odd = "// \u{e9}\nfn wanted() {}\n".chars().map(|c| c as u8);
    std::fs::write(repo.0.join("latin.rs"), odd.collect::<Vec<u8>>())?;
    repo.git(&["add", "-A"])?;
    let rev_of_all = repo.commit("me@test.invalid", 1_700_000_001)?;
    assert_ne!(rev, rev_of_all);
    let answer = find(&repo.0, &ask("wanted", &rev_of_all, "ok.rs"), &|| true)?;
    assert_eq!(
        answer.limits.unread,
        [
            ("big.rs".into(), Why::TooBig),
            ("latin.rs".into(), Why::NotText)
        ]
    );
    assert_eq!(answer.limits.broken, ["broken.rs"]);
    assert_eq!(answer.limits.other_language, [("a.java".into(), 1)]);
    assert!(answer.limits.partial());
    for path in ["ok.rs", "made.rs"] {
        assert!(answer.definitions.iter().any(|d| d.path == path), "{path}");
    }
    // A file of a language that isn't supported is refused, not searched as text.
    let error = find(&repo.0, &ask("wanted", &rev, "a.java"), &|| true);
    assert!(error.is_err_and(|e| e.contains("a.java") && e.contains(LANGUAGES)));
    Ok(())
}

/// Too many uses of a name, in one file and in all.
#[test]
fn references_past_those_kept_are_counted() -> Outcome {
    let repo = Repo::new()?;
    let many = "go();\n".repeat(search::MAX_REFERENCES + 10);
    let some = "go();\n".repeat(5);
    let rev = save(&repo, &[("a.js", &many), ("b.js", &some)])?;
    let answer = find(&repo.0, &ask("go", &rev, "a.js"), &|| true)?;
    assert_eq!(answer.references.len(), search::MAX_REFERENCES);
    assert_eq!((answer.limits.unseen, answer.limits.cut), (10, 5));
    assert!(answer.limits.partial());
    Ok(())
}

/// A branch named as a commit's id, which git warns of, and a name git can't be asked for.
#[test]
fn odd_names_of_branches_and_files_are_no_dead_end() -> Outcome {
    let repo = Repo::new()?;
    save(&repo, &[("a.rs", "fn wanted() {}\n")])?;
    // Not as a file on disk, which Windows and macOS refuse.
    let blob = repo.git(&["rev-parse", "HEAD:a.rs"])?;
    let entry = format!("100644,{},line\nbreak.rs", blob.trim());
    // Not every replacement character is a byte that couldn't be read.
    let read = "read\u{fffd}.rs";
    repo.git(&[
        "update-index",
        "--add",
        "--cacheinfo",
        &format!("100644,{},{read}", blob.trim()),
    ])?;
    // Nor does git for Windows take it unasked.
    let any = "core.protectNTFS=false";
    repo.git(&["-c", any, "update-index", "--add", "--cacheinfo", &entry])?;
    let rev = repo.commit("me@test.invalid", 1_700_000_001)?;
    repo.git(&["update-ref", &format!("refs/heads/{rev}"), "HEAD^"])?;
    let answer = find(&repo.0, &ask("wanted", &rev, "a.rs"), &|| true)?;
    assert_eq!((answer.rev, answer.definitions.len()), (rev, 2));
    assert_eq!(answer.limits.unread, [("line\nbreak.rs".into(), Why::Path)]);
    Ok(())
}

/// `git grep` leaves out the files whose contents were not fetched, and only the ones missing
/// may have the name.
#[test]
fn files_missing_from_a_partial_clone_are_named() -> Outcome {
    let origin = Repo::new()?;
    let rev = save(
        &origin,
        &[
            ("a.rs", "fn wanted() {}\n"),
            ("b.rs", "fn main() { wanted(); }\n"),
            ("c.py", "wanted = 1\n"),
        ],
    )?;
    origin.git(&["config", "uploadpack.allowFilter", "true"])?;
    let clone = Repo::new()?;
    let from = format!("file://{}", origin.0.display());
    clone.git(&["remote", "add", "origin", &from])?;
    clone.git(&["fetch", "-q", "--filter=blob:none", "origin", "main"])?;
    let answer = find(&clone.0, &ask("wanted", &rev, "b.rs"), &|| true)?;
    assert!(answer.definitions.is_empty() && answer.limits.partial());
    let missing = |path: &str| (path.to_owned(), Why::Missing);
    assert_eq!(answer.limits.unread, [missing("b.rs"), missing("a.rs")]);
    // One of them is fetched, as opening it does.
    clone.git(&["cat-file", "blob", &format!("{rev}:a.rs")])?;
    let answer = find(&clone.0, &ask("wanted", &rev, "b.rs"), &|| true)?;
    assert_eq!(answer.definitions.len(), 1);
    assert_eq!(answer.limits.unread, [missing("b.rs")]);
    Ok(())
}

/// Without the trees of the other side, this side's answer stands.
#[test]
fn a_side_that_was_not_fetched_does_not_take_the_other_one_along() -> Outcome {
    let origin = Repo::new()?;
    let base = save(&origin, &[("a.rs", "fn wanted() {}\n")])?;
    let head = save(&origin, &[("a.rs", "fn wanted() { 1; }\n")])?;
    origin.git(&["config", "uploadpack.allowFilter", "true"])?;
    let clone = Repo::new()?;
    let from = format!("file://{}", origin.0.display());
    clone.git(&["remote", "add", "origin", &from])?;
    clone.git(&["fetch", "-q", "--filter=tree:0", "origin", "main"])?;
    // As a checkout of it fetches them.
    clone.git(&["cat-file", "-p", &format!("{head}:a.rs")])?;
    let mut asked = ask("wanted", &head, "a.rs");
    asked.other = Some((base.clone(), "a.rs".into()));
    let answer = find(&clone.0, &asked, &|| true)?;
    assert_eq!(answer.definitions.len(), 1);
    let other = answer.other.ok_or("the other side")?;
    assert_eq!((other.pairs, other.partial), (vec![Pair::Missing], true));
    // Asked for itself, it says why there is nothing.
    let error = find(&clone.0, &ask("wanted", &base, "a.rs"), &|| true);
    assert!(error.is_err_and(|e| e.contains(&base[..8])));
    Ok(())
}

#[test]
fn too_many_files_keep_the_nearest_and_count_the_rest() -> Outcome {
    let repo = Repo::new()?;
    let rev = save(
        &repo,
        &[
            ("far/a.py", "wanted()\n"),
            ("far/b.py", "wanted()\n"),
            ("near/z.py", "def wanted(): pass\n"),
        ],
    )?;
    let active = || true;
    let reader = Reader::new(&repo.0, &active);
    let mut search = Search::new(&reader, "wanted");
    search.max_files = 1;
    let answer = search.side(&rev, Some("near/a.py"))?;
    assert_eq!(answer.definitions.len(), 1);
    assert_eq!((answer.limits.read, answer.limits.beyond), (1, 2));
    assert!(answer.limits.partial());
    Ok(())
}

#[test]
fn overloads_are_paired_by_text_then_order_or_called_ambiguous() {
    let at = |line: usize, body: &str| Definition {
        kind: Kind::Function,
        qualified: "f".into(),
        path: "a.cpp".into(),
        line,
        first: line,
        body: body.into(),
    };
    let ours = [at(1, "one"), at(2, "two!")];
    let theirs = [at(5, "one"), at(6, "two")];
    assert_eq!(
        pair::pairs(&ours, &theirs, None),
        [
            Pair::Same(theirs[0].clone()),
            Pair::Changed(theirs[1].clone())
        ]
    );
    let more = [at(5, "one"), at(6, "two"), at(7, "three")];
    assert_eq!(pair::pairs(&ours, &more, None)[1], Pair::Ambiguous(2));
    // Two traits' methods have one name: the one added wasn't the other one before.
    let own = [at(1, "from A"), at(2, "from B")];
    let theirs = [at(1, "from A")];
    assert_eq!(
        pair::pairs(&own, &theirs, None),
        [Pair::Same(theirs[0].clone()), Pair::Missing]
    );
    // Another file's of the same name is that file's, not this new one before.
    let elsewhere = |path: &str| Definition {
        path: path.into(),
        ..at(1, path)
    };
    let (old, new) = (elsewhere("old.rs"), elsewhere("new.rs"));
    assert_eq!(
        pair::pairs(
            &[new.clone(), old.clone()],
            std::slice::from_ref(&old),
            None
        ),
        [Pair::Missing, Pair::Same(old.clone())]
    );
    // It moved when the old file has none any more.
    assert_eq!(
        pair::pairs(&[new], std::slice::from_ref(&old), None),
        [Pair::Changed(old.clone())]
    );
    // Something else of its name in the old file doesn't stand in the way.
    let mut other = elsewhere("old.rs");
    other.kind = Kind::Type;
    let moved = elsewhere("new.rs");
    assert_eq!(
        pair::pairs(&[moved.clone(), other], std::slice::from_ref(&old), None)[0],
        Pair::Changed(old)
    );
    // Copies in two files: it may have been either.
    let copies = ["b.rs", "c.rs"].map(|path| Definition {
        body: moved.body.clone(),
        ..elsewhere(path)
    });
    assert_eq!(pair::pairs(&[moved], &copies, None), [Pair::Ambiguous(2)]);
    // A type renamed around a method, in the same file.
    let mut own = at(1, "x");
    own.qualified = "New::f".into();
    let mut old = at(1, "x");
    old.qualified = "Old::f".into();
    assert_eq!(
        pair::pairs(&[own], std::slice::from_ref(&old), None),
        [Pair::Same(old)]
    );
}
