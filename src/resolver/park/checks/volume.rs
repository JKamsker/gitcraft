//! Parking on the filesystem the temp folder is on, whichever that is: `ci/windows_volumes.py`
//! points it at FAT32, exFAT and ReFS volumes. It goes through whole, or it is refused with
//! the merge untouched, and the outcome says which.
use super::recording_kill::{fixture, live_original, untouched};
use super::recording_regressions::refs_clean;
use super::*;

#[test]
#[ignore = "says what this filesystem supports: run by ci/windows_volumes.py"]
fn a_merge_is_put_aside_whole_or_refused_untouched() {
    let (f, _) = fixture("park");
    effects::NOTES.with(|n| n.borrow_mut().clear());
    match park(&f.0, "test-id", &["file".into()]) {
        Ok(p) => {
            assert_eq!(list_all(&f.0).unwrap(), (vec![p.clone()], Vec::new()));
            bring_back(&f.0, &p).unwrap();
            live_original(&f);
            drop_to_branch(&f.0, &p).unwrap();
            refs_clean(&f, &p);
            println!("outcome: put aside and brought back whole");
        }
        Err(e) => {
            live_original(&f);
            assert_eq!(list_all(&f.0).unwrap(), (Vec::new(), Vec::new()));
            println!("outcome: refused, nothing changed: {e}");
        }
    }
    untouched(&f);
    let notes = effects::NOTES.with(|n| n.borrow().clone());
    let unflushed = |n: &&String| n.starts_with("directory-flush-unsupported");
    println!(
        "directory flushes the filesystem doesn't have: {}",
        notes.iter().filter(unflushed).count()
    );
}
