//! Reading a pull request without a clone, against a `gh` that answers from files.
#![cfg(unix)]

use serde_json::json;

use crate::forge::clone_free::fake::{self, BASE, FILES, FakeGh, HEAD, MERGE_BASE};
use crate::forge::clone_free::{ReadError, Source};

type Done = Result<(), Box<dyn std::error::Error>>;

fn source() -> Result<Source, &'static str> {
    fake::source().ok_or("github.com can be reviewed without a clone")
}

/// Runs `f` as gitcraft does in the background, turning its refusal into a test failure.
fn read<T>(result: Result<T, ReadError>) -> Result<T, String> {
    result.map_err(|error| format!("{error:?}"))
}

#[test]
fn a_pull_request_is_read_without_a_clone() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let source = source()?;
    let (details, repository) = read(source.overview())?;
    assert_eq!(repository, "o/r");
    assert_eq!(
        (details.title.as_str(), details.state.as_str()),
        ("Add two", "OPEN")
    );
    assert_eq!(
        (details.base_oid.as_str(), details.head_oid.as_str()),
        (BASE, HEAD)
    );
    assert_eq!(details.extras.head_repo.as_deref(), Some("ada/r"));

    let page = read(source.files(HEAD, 1))?;
    assert_eq!(page.next, None);
    let [changed, added] = page.files.as_slice() else {
        return Err(format!("{:?}", page.files).into());
    };
    assert_eq!((changed.file.status, changed.file.added), ('M', Some(1)));
    assert!(
        changed
            .patch
            .as_deref()
            .is_some_and(|p| p.contains("+fn two"))
    );
    assert_eq!((added.file.status, added.patch.as_deref()), ('A', None));

    // Nothing of the files themselves was read for the list.
    assert_eq!(gh.asked("/contents/"), 0);
    assert_eq!(read(source.merge_base(BASE, HEAD))?, MERGE_BASE);
    assert_eq!(
        read(source.file(MERGE_BASE, "src/lib.rs"))?,
        b"fn one() {}\n"
    );
    assert_eq!(gh.asked("/contents/"), 1);
    Ok(())
}

#[test]
fn the_conversation_brings_checks_reviews_and_threads() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let (details, threads) = read(source()?.conversation(HEAD))?;
    assert_eq!(threads, None);
    assert_eq!(details.checks.len(), 2);
    assert_eq!(details.commits.len(), 1);
    assert_eq!(details.extras.threads.len(), 1);
    assert_eq!(details.inline_error, None);
    assert_eq!(gh.asked("--repo github.com/o/r"), 1);
    // A push since the page was opened: its threads belong to other lines.
    assert_eq!(source()?.conversation(BASE).err(), Some(ReadError::Moved));
    Ok(())
}

#[test]
fn a_long_list_of_files_comes_in_pages() -> Done {
    let gh = FakeGh::new()?;
    let body = json!([fake::changed(HEAD)]).to_string();
    let link = "Link: <https://api.github.com/x?page=2>; rel=\"next\"";
    gh.replies(FILES, "200 OK", &[link], &body)?;
    assert_eq!(read(source()?.files(HEAD, 1))?.next, Some(2));
    // After the last page GitHub lists, there is no next one, whatever it says.
    let last = "repos/o/r/pulls/7/files?per_page=50&page=60";
    gh.replies(last, "200 OK", &[link], &body)?;
    assert_eq!(read(source()?.files(HEAD, 60))?.next, None);
    // The files of a commit pushed in between are not mixed with those already here.
    assert_eq!(source()?.files(BASE, 1).err(), Some(ReadError::Moved));
    Ok(())
}

