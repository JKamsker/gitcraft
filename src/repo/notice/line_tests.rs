use super::*;
use crate::authorship::branch::Figures;

fn tab() -> RepoTab {
    let ctx = egui::Context::default();
    RepoTab::new_deferred("/nowhere/status-line".into(), &ctx)
}

#[test]
fn what_is_said_replaces_what_was_said_before() {
    let mut tab = tab();
    assert!(tab.status.is_none());
    tab.say(Notice::plain(("Fetched".into(), false)));
    tab.say(Notice::plain(("No network".into(), true)));
    assert_eq!(tab.status.as_deref(), Some(&("No network".into(), true)));
    tab.say_nothing();
    assert!(tab.status.is_none());
}

/// A failure keeps its reason; a success, or an empty line, doesn't turn into one.
#[test]
fn only_a_failure_is_added_to() {
    let mut tab = tab();
    tab.add_to_failure("why");
    assert!(tab.status.is_none());
    tab.say(Notice::authorship("main".into(), Figures::default()));
    let said = tab.status.as_deref().cloned();
    tab.add_to_failure("why");
    assert_eq!(tab.status.as_deref().cloned(), said);
    assert!(tab.status.as_ref().and_then(Notice::projected).is_some());
    tab.say(Notice::plain(("Push failed".into(), true)));
    tab.add_to_failure("why");
    assert_eq!(
        tab.status.as_deref(),
        Some(&("Push failed\nwhy".into(), true))
    );
}

/// Words changed after the fact aren't what the message was drawn from any more.
#[test]
fn rewording_drops_the_form_the_message_came_in() {
    let mut tab = tab();
    tab.say(Notice::authorship("main".into(), Figures::default()));
    tab.reword_status(|text, failed| {
        assert!(!failed);
        text.push_str(" (Push not run)");
    });
    assert!(tab.status.as_ref().and_then(Notice::projected).is_none());
    assert!(
        (tab.status.as_deref()).is_some_and(|(text, _)| text.ends_with(" (Push not run)")),
        "{:?}",
        tab.status
    );
}

/// A branch name Git would read as an option is refused, and the status line says so.
#[test]
fn names_git_would_read_as_options_are_refused() {
    let mut tab = tab();
    tab.say(Notice::authorship("main".into(), Figures::default()));
    let said = tab.status.as_deref().cloned();
    for fine in ["feature/-x", "refs/tags/v1"] {
        assert!(!tab.refuses_option_like(fine));
    }
    assert_eq!(tab.status.as_deref().cloned(), said);
    assert!(tab.status.as_ref().and_then(Notice::projected).is_some());
    assert!(tab.refuses_option_like("--orphan=x"));
    let refused = tab.status.as_deref();
    assert!(refused.is_some_and(|(text, failed)| *failed && text.contains("--orphan=x")));
    assert!(tab.status.as_ref().and_then(Notice::projected).is_none());
    tab.say_nothing();
    assert!(tab.refuses_option_like("") && tab.status.is_some());
}
