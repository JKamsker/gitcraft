//! Undoing or redoing a hotfix that an ignored file holds back changes nothing, and works once
//! the file is moved away.
use super::plan::{At, Choices, Finish};
use crate::git::stack::test_repo::TestRepo;
use crate::repo::OpKind;
use crate::repo::operations::run_steps;

fn at(repo: &TestRepo, name: &str) -> Result<At, String> {
    Ok(At {
        name: name.to_owned(),
        head: repo.tip(name)?,
        remote_ref: format!("refs/heads/{name}"),
        upstream: None,
    })
}

fn blocked(repo: &TestRepo, steps: &[Vec<String>], file: &str) -> Result<(), String> {
    let run = || run_steps(repo.path(), steps, OpKind::plain(), None).0;
    let refs = || repo.git(&["for-each-ref", "--format=%(refname) %(objectname)"]);
    let file = repo.path().join(file);
    let (before, head) = (refs()?, repo.git(&["symbolic-ref", "HEAD"])?);
    std::fs::write(&file, "mine\n").map_err(|e| e.to_string())?;
    let refused = run();
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(
        std::fs::read_to_string(&file).ok().as_deref(),
        Some("mine\n")
    );
    assert_eq!(refs()?, before);
    assert_eq!(repo.git(&["symbolic-ref", "HEAD"])?, head);
    std::fs::remove_file(&file).map_err(|e| e.to_string())?;
    run().map(drop)
}

#[test]
fn a_refused_undo_or_redo_of_a_hotfix_can_be_tried_again() -> Result<(), String> {
    let repo = TestRepo::new("hotfix retry ü")?;
    repo.commit("old.ini", "old\n", "old")?;
    repo.git(&["branch", "hotfix"])?;
    // Main has `new.ini` and ignores `old.ini`, the hotfix the other way round.
    repo.git(&["rm", "-q", "old.ini"])?;
    repo.commit("new.ini", "new\n", "new")?;
    repo.commit(".gitignore", "old.ini\n", "ignore")?;
    repo.git(&["checkout", "-q", "hotfix"])?;
    repo.commit("fix.txt", "fix\n", "fix")?;
    std::fs::write(repo.path().join(".git/info/exclude"), "new.ini\n")
        .map_err(|e| e.to_string())?;
    let plan = Finish {
        hotfix: at(&repo, "hotfix")?,
        base_tag: None,
        tag: "v2".to_owned(),
        main: at(&repo, "main")?,
        develop: None,
        changes: Vec::new(),
        conflicts: None,
        remote: None,
        tags: Vec::new(),
        sign: false,
    };
    let choices = Choices {
        tag: "v2".to_owned(),
        notes: String::new(),
        develop: false,
        delete: true,
        push: false,
        sign: false,
    };
    run_steps(repo.path(), &plan.steps(&choices), OpKind::plain(), None).0?;
    let merged = [("main".to_owned(), repo.tip("main")?)];
    // The tag itself, not its commit.
    let tag = repo.git(&["rev-parse", "refs/tags/v2"])?.trim().to_owned();
    let mut undo = plan.undo(&choices);
    // As the app notes them once finishing is done.
    for step in &mut undo {
        if let [_, name, at] = step.as_mut_slice() {
            match name.as_str() {
                "refs/heads/main" if at.is_empty() => at.clone_from(&merged[0].1),
                "refs/tags/v2" if at.is_empty() => at.clone_from(&merged[0].1),
                _ => {}
            }
        }
    }
    blocked(&repo, &undo, "old.ini")?;
    assert_eq!(repo.tip("main")?, plan.main.head);
    assert_eq!(repo.tip("HEAD")?, plan.hotfix.head);
    blocked(&repo, &plan.redo(&choices, &merged, &tag), "new.ini")?;
    assert_eq!(
        repo.git(&["symbolic-ref", "HEAD"])?.trim(),
        "refs/heads/main"
    );
    assert_eq!(repo.tip("HEAD")?, merged[0].1);
    assert!(repo.tip("hotfix").is_err());
    assert_eq!(repo.git(&["status", "--porcelain"])?, "");
    Ok(())
}
