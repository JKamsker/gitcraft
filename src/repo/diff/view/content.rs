//! Specialized diff presentations keep their loading/error/search behavior together.
use super::*;
use crate::repo::diff::DiffAct;
use crate::repo::diff::encrypted;
use crate::repo::file_view::FileViewAct;
use crate::repo::symbol_biography::navigate;

impl RepoTab {
    /// Structural errors explain the fallback, then allow ordinary diff rows below.
    pub(super) fn structural_content(&mut self, ui: &mut Ui) -> bool {
        let Some(view) = &self.diff else { return false };
        if !view.structural.enabled {
            return false;
        }
        match &view.structural.result {
            None => {
                ui.centered_and_justified(|ui| ui.add(crate::spinner::Spinner::new()));
            }
            Some(Ok(data)) => {
                if self.find.open {
                    self.find.rendered(
                        ui,
                        format!(
                            "syntax:{:?}:{}:{}",
                            view.key,
                            view.request,
                            view.structural.generation()
                        ),
                        |t| structural::search_document(data, t),
                    );
                } else {
                    structural::show(ui, data);
                }
            }
            Some(Err(reason)) => {
                ui.colored_label(Tokens::get(ui.ctx()).warning, reason);
                ui.label(crate::i18n::text("repo-core-2354"));
                ui.separator();
                return false;
            }
        }
        true
    }

