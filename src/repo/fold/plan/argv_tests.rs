//! The exact argv each fold plan saves (#193), taken from the producers before they built typed
//! steps.
use super::*;
use crate::repo::operations::read_back;
use crate::repo::ops;

const SYMREF: [&str; 3] = ["\0expect-symref", "HEAD", "refs/heads/-main"];

fn plan() -> Plan {
    let commit = |hash: &str| RebaseCommit {
        hash: hash.to_owned(),
        ..RebaseCommit::default()
    };
    Plan {
        target: commit("t1"),
        after: vec![commit("a1")],
        pushed: Vec::new(),
        root: false,
        head: "h1".to_owned(),
        branch: "-main".to_owned(),
        staged: 1,
        keep_fixup: false,
    }
}

fn guards() -> Vec<Vec<String>> {
    ops(&[
        &SYMREF,
        &["\0expect", "HEAD", "h1"],
        &["\0expect", "MERGE_HEAD", ""],
        &["\0expect", "CHERRY_PICK_HEAD", ""],
        &["\0expect", "REVERT_HEAD", ""],
        &["\0expect", "REBASE_HEAD", ""],
    ])
}

#[test]
fn folding_and_keeping_the_fixup_save_the_same_argv() {
    let soft = Undo::HeadMove { mode: "--soft" };
    let commit: &[&str] = &["commit", "--fixup=t1"];
    let (kept, undo) = plan().keep_steps();
    assert_eq!(kept, [guards(), ops(&[commit])].concat());
    assert_eq!(undo, soft);
    let rebase = ["-c", "sequence.editor=cp x", "rebase", "-i", "t1^"];
    let (folded, undo) = plan().fold_steps(rebase.map(str::to_owned).to_vec());
    let steps = ops(&[
        &["\0expect-fold-safe", "t1"],
        commit,
        &["\0expect-fold-ignored", "t1"],
        &rebase,
        &[
            "diff",
            "--quiet",
            "--no-ext-diff",
            "ORIG_HEAD",
            "HEAD",
            "--",
        ],
    ]);
    assert_eq!(folded, [guards(), steps].concat());
    assert_eq!(undo, soft);
    let read = read_back(&folded);
    assert!(read[6].contains("FoldSafe") && read[8].contains("FoldIgnored"));
    assert_eq!([&read[7], &read[9], &read[10]], ["git"; 3]);
}

#[test]
fn taking_a_stopped_fold_back_saves_the_same_argv() {
    let stopped = plan().stopped();
    let soft: &[&str] = &["reset", "--soft", "h1"];
    assert_eq!(
        stopped.put_back_steps(),
        ops(&[&SYMREF, &["reset", "-q", "--keep", "ORIG_HEAD"], soft])
    );
    assert_eq!(
        stopped.abort_steps("f1"),
        ops(&[
            &["\0expect", "refs/heads/-main~1", "h1"],
            &["\0expect", "refs/heads/-main", "f1"],
            &["\0expect", "ORIG_HEAD", "f1"],
            &["rebase", "--abort"],
        ])
    );
    assert_eq!(
        stopped.unfixup_steps(),
        ops(&[&SYMREF, &["\0expect", "refs/heads/-main~1", "h1"], soft])
    );
}

#[test]
fn continuing_a_fold_and_its_left_over_fixup_save_the_same_argv() -> Result<(), String> {
    let stopped = plan().stopped();
    let soft: &[&str] = &["reset", "--soft", "h1"];
    let learnt: &[&str] = &["\0expect", "HEAD", ""];
    let OpKind::Normal(kind, before) = stopped.continue_kind() else {
        return Err("continuing a fold is an ordinary operation".into());
    };
    assert_eq!(before, "h1");
    assert_eq!(
        kind,
        Undo::Custom {
            undo: ops(&[&SYMREF, learnt, soft]),
            redo: ops(&[
                &SYMREF,
                learnt,
                &["\0expect", "ORIG_HEAD", ""],
                &["reset", "--soft", "ORIG_HEAD"],
            ]),
        }
    );
    let left = stopped.leftover_undo("f1");
    assert_eq!(left.undo, ops(&[&SYMREF, soft]));
    assert_eq!(left.redo, ops(&[&SYMREF, &["reset", "--soft", "f1"]]));
    Ok(())
}