#[test]
fn refusals_are_told_apart() -> Done {
    let gh = FakeGh::new()?;
    let pull = "repos/o/r/pulls/7";
    let refusal = |status: &str, headers: &[&str], message: &str| {
        gh.replies(
            pull,
            status,
            headers,
            &json!({"message": message}).to_string(),
        )
        .map_err(|error| error.to_string())?;
        source()?.overview().err().ok_or("read".to_owned())
    };
    assert_eq!(source()?.overview().err(), Some(ReadError::NotFound));
    assert_eq!(
        refusal("401 Unauthorized", &[], "Bad credentials")?,
        ReadError::Refused
    );
    assert_eq!(
        refusal(
            "403 Forbidden",
            &["X-RateLimit-Remaining: 0", "X-RateLimit-Reset: 2000000000"],
            "API rate limit exceeded"
        )?,
        ReadError::RateLimited {
            retry_at: Some(2_000_000_000)
        }
    );
    assert_eq!(
        refusal(
            "403 Forbidden",
            &[],
            "You have exceeded a secondary rate limit"
        )?,
        ReadError::RateLimited { retry_at: None }
    );
    assert_eq!(
        refusal("403 Forbidden", &[], "Resource protected by SAML")?,
        ReadError::Forbidden("Resource protected by SAML".into())
    );
    assert_eq!(
        refusal("502 Bad Gateway", &[], "Server Error")?,
        ReadError::Other("HTTP 502: Server Error".into())
    );
    gh.fails(
        pull,
        "To get started with GitHub CLI, please run:  gh auth login",
    )?;
    assert!(matches!(
        source()?.overview().err(),
        Some(ReadError::SignIn { host }) if host == "github.com"
    ));
    Ok(())
}

#[test]
fn a_used_up_graphql_limit_says_when_it_ends() -> Done {
    let gh = FakeGh::with_pull_request()?;
    gh.fails("pr_view", "GraphQL: API rate limit exceeded for user ID 1.")?;
    gh.answers(
        "rate_limit",
        &json!({"resources": {"graphql": {"remaining": 0, "reset": 2_000_000_000}}}),
    )?;
    assert_eq!(
        source()?.conversation(HEAD).err(),
        Some(ReadError::RateLimited {
            retry_at: Some(2_000_000_000)
        })
    );
    Ok(())
}

#[test]
fn what_the_server_says_is_not_trusted_as_an_address() -> Done {
    let gh = FakeGh::new()?;
    for (pointer, value) in [
        ("/head/sha", json!("main?x=")),
        ("/base/sha", json!("../../user")),
        ("/base/repo/full_name", json!("o/r?per_page=1")),
        ("/number", json!(8)),
    ] {
        let mut body = fake::overview();
        *body.pointer_mut(pointer).ok_or("missing")? = value;
        gh.answers("repos/o/r/pulls/7", &body)?;
        assert!(
            matches!(source()?.overview(), Err(ReadError::Other(_))),
            "{pointer}"
        );
    }
    Ok(())
}

#[test]
fn a_file_too_large_to_show_is_refused() -> Done {
    let gh = FakeGh::new()?;
    gh.file(HEAD, "big.txt", &"x".repeat(super::FILE_LIMIT + 1))?;
    gh.file(HEAD, "huge.txt", &"x".repeat(super::FILE_LIMIT + 64 * 1024))?;
    gh.file(HEAD, "fits.txt", &"x".repeat(super::FILE_LIMIT))?;
    assert_eq!(
        source()?.file(HEAD, "big.txt").err(),
        Some(ReadError::TooLarge)
    );
    assert_eq!(
        source()?.file(HEAD, "huge.txt").err(),
        Some(ReadError::TooLarge)
    );
    assert_eq!(
        read(source()?.file(HEAD, "fits.txt"))?.len(),
        super::FILE_LIMIT
    );
    Ok(())
}

#[test]
fn only_repositories_gh_reaches_are_taken() {
    let taken = |change: fn(&mut crate::forge::Hosting)| {
        let mut hosting = fake::hosting();
        change(&mut hosting);
        Source::new(hosting, 7).is_some()
    };
    assert!(taken(|_| {}));
    assert!(!taken(|h| h.forge = crate::forge::Forge::GitLab));
    assert!(!taken(|h| h.web = "http://github.com".into()));
    assert!(!taken(|h| h.web = "https://github.com:8443".into()));
    assert!(!taken(|h| h.path = "o/r/x".into()));
    assert!(!taken(|h| h.path = "o/..".into()));
    assert!(!taken(|h| h.path = "o/r?x".into()));
}

