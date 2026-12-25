use super::*;
use crate::git::{Branch, Refs};

#[test]
fn primary_and_stacked_branch_pills_select_details_without_row_selection() {
    use crate::repo::graph_view::readability_tests::painted_text_center;
    use egui::{Event, Modifiers, PointerButton};
    for (stacked, keyboard) in [(false, false), (true, false), (true, true)] {
        let ctx = egui::Context::default();
        crate::theme::install_fonts(&ctx);
        let mut tab = RepoTab::new_deferred("/recording-only/pill-click".into(), &ctx);
        tab.commits.push(std::sync::Arc::new(crate::git::Commit {
            hash: "a".repeat(40),
            refs: vec!["topic".into()],
            ..Default::default()
        }));
        tab.graph = crate::graph::layout(&tab.commits);
        let mut settings = crate::settings::Settings::get(&ctx);
        settings.diff_beside_graph = true;
        settings.put_for_test(&ctx);
        tab.diff = Some(crate::repo::DiffView::new(crate::repo::DiffKey::Remerge {
            hash: "b".repeat(40),
            path: "previous.txt".into(),
            old_path: None,
            conflicts: Vec::new(),
        }));
        let badge = Badge {
            local: true,
            ..remote_pill("topic", "origin")
        };
        let acts = {
            let mut frame = |events| {
                let mut acts = Vec::new();
                let (mut output, _) = crate::repo::messages::record_jobs(|| {
                    ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1200.0, 800.0))),
                            events,
                            ..Default::default()
                        },
                        |ui| {
                            egui::CentralPanel::default().show(ui, |ui| {
                                if stacked {
                                    let resp = ui.button("topic");
                                    if keyboard {
                                        resp.request_focus();
                                    }
                                    tab.stack_slot_clicks(resp, &badge, 0, &mut acts);
                                } else {
                                    tab.graph_view(ui, &mut acts);
                                }
                            });
                        },
                    )
                });
                output.textures_delta.clear();
                (acts, output.shapes)
            };
            frame(Vec::new());
            let (_, shapes) = frame(Vec::new());
            let point = painted_text_center(&shapes, "topic");
            if !keyboard {
                frame(vec![Event::PointerMoved(point)]);
            }
            let button = |pressed| Event::PointerButton {
                pos: point,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            let (acts, _) = if keyboard {
                frame(vec![Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }])
            } else {
                frame(vec![button(true)]);
                frame(vec![button(false)])
            };
            assert_eq!(
                acts.iter()
                    .filter(|a| matches!(a, Action::SelectBranchTip(0)))
                    .count(),
                1
            );
            assert!(
                !acts
                    .iter()
                    .any(|a| matches!(a, Action::Select(_) | Action::OpenCommitChanges(_)))
            );
            acts
        };
        crate::repo::messages::record_jobs(|| {
            for action in acts {
                tab.apply(action, &ctx);
            }
        });
        assert!(tab.diff.is_none());
        assert_eq!(
            tab.detail_hash.as_deref(),
            Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")
        );
    }
}

fn tab(refs: Refs) -> RepoTab {
    let ctx = egui::Context::default();
    let mut tab = RepoTab::new_deferred("/nonexistent/pills-test".into(), &ctx);
    tab.refs = refs;
    tab.rebuild_graph_labels();
    tab
}

fn remote_pill(label: &str, remote: &str) -> Badge {
    Badge {
        label: label.to_owned(),
        caption: label.to_owned(),
        full_ref: format!("refs/remotes/{remote}/{label}"),
        kind: BadgeKind::Branch,
        local: false,
        remotes: vec![remote.to_owned()],
        head: false,
    }
}

