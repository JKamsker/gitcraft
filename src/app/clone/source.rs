//! Discovery supplies clone addresses, never API credentials.
use super::*;
use crate::launch::Then;
pub(super) struct CloneSource {
    https: String,
    ssh: String,
    /// The pull request to open in the clone once it is there.
    pull_request: Option<u64>,
}
impl App {
    pub(in crate::app) fn start_discovered_clone(&mut self, https: String, ssh: String) {
        self.start_clone();
        self.set_clone_url(&https);
        if let Some(form) = &mut self.clone_form {
            form.source = Some(CloneSource {
                https,
                ssh,
                pull_request: None,
            });
        }
    }

    /// Opens the clone dialog for the repository of a pull request reviewed without a clone,
    /// which opens in it once it is cloned.
    pub(in crate::app) fn offer_review_clone(&mut self, https: String, ssh: String, number: u64) {
        if self.clone_busy(&https) {
            return;
        }
        self.start_discovered_clone(https, ssh);
        if let Some(source) = self.clone_form.as_mut().and_then(|f| f.source.as_mut()) {
            source.pull_request = Some(number);
        }
    }
}

impl CloneForm {
    /// The pull request to open in the clone made of this form: none when another address was
    /// typed over the one it is at.
    pub(super) fn pull_request(&self) -> Option<Then> {
        let source = self.source.as_ref()?;
        let number = source.pull_request?;
        let url = self.url.trim();
        (url == source.https || url == source.ssh).then(|| Then::PullRequest {
            number,
            remote: "origin".to_owned(),
        })
    }
}

pub(super) fn controls(ui: &mut Ui, form: &mut CloneForm) {
    let Some(source) = &form.source else {
        return;
    };
    let mut ssh = form.url == source.ssh;
    let before = ssh;
    ui.horizontal(|ui| {
        ui.radio_value(&mut ssh, false, "HTTPS");
        ui.radio_value(&mut ssh, true, "SSH");
    });
    if before != ssh {
        form.url = if ssh {
            source.ssh.clone()
        } else {
            source.https.clone()
        };
        if !form.name_edited {
            form.name = git::clone_dir_name(&form.url);
        }
        form.auth = false;
        form.username.clear();
        form.password.clear();
        form.error = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable};
    fn form() -> CloneForm {
        CloneForm {
            source: Some(CloneSource {
                https: "https://github.com/owner/repo.git".into(),
                ssh: "git@github.com:owner/repo.git".into(),
                pull_request: Some(7),
            }),
            open_after: true,
            options: Default::default(),
            depth: String::new(),
            sparse_folders: String::new(),
            url: "https://github.com/owner/repo.git".into(),
            parent: "/chosen/destination".into(),
            name: "custom-name".into(),
            name_edited: true,
            error: None,
            focus: false,
            auth: true,
            username: "old-user".into(),
            password: "old-secret".into(),
        }
    }
    #[test]
    fn discovered_clone_transport_preserves_destination_and_clears_retry_credentials() {
        let mut harness = Harness::new_ui_state(
            |ui, form: &mut CloneForm| {
                controls(ui, form);
                ui.checkbox(&mut form.open_after, "Open after clone");
            },
            form(),
        );
        harness.run();
        harness.get_by_label("SSH").click();
        harness.run();
        assert_eq!(harness.state().url, "git@github.com:owner/repo.git");
        assert_eq!(harness.state().name, "custom-name");
        assert_eq!(harness.state().parent, "/chosen/destination");
        assert!(harness.state().password.is_empty());
        assert!(!harness.state().auth);
        harness.get_by_label("Open after clone").click();
        harness.run();
        assert!(!harness.state().open_after);
        harness.get_by_label("HTTPS").click();
        harness.run();
        assert_eq!(harness.state().url, "https://github.com/owner/repo.git");
        assert!(!harness.state().open_after);
    }

    #[test]
    fn a_pull_request_opens_only_in_a_clone_of_its_repository() {
        let mut form = form();
        let opens = |form: &CloneForm| match form.pull_request() {
            Some(Then::PullRequest { number, remote }) => Some((number, remote)),
            _ => None,
        };
        assert_eq!(opens(&form), Some((7, "origin".to_owned())));
        form.url = "git@github.com:owner/repo.git ".into();
        assert!(opens(&form).is_some());
        form.url = "https://github.com/me/another.git".into();
        assert_eq!(opens(&form), None);
    }
}
