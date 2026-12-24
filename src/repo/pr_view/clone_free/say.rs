//! Why something couldn't be read, in words, with what helps.

use egui::Ui;

use super::Intent;
use crate::forge::clone_free::ReadError;
use crate::i18n::{message, text};
use crate::theme::Tokens;

/// What the user can do about an error shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Remedy {
    Again,
    Reload,
}

pub(super) fn words(error: &ReadError) -> String {
    let because = |key: &str, why: &str| {
        if why.trim().is_empty() {
            text("clone-free-no-reason").to_owned()
        } else {
            let why = crate::git::display_error(why);
            message(key, &[("reason", why.into())])
        }
    };
    match error {
        ReadError::SignIn { host } => {
            // A link can name any host, one made to look like GitHub included.
            let key = if host == "github.com" {
                "clone-free-sign-in"
            } else {
                "clone-free-sign-in-elsewhere"
            };
            message(key, &[("host", host.as_str().into())])
        }
        ReadError::OtherAccount { account, on, host } => message(
            "clone-free-other-account",
            &[
                ("account", account.as_str().into()),
                ("on", on.as_str().into()),
                ("host", host.as_str().into()),
            ],
        ),
        ReadError::Refused => text("clone-free-refused").to_owned(),
        ReadError::Forbidden(why) => because("clone-free-forbidden", why),
        ReadError::NotFound => text("clone-free-not-found").to_owned(),
        ReadError::RateLimited { retry_at } => match retry_at.and_then(clock) {
            Some(time) => message("clone-free-rate-limit-until", &[("time", time.into())]),
            None => text("clone-free-rate-limit").to_owned(),
        },
        ReadError::Moved => text("clone-free-moved").to_owned(),
        ReadError::TooLarge => text("clone-free-too-large").to_owned(),
        ReadError::NotAFile => text("clone-free-not-a-file").to_owned(),
        ReadError::Offline(pause) => pause.why().to_owned(),
        ReadError::Cancelled => text("clone-free-stopped").to_owned(),
        ReadError::Other(why) => because("clone-free-failed", why),
    }
}

/// The time of day at `seconds`, on this machine's clock.
fn clock(seconds: u64) -> Option<String> {
    let at = jiff::Timestamp::from_second(i64::try_from(seconds).ok()?).ok()?;
    let here = at.to_zoned(jiff::tz::TimeZone::system());
    Some(here.strftime("%H:%M").to_string())
}

/// `error` and the buttons that help with it.
pub(super) fn show(ui: &mut Ui, error: &ReadError, intent: &mut Option<Intent>) -> Option<Remedy> {
    let t = Tokens::get(ui.ctx());
    let mut remedy = None;
    ui.colored_label(t.danger, words(error));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        let login = matches!(
            error,
            ReadError::SignIn { .. }
                | ReadError::OtherAccount { .. }
                | ReadError::Refused
                | ReadError::Forbidden(_)
                | ReadError::NotFound
        );
        if login && ui.button(text("clone-free-settings")).clicked() {
            *intent = Some(Intent::Settings);
        }
        if *error == ReadError::Moved {
            if ui.button(text("clone-free-reload")).clicked() {
                remedy = Some(Remedy::Reload);
            }
        } else if !matches!(error, ReadError::TooLarge | ReadError::NotAFile)
            && ui.button(text("clone-free-again")).clicked()
        {
            error.retried();
            remedy = Some(Remedy::Again);
        }
    });
    remedy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rate_limit_says_when_it_ends() {
        let limited = |retry_at| words(&ReadError::RateLimited { retry_at });
        let time = clock(2_000_000_000).unwrap_or_default();
        assert_eq!(time.len(), 5, "{time}");
        assert!(limited(Some(2_000_000_000)).contains(&time));
        // A time that can't be shown isn't.
        assert_eq!(limited(Some(u64::MAX)), limited(None));
    }
}