#[test]
fn white_pill_labels_meet_aa_for_every_builtin_and_lane_setting() {
    use crate::theme::{LaneColors, Tweaks, catalog::BUILTIN, palette::contrast};
    for builtin in BUILTIN {
        for lanes in LaneColors::ALL {
            let mut t = builtin.palette().tokens();
            Tweaks {
                lanes,
                ..Tweaks::default()
            }
            .apply(&mut t);
            for lane in t.lanes {
                for head in [false, true] {
                    for (kind, local) in [
                        (BadgeKind::Branch, true),
                        (BadgeKind::Branch, false),
                        (BadgeKind::Tag, false),
                        (BadgeKind::DetachedHead, false),
                    ] {
                        let badge = Badge {
                            label: "test".to_owned(),
                            caption: "test".to_owned(),
                            full_ref: "refs/heads/test".into(),
                            kind,
                            local,
                            remotes: vec![],
                            head,
                        };
                        assert!(
                            contrast(Color32::WHITE, pill_fill(&t, &badge, lane)) >= 4.5,
                            "{}: {:?}, head={head}, lanes={lanes:?}",
                            builtin.name,
                            badge.kind
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn minimum_column_keeps_dev_and_the_extra_refs_count_visible() {
    let mut tab = tab(Refs {
        current: Some("dev".to_owned()),
        ..Refs::default()
    });
    tab.prs.show(vec![crate::forge::PullRequest {
        number: 1,
        title: "Dev changes".to_owned(),
        branch: "dev".to_owned(),
        base: "main".to_owned(),
        base_oid: String::new(),
        head_repo: None,
        from_fork: false,
        sha: "a".to_owned(),
        author: String::new(),
        url: String::new(),
        draft: false,
    }]);
    tab.ci.by_sha.insert(
        "a".to_owned(),
        crate::ci::Status {
            state: CheckState::Passed,
            checks: Vec::new(),
        },
    );
    let commit = crate::git::Commit {
        hash: "a".to_owned(),
        refs: ["HEAD -> dev", "refs/remotes/origin/dev", "tag: v1"]
            .into_iter()
            .map(str::to_owned)
            .collect(),
        ..crate::git::Commit::default()
    };
    let ctx = egui::Context::default();
    theme::install_fonts(&ctx);
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let row = Row {
            i: 0,
            commit: &commit,
            rect: Rect::from_min_size(Pos2::ZERO, vec2(600.0, 32.0)),
            cols: Cols {
                refs: crate::repo::columns::MIN_REFS_W,
                graph: 60.0,
                hash: 0.0,
                author: 0.0,
                when: 0.0,
                date: 0.0,
                push: 0.0,
            },
            gx: crate::repo::columns::MIN_REFS_W,
            lane_w: 20.0,
            node_x: Some(90.0),
            color: Color32::BLUE,
        };
        let resp = ui.interact(row.rect, ui.id().with("narrow-refs"), Sense::click());
        let (_, hit) = tab.refs_cell(ui, ui.painter(), &row, resp, &mut Vec::new());
        assert!(hit.is_some_and(|hit| hit.rect.right() <= row.gx - 4.0));
    });
    let mut names = Vec::new();
    for shape in &output.shapes {
        if let egui::epaint::Shape::Text(text) = &shape.shape {
            let label = text.galley.text();
            if label == "dev" || label == "+2" {
                assert!(text.pos.x >= shape.clip_rect.left());
                assert!(text.pos.x + text.galley.size().x <= shape.clip_rect.right());
                names.push(label);
            }
        }
    }
    assert!(
        names.contains(&"dev"),
        "the short branch name must stay whole"
    );
    assert!(
        names.contains(&"+2"),
        "the extra refs count must stay reachable"
    );
    output.textures_delta.clear();
}

#[test]
fn only_the_tracked_remote_pill_of_the_checked_out_branch_pulls() {
    let main = Branch {
        name: "main".to_owned(),
        target: "a".to_owned(),
        is_head: true,
        upstream: "origin/main".to_owned(),
        track: "[behind 2]".to_owned(),
    };
    let tab = tab(Refs {
        local: vec![main],
        current: Some("main".to_owned()),
        head: "a".to_owned(),
        ..Refs::default()
    });
    assert!(matches!(
        tab.pill_checkout(&remote_pill("main", "origin")),
        Some(Action::Pull)
    ));
    // `git pull` would bring in origin/main, not fork/main.
    assert!(
        matches!(tab.pill_checkout(&remote_pill("main", "fork")), Some(Action::CheckoutRemote(name)) if name == "fork/main")
    );
}

#[test]
fn a_branch_checked_out_in_another_worktree_opens_it_and_is_marked() {
    let topic = Branch {
        name: "topic".to_owned(),
        target: "b".to_owned(),
        is_head: false,
        upstream: String::new(),
        track: String::new(),
    };
    let mut tab = tab(Refs {
        local: vec![topic],
        current: Some("main".to_owned()),
        head: "a".to_owned(),
        ..Refs::default()
    });
    tab.worktrees = vec![
        crate::git::Worktree {
            path: "/code/main".into(),
            branch: Some("main".to_owned()),
            current: true,
            ..Default::default()
        },
        crate::git::Worktree {
            path: "/code/topic".into(),
            branch: Some("topic".to_owned()),
            ..Default::default()
        },
    ];
    let local = Badge {
        full_ref: "refs/heads/topic".to_owned(),
        local: true,
        remotes: Vec::new(),
        ..remote_pill("topic", "origin")
    };
    let opens = |badge: &Badge| matches!(tab.pill_checkout(badge), Some(Action::OpenWorktree(path)) if path == std::path::Path::new("/code/topic"));
    assert!(opens(&local));
    // Only on the remote: checking it out would switch to the local branch, in the other one.
    assert!(opens(&remote_pill("topic", "origin")));
    assert!(!tab.marks(&remote_pill("topic", "origin"), "b").worktree);
    assert!(tab.marks(&local, "b").worktree);
    assert!(
        pill_icons(&local, tab.marks(&local, "b"))
            .1
            .contains(&"folder-tree")
    );
    // Its own worktree's branch is not elsewhere.
    tab.worktrees[1].current = true;
    tab.worktrees[0].current = false;
    assert!(!tab.marks(&local, "b").worktree);
}

#[path = "pills_review_tests.rs"]
mod review_tests;