#[test]
fn an_answer_that_breaks_off_is_none() -> Done {
    let gh = FakeGh::new()?;
    let endpoint = format!("repos/o/r/contents/logo.png?ref={HEAD}");
    gh.breaks_off(&endpoint, "PNG")?;
    assert_eq!(
        source()?.file(HEAD, "logo.png").err(),
        Some(ReadError::Other("transform: short source buffer".into()))
    );
    // Asked for as it is: `gh` rewrites what it takes for JSON.
    assert_eq!(gh.asked("application/vnd.github.raw -H"), 1);
    Ok(())
}

#[test]
fn an_account_chosen_on_another_host_is_told_apart() -> Done {
    let gh = FakeGh::with_pull_request()?;
    let mut context = crate::connections::Context::default();
    context.choices.github.host = "github.example".into();
    context.choices.github.user = "ada".into();
    let source = source()?;
    let refused = ReadError::OtherAccount {
        account: "ada".into(),
        on: "github.example".into(),
        host: "github.com".into(),
    };
    context.run(|| {
        assert_eq!(source.overview().err(), Some(refused.clone()));
        assert_eq!(source.conversation(HEAD).err(), Some(refused));
    });
    assert_eq!(gh.log(), "");
    Ok(())
}

#[test]
fn a_deleted_file_is_listed_at_another_commit() -> Done {
    let gh = FakeGh::new()?;
    gh.answers(FILES, &json!([fake::changed(HEAD), fake::deleted()]))?;
    let page = read(source()?.files(HEAD, 1))?;
    let [_, deleted] = page.files.as_slice() else {
        return Err(format!("{:?}", page.files).into());
    };
    assert_eq!((deleted.file.status, deleted.file.removed), ('D', Some(1)));
    assert!(deleted.patch.is_some());
    Ok(())
}

#[test]
fn a_file_without_a_patch_has_no_counts() -> Done {
    let gh = FakeGh::new()?;
    // Text all the same: a large pull request has its later files listed like this.
    let mut renamed = fake::changed(HEAD);
    renamed["status"] = json!("renamed");
    renamed["previous_filename"] = json!("src/old.rs");
    renamed["additions"] = json!(0);
    if let Some(entry) = renamed.as_object_mut() {
        entry.remove("patch");
    }
    gh.answers(FILES, &json!([renamed]))?;
    let page = read(source()?.files(HEAD, 1))?;
    let file = &page.files.first().ok_or("no file")?.file;
    assert_eq!((file.added, file.removed), (None, None));
    Ok(())
}

#[test]
fn what_is_no_file_is_not_shown_as_one() -> Done {
    let gh = FakeGh::new()?;
    let folder = format!("repos/o/r/contents/sub?ref={HEAD}");
    let json = "Content-Type: application/json; charset=utf-8";
    gh.replies(&folder, "200 OK", &[json], "[]")?;
    assert_eq!(source()?.file(HEAD, "sub").err(), Some(ReadError::NotAFile));
    // A file that has JSON in it is one.
    let file = format!("repos/o/r/contents/a.json?ref={HEAD}");
    let raw = "Content-Type: application/vnd.github.raw; charset=utf-8";
    gh.replies(&file, "200 OK", &[raw], "[]")?;
    assert_eq!(read(source()?.file(HEAD, "a.json"))?, b"[]");
    Ok(())
}

#[test]
fn a_limit_on_requests_close_together_does_not_last_the_hour() -> Done {
    let gh = FakeGh::new()?;
    let reply = |left: &str| {
        let headers = [
            &format!("X-RateLimit-Remaining: {left}"),
            "X-RateLimit-Reset: 2000000000",
        ];
        gh.replies("repos/o/r/pulls/7", "429 Too Many Requests", &headers, "{}")
            .map_err(|error| error.to_string())?;
        source()?.overview().err().ok_or("read".to_owned())
    };
    assert_eq!(reply("4300")?, ReadError::RateLimited { retry_at: None });
    let retry_at = Some(2_000_000_000);
    assert_eq!(reply("0")?, ReadError::RateLimited { retry_at });
    Ok(())
}
