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
        ],
    )?;
    let answer = find(&repo.0, &ask("wanted", &rev, "ok.rs"), &|| true)?;
    assert_eq!(answer.limits.unread, [("big.rs".into(), Why::TooBig)]);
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
    assert_eq!(pair::pairs(&ours, &more, None)[1], Pair::Ambiguous(3));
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
        [Pair::Changed(old)]
    );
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
