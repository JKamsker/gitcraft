//! The editor of the selected commit's message: opening, filling and leaving it (other
//! features go through these), its keyboard focus and save/cancel handling.

use super::*;

/// A commit's message being edited in the right pane (double-click on it).
pub(in crate::repo) struct Reword {
    pub(super) hash: String,
    pub(super) subject: String,
    pub(super) body: String,
    /// Put the cursor in the summary on the next frame.
    pub(super) focus: bool,
    /// Opened from the commit's menu: the message goes in once the commit's detail is read.
    pub(super) fill: bool,
}

impl RepoTab {
    /// Opens the editor of the message of `hash`, filled in once the commit's detail is read.
    pub(in crate::repo) fn open_message_editor(&mut self, hash: String) {
        self.reword = Some(Reword {
            hash,
            subject: String::new(),
            body: String::new(),
            focus: true,
            fill: true,
        });
        self.fill_message_editor();
    }

    /// Puts the message in an editor opened from the menu, when the detail it comes from is in.
    pub(in crate::repo) fn fill_message_editor(&mut self) {
        let (Some(reword), Some(detail)) = (&mut self.reword, &self.detail) else {
            return;
        };
        if reword.fill && reword.hash == detail.hash {
            let (subject, body) = detail
                .message
                .split_once('\n')
                .map(|(s, b)| (s, b.trim()))
                .unwrap_or((detail.message.as_str(), ""));
            reword.subject = subject.to_owned();
            reword.body = body.to_owned();
            reword.fill = false;
        }
    }

    /// Leaves the message editor, dropping what was typed in it.
    pub(in crate::repo) fn close_message_editor(&mut self) {
        self.reword = None;
    }
}

#[cfg(test)]
impl Reword {
    /// An editor someone typed `subject` and `body` in; `focus`: its summary takes the cursor.
    pub(in crate::repo) fn typed(hash: &str, subject: &str, body: &str, focus: bool) -> Self {
        Self {
            hash: hash.to_owned(),
            subject: subject.to_owned(),
            body: body.to_owned(),
            focus,
            fill: false,
        }
    }

    pub(in crate::repo) fn subject(&self) -> &str {
        &self.subject
    }
}

impl Reword {
    /// The summary, then the description after a blank line.
    pub(super) fn message(&self) -> String {
        let (subject, body) = (self.subject.trim(), self.body.trim());
        if body.is_empty() {
            subject.to_owned()
        } else {
            format!("{subject}\n\n{body}")
        }
    }
}

/// The summary and description being edited, with Save and Cancel: `Some(true)` to save,
/// `Some(false)` to cancel.
pub(super) fn reword_editor(ui: &mut Ui, reword: &mut Reword) -> Option<bool> {
    let t = Tokens::get(ui.ctx());
    let summary = ui.add(
        egui::TextEdit::singleline(&mut reword.subject)
            .font(theme::semibold(14.0))
            .hint_text(crate::i18n::text("repo-core-0886"))
            .desired_width(f32::INFINITY),
    );
    if reword.focus {
        summary.request_focus();
        reword.focus = false;
    }
    ui.add_space(4.0);
    let body = ui.add(
        egui::TextEdit::multiline(&mut reword.body)
            .hint_text(crate::i18n::text("repo-core-0887"))
            .desired_rows(4)
            .desired_width(f32::INFINITY),
    );
    ui.add_space(6.0);
    let can_save = !reword.subject.trim().is_empty();
    // The keys are the editor's from its own fields, or when nothing else has them: Escape in
    // the terminal or another field, or one closing a dialog, doesn't throw the message away.
    // Escape in a text field takes the focus away before anything is drawn, so what counts is
    // which widget had it as the pass began.
    let ctx = ui.ctx().clone();
    ctx.add_plugin(FocusBefore);
    let before = ctx.data(|d| d.get_temp::<Option<egui::Id>>(egui::Id::new(FocusBefore::KEY)));
    let keys_here = summary.has_focus()
        || body.has_focus()
        || match before {
            Some(Some(id)) => id == summary.id || id == body.id,
            Some(None) => ctx.memory(|m| m.focused().is_none() && m.top_modal_layer().is_none()),
            // Not known yet (the editor's first pass): only its own fields.
            None => false,
        };
    let (save_keys, cancel_keys) = ui.input(|i| {
        (
            keys_here && i.modifiers.command && i.key_pressed(Key::Enter),
            keys_here && i.key_pressed(Key::Escape),
        )
    });
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        if widgets::primary_button(ui, crate::i18n::text("repo-core-0888"), can_save, 110.0)
            .clicked()
        {
            out = Some(true);
        }
        if ui.button(crate::i18n::text("repo-core-0443")).clicked() {
            out = Some(false);
        }
        ui.label(
            RichText::new(crate::i18n::text("repo-core-0889"))
                .small()
                .color(t.text_faint),
        );
    });
    if save_keys && can_save {
        out = Some(true);
    } else if cancel_keys {
        out = Some(false);
    }
    out
}

/// Keeps in temp memory (under [`FocusBefore::KEY`]) which widget had the keyboard when the
/// last pass ended, before the next one's input is taken in: egui then takes the focus away
/// from a text field for an Escape pressed in it, so that afterwards an Escape typed in the
/// commit box or a search field looks like one pressed with nothing focused.
pub(super) struct FocusBefore;

impl FocusBefore {
    const KEY: &'static str = "gitcraft-focus-before-pass";
}

impl egui::Plugin for FocusBefore {
    fn debug_name(&self) -> &'static str {
        "focus before the pass"
    }

    fn input_hook(&mut self, ctx: &egui::Context, _input: &mut egui::RawInput) {
        let focused = ctx.memory(|m| m.focused());
        ctx.data_mut(|d| d.insert_temp(egui::Id::new(Self::KEY), focused));
    }
}
