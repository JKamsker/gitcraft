//! Explicit push, pull and force-with-lease command assembly. The steps are typed
//! (`OperationPlan`), and saved as the argv they encode to.

use super::*;

/// Where a refused push to `to` (the ref the refused line names) went: only a branch can be
/// looked at and replaced (not Gerrit's `refs/for/main`: `None`). The remote is the one the push
/// named, if it did (`Some(None)` leaves it to git's config); the branch is the one the line
/// names, as a remote's push refspecs may have sent it under another name than the one asked.
pub(in crate::repo) fn refused_target(asked: Option<Target>, to: &str) -> Option<Option<Target>> {
    let name = to.strip_prefix("refs/heads/")?;
    Some(asked.map(|t| Target {
        remote: t.remote,
        branch: name.to_owned(),
    }))
}

/// A first push of `branch` to `remote`, tracking it: the full ref (a tag of the same name must
/// not be what is pushed), no `:dst` (which would bypass `remote.<name>.push`, Gerrit's
/// refs/for/*), and `simple` (with push.default=upstream, a source alone goes to the branch it
/// tracks).
pub(in crate::repo) fn publish_ops(branch: &str, remote: &str) -> Vec<Vec<String>> {
    let to = format!("refs/heads/{branch}");
    let args = [
        "-c",
        "push.default=simple",
        "push",
        "--porcelain",
        "-u",
        "--",
        remote,
        to.as_str(),
    ];
    OperationPlan::default().git(&args).encode()
}

/// A push of the branch checked out to where it is tracked, its outcome read from `--porcelain`.
pub(super) fn tracked_push_ops() -> Vec<Vec<String>> {
    OperationPlan::default()
        .git(&["push", "--porcelain"])
        .encode()
}

/// The push `args` of a fork's branch under the name it has there (`forks::plan::renamed_push`),
/// its outcome read from `--porcelain`.
pub(super) fn renamed_push_ops(mut args: Vec<String>) -> Vec<Vec<String>> {
    args.insert(1, "--porcelain".to_owned());
    OperationPlan::default().git(&args).encode()
}

/// A push of `branch` to `target`, named in full; `-u` for a first one.
pub(super) fn explicit_push(
    branch: &str,
    target: &Target,
    publish: bool,
    label: &str,
) -> (Attempt, Vec<Vec<String>>) {
    let track: &[&str] = if publish { &["-u"] } else { &[] };
    let refspec = format!("refs/heads/{branch}:refs/heads/{}", target.branch);
    let args = [
        &["push", "--porcelain"][..],
        track,
        &["--", target.remote.as_str(), refspec.as_str()],
    ]
    .concat();
    let attempt = Attempt {
        label: label.to_owned(),
        branch: branch.to_owned(),
        target: Some(target.clone()),
        commit: None,
        publish,
        done: None,
    };
    (attempt, OperationPlan::default().git(&args).encode())
}

/// A pull of the remote branch `target` (which need not be the upstream), the way `mode` pulls.
pub(in crate::repo) fn pull_from(mode: PullMode, target: &Target) -> Vec<Vec<String>> {
    let from = format!("refs/heads/{}", target.branch);
    let args = [mode.args(), &[target.remote.as_str(), from.as_str()]].concat();
    OperationPlan::default().git(&args).encode()
}

/// A force push of what was checked: the branch's commit then (refused if the branch has
/// moved since), over the remote's commit then (refused by git if the remote has moved since:
/// the lease). `--force-if-includes` where git has it; with the lease's commit given, as here,
/// git does no more with it, the lease is what guards.
pub(in crate::repo) fn force_push_ops(r: &Rejection) -> Vec<Vec<String>> {
    let dst = format!("refs/heads/{}", r.target.branch);
    let lease = format!("--force-with-lease={dst}:{}", r.remote);
    let includes: &[&str] = if r.if_includes {
        &["--force-if-includes"]
    } else {
        &[]
    };
    let refspec = format!("{}:{dst}", r.local);
    let push = [
        &["push", "--porcelain", lease.as_str()][..],
        includes,
        &["--", r.target.remote.as_str(), refspec.as_str()],
    ]
    .concat();
    let mut steps = OperationPlan::default()
        .expect_ref_at(&format!("refs/heads/{}", r.branch), &r.local)
        .git(&push);
    // A first push: tracked as `-u` would have (which sets nothing for a commit pushed).
    if r.publish {
        let key = |key: &str| format!("branch.{}.{key}", r.branch);
        steps = steps
            .git(&["config", &key("remote"), &r.target.remote])
            .git(&["config", &key("merge"), &dst]);
    }
    steps.encode()
}

/// The confirmation of a force push, naming what it takes off the remote, and the push it
/// runs as it will be taken in.
pub(super) fn force_dialog(r: &Rejection) -> (Attempt, Dialog) {
    let title = format!("Force push {} to {}", r.branch, r.target.label());
    let attempt = Attempt {
        label: title.clone(),
        branch: r.branch.clone(),
        target: Some(r.target.clone()),
        commit: Some(r.local.clone()),
        publish: r.publish,
        done: None,
    };
    let dialog = Dialog::confirm(
        &title,
        banner::force_body(r),
        crate::i18n::text("repo-workflows-push-force-dialog-1d502fc3"),
        force_push_ops(r),
        None,
    );
    (attempt, dialog)
}

#[cfg(test)]
#[path = "commands_argv_tests.rs"]
mod argv_tests;