    pub(super) fn markdown_content(&mut self, ui: &mut Ui, path: &str, as_file: bool) {
        let t = Tokens::get(ui.ctx());
        let Some(view) = &mut self.diff else { return };
        match &view.rendered {
            None => {
                ui.centered_and_justified(|ui| ui.add(crate::spinner::Spinner::new()));
            }
            Some(Err(e)) => {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.colored_label(
                        t.danger,
                        crate::git::display_error(&crate::forge::inbox::display_error(e)),
                    );
                });
            }
            Some(Ok(md)) => {
                if self.find.open {
                    self.find.rendered(
                        ui,
                        format!(
                            "markdown:{:?}:{}:{}:{as_file}",
                            view.key, view.request, view.rendered_load
                        ),
                        |t| {
                            let mut doc = find::rendered::Document::default();
                            if as_file {
                                doc.markdown(&md.file, t.text);
                            } else {
                                for (change, text) in &md.blocks {
                                    let color = match change {
                                        rendered::Change::Kept => t.text,
                                        rendered::Change::Removed => t.danger,
                                        rendered::Change::Added => t.success,
                                    };
                                    doc.markdown(text, color);
                                }
                            }
                            doc
                        },
                    );
                } else {
                    rendered::show(ui, path, md, &mut view.markdown, !as_file);
                }
            }
        }
    }

    pub(super) fn whole_file_content(&mut self, ui: &mut Ui, path: &str, acts: &mut Vec<Action>) {
        let Some(view) = &self.diff else { return };
        let before = matches!(&view.file, Some(Ok(f)) if f.before);
        let old_path = match &view.data {
            Some(Ok(d)) => old_name(&d.header),
            _ => None,
        };
        let rev = sides(&view.key).map(|(new, old)| if before { old } else { new });
        // Names are followed at the side shown, and compared with the other one.
        let names = sides(&view.key).map(|(new, old)| {
            let earlier = old_path.clone().unwrap_or_else(|| path.to_owned());
            let (new, old) = ((new, path.to_owned()), (old, earlier));
            if before { (old, new) } else { (new, old) }
        });
        let link_menu = self.link_menu(None);
        let menu = || link_menu.clone();
        let mut link = |ui: &mut Ui, lines: crate::forge::links::Lines| {
            let place = navigate::Place {
                rev: names.as_ref().map(|((rev, _), _)| rev.as_str()),
                path: names.as_ref().map_or(path, |((_, path), _)| path),
                other: names.as_ref().map(|(_, (rev, path))| (&**rev, &**path)),
                old: before,
            };
            let picked = lines.first as usize..=lines.last as usize;
            let picked = navigate::pointed(ui, picked, place.path);
            navigate::items(ui, &place, picked, acts);
            if let (Some(rev), Some(menu)) = (&rev, menu()) {
                let target = Target::File {
                    rev: rev.clone(),
                    path: path.to_owned(),
                    lines: Some(lines),
                };
                menu.items(ui, &lines.label(), &target, acts);
            }
        };
        let links = Some(&mut link as file_text::LineMenu<'_>);
        let pick = |range| picked_in_file(&view.key, old_path.as_deref(), before, range);
        let history = pick((1, 1))
            .map(|_| ())
            .ok_or(crate::i18n::text("repo-core-1856"));
        // Lines picked in one version aren't those of another one of the same file.
        let id = ("diff_file", &path, format!("{:?}", view.key));
        if let Some(p) = file_text::show(
            ui,
            id,
            view.file.as_ref(),
            &mut self.find,
            || find::Source::DiffFile(path.to_owned()),
            history,
            links,
            None,
        )
        .and_then(pick)
        {
            acts.push(Action::FileView(FileViewAct::LineHistory {
                path: p.path,
                at: p.at,
                range: p.range,
            }));
        }
    }

    /// Ready rich content owns the area; a Plain result annotates ordinary diff rows.
    pub(super) fn rich_content(
        &mut self,
        ui: &mut Ui,
        kind: rich::RichKind,
        acts: &mut Vec<Action>,
    ) -> bool {
        let t = Tokens::get(ui.ctx());
        let Some(view) = &mut self.diff else {
            return true;
        };
        match &view.rich {
            None => {
                ui.centered_and_justified(|ui| ui.add(crate::spinner::Spinner::new()));
                return true;
            }
            Some((_, Err(e))) => {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.colored_label(
                        t.danger,
                        crate::git::display_error(&crate::forge::inbox::display_error(e)),
                    );
                });
                return true;
            }
            Some((_, Ok(rich::Rich::Ready(diff)))) => {
                let metadata_generation = view.rich_state.search_generation(ui.ctx());
                if self.find.open {
                    self.find.rendered(
                        ui,
                        format!(
                            "rich:{:?}:{}:{}:{metadata_generation}",
                            view.key, view.request, view.rich_load
                        ),
                        |t| rich::search_document(diff, &view.rich_state, t),
                    );
                } else {
                    rich::show(ui, diff, &mut view.rich_state, acts);
                }
                return true;
            }
            Some((_, Ok(rich::Rich::Plain(note)))) => rich::fallback_note(ui, kind, note),
        }
        false
    }
    /// The decrypt control and decrypted document share the encrypted view's lifetime.
    pub(super) fn encrypted_content(&mut self, ui: &mut Ui, acts: &mut Vec<Action>) -> bool {
        let Some(view) = &self.diff else { return false };
        let idle = self.busy_op.is_none();
        if matches!(&view.data, Some(Ok(data)) if data.sops) {
            ui.horizontal_wrapped(|ui| {
                ui.label(crate::i18n::text("repo-core-2344"));
                if view.lines.is_some() {
                    ui.label(crate::i18n::text("repo-core-2345"));
                }
                let mut encoding = view.encrypted.json_encoding;
                egui::ComboBox::from_id_salt("sops_json_encoding")
                    .selected_text(encoding.label())
                    .show_ui(ui, |ui| {
                        use encrypted::JsonEncoding;
                        for choice in [
                            JsonEncoding::Ask,
                            JsonEncoding::Document,
                            JsonEncoding::Binary,
                        ] {
                            ui.selectable_value(&mut encoding, choice, choice.label());
                        }
                    });
                if encoding != view.encrypted.json_encoding {
                    acts.push(Action::Diff(DiffAct::DecryptedEncoding(encoding)));
                }
                if view.encrypted.enabled {
                    if ui.button(crate::i18n::text("repo-core-2347")).clicked() {
                        acts.push(Action::Diff(DiffAct::Decrypted(false)));
                    }
                } else if ui
                    .add_enabled(
                        idle && !self.loading && view.request == view.data_request,
                        egui::Button::new(crate::i18n::text("repo-core-2348")),
                    )
                    .on_hover_text(crate::i18n::text("repo-core-2349"))
                    .clicked()
                {
                    acts.push(Action::Diff(DiffAct::Decrypted(true)));
                }
            });
        }
        if view.encrypted.enabled {
            if let Some(view) = &mut self.diff {
                encrypted::show(ui, &mut view.encrypted);
            }
            return true;
        }
        false
    }
}
