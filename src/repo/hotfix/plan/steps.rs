//! Hotfix operation commands, undo, redo and review preview.

use super::*;

impl Finish {
    /// The branches it merges into.
    pub(super) fn targets(&self, c: &Choices) -> Vec<&At> {
        std::iter::once(&self.main)
            .chain(self.develop.as_ref().filter(|_| c.develop))
            .collect()
    }

    /// Why it can't be finished as chosen, if it can't.
    pub(crate) fn problem(&self, c: &Choices) -> Option<String> {
        let tag = c.tag.trim();
        if let Some(p) = crate::release::tag_problem(tag, &self.tags) {
            return Some(p);
        }
        let conflicts = self.conflicts.as_ref()?;
        let names: Vec<&str> = self.targets(c).iter().map(|t| t.name.as_str()).collect();
        conflicts
            .iter()
            .find(|(into, _)| names.contains(&into.as_str()))
            .map(|(into, files)| {
                let or = if *into == self.main.name {
                    ""
                } else {
                    crate::i18n::text("repo-workflows-hotfix-problem-a56c91b5")
                };
                crate::i18n::message(
                    "repo-workflows-hotfix-problem-0225cdbc",
                    &[
                        ("into", (into).clone().into()),
                        ("files-join-1", (files.join(", ")).clone().into()),
                        ("or", (or).into()),
                    ],
                )
            })
    }

    /// The local steps, as one operation: only while every branch is where the plan saw it.
    pub(crate) fn steps(&self, c: &Choices) -> Vec<Vec<String>> {
        let h = &self.hotfix;
        let hotfix_ref = format!("refs/heads/{}", h.name);
        let mut steps = self.unfinished(c);
        // Into the development branch first, so that it ends on the main one.
        for t in self.targets(c).into_iter().rev() {
            let message = merge_message(&h.name, &t.name, &self.main.name);
            steps = steps
                .git(&["checkout", "--no-overwrite-ignore", &t.name, "--"])
                .git(&["merge", "--no-ff", "-m", &message, &hotfix_ref]);
        }
        steps = steps.git(&self.tag_step(c));
        if c.delete {
            steps = steps.git(&["branch", "-D", "--", &h.name]);
        }
        steps.encode()
    }

    /// Only while the hotfix is checked out, and every branch is where the plan saw it.
    fn unfinished(&self, c: &Choices) -> OperationPlan {
        let h = &self.hotfix;
        let hotfix_ref = format!("refs/heads/{}", h.name);
        let hotfix = OperationPlan::default()
            .expect_symref("HEAD", &hotfix_ref)
            .expect_ref_at(&hotfix_ref, &h.head);
        self.targets(c).iter().fold(hotfix, |plan, t| {
            plan.expect_ref_at(&format!("refs/heads/{}", t.name), &t.head)
        })
    }

    /// The tag, on the main branch's merge (as git-flow tags it): signed only when asked, even
    /// where `tag.gpgSign` is set.
    pub(super) fn tag_step(&self, c: &Choices) -> Vec<String> {
        let message = if c.notes.trim().is_empty() {
            c.tag.trim().to_owned()
        } else {
            format!("{}\n\n{}", c.tag.trim(), c.notes.trim())
        };
        let mut step = Vec::new();
        if !c.sign {
            step.extend(strings(&["-c", "tag.gpgSign=false"]));
        }
        step.extend(strings(&[
            "tag",
            if c.sign { "-s" } else { "-a" },
            "--cleanup=whitespace",
            "-m",
            &message,
            "--",
            c.tag.trim(),
            &format!("refs/heads/{}", self.main.name),
        ]));
        step
    }

    /// How the local steps are undone: the hotfix branch back (checked out), the branches
    /// merged into back where they were, the tag gone; only while they are as it left them.
    pub(crate) fn undo(&self, c: &Choices) -> Vec<Vec<String>> {
        let h = &self.hotfix;
        let mut undo = OperationPlan::default()
            .expect_symref("HEAD", &format!("refs/heads/{}", self.main.name));
        for t in self.targets(c) {
            undo = undo.expect_ref(&format!("refs/heads/{}", t.name));
        }
        undo = undo.expect_ref(&format!("refs/tags/{}", c.tag.trim()));
        if c.delete {
            // Not made again since. Made by the checkout: where that is refused (a file is in the
            // way), nothing has changed, and undoing can be tried again.
            undo = undo
                .expect_ref_at(&format!("refs/heads/{}", h.name), "")
                .git(&[
                    "checkout",
                    "--no-overwrite-ignore",
                    "-b",
                    &h.name,
                    &h.head,
                    "--",
                ])
                .then(upstream_back(h));
        } else {
            undo = undo.git(&["checkout", "--no-overwrite-ignore", &h.name, "--"]);
        }
        for t in self.targets(c) {
            undo = undo.git(&["update-ref", &format!("refs/heads/{}", t.name), &t.head]);
        }
        undo.git(&["tag", "-d", c.tag.trim()]).encode()
    }

