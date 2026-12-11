use super::*;
#[test]
fn hidden_remote_pills_disappear_but_local_head_is_kept() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/nonexistent/remote-pills".into(), &ctx);
    tab.refs.current = Some("main".into());
    tab.visibility.toggle_remote_graph("origin");
    tab.visibility.toggle_remote_graph("fork");
    let commit = git::Commit {
        refs: [
            "HEAD -> main",
            "refs/remotes/origin/main",
            "refs/remotes/fork/topic",
        ]
        .map(String::from)
        .to_vec(),
        ..Default::default()
    };
    let badges = tab.graph_badges(&commit);
    assert_eq!(badges.len(), 1);
    assert_eq!(badges[0].label, "main");
    assert!(badges[0].head && badges[0].local);
    assert!(badges[0].remotes.is_empty());
    tab.visibility.toggle_solo("refs/remotes/fork/topic");
    assert_eq!(tab.graph_badges(&commit).len(), 2);
}

#[test]
fn a_pushed_branch_is_one_pill_with_a_cloud() {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/nonexistent/pushed-pill".into(), &ctx);
    tab.refs.local = [("mvp/topic", "efsta/mvp/topic"), ("other", "")]
        .map(|(name, upstream)| git::Branch {
            name: name.into(),
            target: String::new(),
            is_head: false,
            upstream: upstream.into(),
            track: String::new(),
        })
        .to_vec();
    let commit = git::Commit {
        refs: [
            "refs/heads/mvp/topic",
            "refs/remotes/efsta/mvp/topic",
            "refs/heads/other",
            "refs/remotes/efsta/other",
        ]
        .map(String::from)
        .to_vec(),
        ..Default::default()
    };
    let badges = tab.graph_badges(&commit);
    let refs: Vec<_> = badges.iter().map(|b| b.full_ref.as_str()).collect();
    // `other` doesn't track `efsta/other`: that stays a pill of its own.
    assert_eq!(
        refs,
        [
            "refs/heads/mvp/topic",
            "refs/heads/other",
            "refs/remotes/efsta/other"
        ]
    );
    assert!(badges[0].local);
    assert_eq!(badges[0].remotes, ["efsta"]);
}
