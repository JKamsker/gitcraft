use super::*;

#[test]
fn painted_graph_bodies_and_wip_chips_meet_aa_in_combined_row_states() {
    let ctx = theme::test_paint::context();
    for builtin in theme::catalog::BUILTIN {
        let t = builtin.palette().tokens();
        theme::set_tokens(&ctx, t);
        let mut tab = RepoTab::new_deferred("/nonexistent/contrast-paint".into(), &ctx);
        let file = git::StatusFile {
            path: "file".into(),
            old_path: None,
            code: 'M',
            area: git::Area::Unstaged,
        };
        tab.work.unstaged.push(file.clone());
        tab.work.staged.push(file.clone());
        tab.work.conflicted.push(file);
        let commit = Commit {
            summary: "Subject".into(),
            body: "faintbody".into(),
            ..Default::default()
        };
        for state in 0..4 {
            let mut output = ctx.run_ui(Default::default(), |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::new().fill(t.dock))
                    .show(ctx, |ui| {
                        let painter = ui.painter();
                        let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(700.0, ROW_PITCH));
                        let mut row = Row {
                            i: 0,
                            commit: &commit,
                            rect,
                            cols: Cols {
                                refs: 0.0,
                                graph: 0.0,
                                hash: 0.0,
                                author: 0.0,
                                when: 0.0,
                                date: 0.0,
                                push: 0.0,
                            },
                            gx: 0.0,
                            lane_w: 0.0,
                            node_x: None,
                            color: t.accent,
                        };
                        row_background(
                            painter,
                            &t,
                            row.rect,
                            state == 2,
                            state == 1,
                            state == 3,
                            false,
                        );
                        description(ui, painter, &t, &row, (state == 3, false), 0.0, 0.0);
                        row.rect = row.rect.translate(vec2(0.0, ROW_PITCH));
                        let background = row_background(
                            painter,
                            &t,
                            row.rect,
                            state == 2,
                            state == 1,
                            state == 3,
                            false,
                        );
                        tab.wip_description(painter, &t, &row, background);
                    });
            });
            output.textures_delta.clear();
            for label in ["faintbody", "1 conflict", "1 staged", "1 unstaged"] {
                theme::test_paint::assert_text_aa(
                    &output.shapes,
                    t.dock,
                    label,
                    &format!("{} state {state}", builtin.name),
                );
            }
        }
    }
}

/// A column too narrow for all of it cuts the words with an ellipsis, and leaves out the counts
/// rather than parts of them.
#[test]
fn the_changes_row_fits_a_narrow_column() {
    let ctx = theme::test_paint::context();
    let mut tab = RepoTab::new_deferred("/nonexistent/narrow-changes".into(), &ctx);
    tab.work.staged = vec![
        git::StatusFile {
            path: "file".into(),
            old_path: None,
            code: 'M',
            area: git::Area::Staged,
        };
        2
    ];
    let commit = Commit::default();
    for (width, elided, shown) in [(400.0, false, 2), (170.0, false, 1), (90.0, true, 1)] {
        let mut output = ctx.run_ui(Default::default(), |ui| {
            let t = Tokens::get(ui.ctx());
            let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(width, ROW_PITCH));
            let row = Row {
                i: 0,
                commit: &commit,
                rect,
                cols: Cols {
                    refs: 0.0,
                    graph: 0.0,
                    hash: 0.0,
                    author: 0.0,
                    when: 0.0,
                    date: 0.0,
                    push: 0.0,
                },
                gx: 0.0,
                lane_w: 0.0,
                node_x: None,
                color: t.accent,
            };
            let painter = ui.painter().with_clip_rect(rect);
            tab.wip_description(&painter, &t, &row, t.dock);
        });
        output.textures_delta.clear();
        let texts: Vec<_> = (output.shapes.iter())
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(text) => Some(text),
                _ => None,
            })
            .collect();
        assert_eq!(texts.len(), shown, "{width}");
        assert_eq!(texts[0].galley.elided, elided, "{width}");
        for text in &texts {
            assert!(text.visual_bounding_rect().right() <= width, "{width}");
        }
    }
}