    /// How redoing puts back what finishing made (the same merges, the same tag) rather than
    /// make new ones, which would no longer be what was pushed: `merged` are where the branches
    /// merged into ended, `tag` the tag's object. Only from where undoing left things.
    pub(crate) fn redo(
        &self,
        c: &Choices,
        merged: &[(String, String)],
        tag: &str,
    ) -> Vec<Vec<String>> {
        let tag_ref = format!("refs/tags/{}", c.tag.trim());
        let mut redo = self.unfinished(c).expect_ref_at(&tag_ref, "");
        // The files first: where that is refused, nothing has changed, and redoing can be tried
        // again.
        if let Some((_, at)) = merged.iter().find(|(name, _)| *name == self.main.name) {
            redo = redo.git(&["checkout", "--no-overwrite-ignore", "--detach", at, "--"]);
        }
        for (name, at) in merged {
            let old = self
                .targets(c)
                .iter()
                .find(|t| &t.name == name)
                .map(|t| t.head.clone())
                .unwrap_or_default();
            redo = redo.git(&["update-ref", &format!("refs/heads/{name}"), at, &old]);
        }
        redo = redo.git(&["update-ref", &tag_ref, tag, ""]).git(&[
            "checkout",
            "--no-overwrite-ignore",
            &self.main.name,
            "--",
        ]);
        if c.delete {
            redo = redo.git(&["branch", "-D", "--", &self.hotfix.name]);
        }
        redo.encode()
    }

    /// The push of the branches merged into and the tag, all or nothing.
    pub(crate) fn push(&self, c: &Choices) -> Option<Vec<String>> {
        let remote = self.remote.as_deref().filter(|_| c.push)?;
        let mut args = strings(&["push", "--atomic", "--", remote]);
        for t in self.targets(c) {
            args.push(format!("refs/heads/{}:{}", t.name, t.remote_ref));
        }
        args.push(format!("refs/tags/{0}:refs/tags/{0}", c.tag.trim()));
        Some(args)
    }

    /// What each step will do, in words, for the dialog.
    pub(crate) fn preview(&self, c: &Choices) -> Vec<String> {
        let h = &self.hotfix;
        let mut out = Vec::new();
        for t in self.targets(c).into_iter().rev() {
            out.push(crate::i18n::message(
                "repo-workflows-hotfix-preview-ab279563",
                &[
                    ("h-name-1", (h.name).clone().into()),
                    (
                        "crate-repo-short-h-head-2",
                        (crate::repo::short(&h.head)).into(),
                    ),
                    ("t-name-3", (t.name).clone().into()),
                ],
            ));
        }
        out.push(crate::i18n::message(
            "repo-workflows-hotfix-preview-523cd105",
            &[
                (
                    "if-c-sign-signed-else-annotated-1",
                    (if c.sign { "signed" } else { "annotated" }).into(),
                ),
                ("c-tag-trim-2", (c.tag.trim()).into()),
                ("self-main-name-3", (self.main.name).clone().into()),
            ],
        ));
        if c.delete {
            out.push(crate::i18n::message(
                "repo-workflows-hotfix-preview-4aeab9fa",
                &[("h-name-1", (h.name).clone().into())],
            ));
        }
        if let Some(remote) = self.remote.as_deref().filter(|_| c.push) {
            let names: Vec<String> = self
                .targets(c)
                .iter()
                .map(|t| {
                    t.remote_ref
                        .strip_prefix("refs/heads/")
                        .unwrap_or(&t.remote_ref)
                        .to_owned()
                })
                .collect();
            out.push(crate::i18n::message(
                "repo-workflows-hotfix-preview-7df6bedd",
                &[
                    (
                        "names-join-and-1",
                        (names.join(crate::i18n::text("repo-workflows-hotfix-preview-e3ee915a")))
                            .clone()
                            .into(),
                    ),
                    ("remote", (remote).into()),
                ],
            ));
        }
        out
    }
}
