use std::collections::BTreeMap;
use std::path::Path;
/// Serializes this process's ref updates. The refs live in a file of the fixture's own
/// `.git`, like Git's, so a restarted process (the kill tests' parent) sees what a killed
/// child wrote. Each update is written before the call returns, so it survives the kill.
static REFS: std::sync::Mutex<()> = std::sync::Mutex::new(());
fn with_refs<T>(repo: &Path, f: impl FnOnce(&mut BTreeMap<String, String>) -> T) -> T {
    let _guard = REFS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let path = repo.join(".git/fake-refs.json");
    let mut refs: BTreeMap<String, String> = match std::fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes).unwrap(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(e) => panic!("fake refs {}: {e}", path.display()),
    };
    let before = refs.clone();
    let value = f(&mut refs);
    if refs != before {
        std::fs::write(&path, serde_json::to_vec(&refs).unwrap()).unwrap();
    }
    value
}
#[derive(Default)]
pub struct Call {
    pub env: Vec<(&'static str, String)>,
    pub stdin: Option<Vec<u8>>,
    /// Match the production call's transport-duration option and default.
    pub long: bool,
}
pub fn now() -> i64 {
    0
}
pub fn reset_refs(repo: &Path) {
    with_refs(repo, |r| {
        r.clear();
        r.insert("refs/heads/main^{commit}".into(), "head".into());
    });
}
/// Every ref (and kept config value, under `config:`), as a restarted process reads them.
pub fn refs(repo: &Path) -> BTreeMap<String, String> {
    with_refs(repo, |r| r.clone())
}
pub fn extra_tracked(repo: &Path, path: &str) {
    with_refs(repo, |r| {
        r.insert("fake:tracked".into(), path.into());
    });
}
pub fn added(repo: &Path, path: &str) {
    with_refs(repo, |r| {
        r.insert("fake:added".into(), path.into());
    });
}
/// Git lost `object` (the snapshot's commit or its file's blob), as a power cut leaves an
/// object that was never flushed; `None` gives it back.
pub fn lose(repo: &Path, object: Option<&str>) {
    with_refs(repo, |r| match object {
        Some(id) => r.insert("fake:lost".into(), id.into()),
        None => r.remove("fake:lost"),
    });
}
/// A ref a power cut took.
pub fn forget_ref(repo: &Path, name: &str) {
    with_refs(repo, |r| r.remove(name));
}
fn lost(repo: &Path, object: &str) -> bool {
    with_refs(repo, |r| r.get("fake:lost").is_some_and(|l| l == object))
}
/// `args` past the settings that make Git flush refs and packs. A ref written or deleted, or
/// a pack made, without them is the bug of gap G7.
fn flushed<'a>(args: &'a [&'a str]) -> &'a [&'a str] {
    let set = [
        "-c",
        "core.fsync=committed,reference",
        "-c",
        "core.fsyncMethod=fsync",
    ];
    let rest = args.strip_prefix(&set).unwrap_or(args);
    let writes = matches!(rest, ["update-ref" | "pack-objects", ..]);
    assert_eq!(writes, rest.len() != args.len(), "{args:?}");
    rest
}
pub fn run(repo: Option<&Path>, args: &[&str]) -> Result<String, String> {
    let repo = repo.unwrap();
    let gd = repo.join(".git");
    let value = match flushed(args) {
        ["rev-parse", "--git-path", name] => gd.join(name).display().to_string(),
        ["rev-parse", "--git-common-dir"] => ".git".into(),
        ["rev-parse", "snapshot^@"] => {
            if lost(repo, "snapshot") {
                return Err("fatal: bad revision".into());
            }
            "head\ntheirs\n".into()
        }
        // Like Git: a commit that is gone is left out, saying nothing.
        ["rev-list", "--objects", "--no-walk", _, roots @ ..] => {
            assert_eq!(roots[..3], ["snapshot", "head", "theirs"]);
            assert!(matches!(roots[3..], [] | ["base"]));
            let there = roots.iter().filter(|r| !lost(repo, r));
            let commits: String = there.map(|r| format!("{r}\n")).collect();
            format!("{commits}tree \nblob file\n")
        }
        ["rev-parse", "--absolute-git-dir"] => gd.display().to_string(),
        ["rev-parse", "--show-toplevel"] => repo.display().to_string(),
        ["rev-parse", "--verify", "HEAD"] | ["rev-parse", "HEAD"] => "head".into(),
        ["rev-parse", value] if value.ends_with("^{tree}") => "tree".into(),
        ["rev-parse", "-q", "--verify", name] if *name == "MERGE_HEAD" => {
            if !gd.join(name).exists() {
                return Err("absent".into());
            }
            "theirs".into()
        }
        ["rev-parse", "-q", "--verify", name] => {
            return with_refs(repo, |r| r.get(*name).cloned().ok_or("absent".into()));
        }
        ["symbolic-ref", "-q", "--short", "HEAD"] => "main".into(),
        ["name-rev", ..] => "topic".into(),
        ["config", "--bool", ..] => "false".into(),
        ["config", "--get-regexp", _] => return Err("absent".into()),
        ["config", "--get", key] => {
            let key = format!("config:{key}");
            return with_refs(repo, |r| r.get(&key).cloned().ok_or("absent".into()));
        }
        // Kept beside the refs, so a restarted process sees what a killed child configured.
        ["config", key, value] if key.starts_with("branch.") => {
            with_refs(repo, |r| r.insert(format!("config:{key}"), value.to_string()));
            String::new()
        }
        ["config", ..] => String::new(),
        ["ls-files", "-v", "-z"] => "H file\0".into(),
        ["ls-files", "--cached", "-z"] => with_refs(repo, |r| {
            format!(
                "file\0{}",
                r.get("fake:tracked")
                    .map(|p| format!("{p}\0"))
                    .unwrap_or_default()
            )
        }),
        ["ls-files", "-u"] => {
            if std::fs::read(gd.join("index")).unwrap() == b"DIRC-original" {
                "conflict\n".into()
            } else {
                String::new()
            }
        }
        ["ls-tree", ..] => "100644 blob object\tfile\0".into(),
        ["diff-tree", rest @ ..] if rest.contains(&"--diff-filter=A") => {
            with_refs(repo, |r| r.get("fake:added").cloned().unwrap_or_default())
        }
        ["diff-tree", ..] => String::new(),
        ["diff-index", ..] | ["diff-files", ..] => String::new(),
        ["status", ..] => String::new(),
        ["update-index", ..] => String::new(),
        ["update-ref", "-d", name, ..] => {
            with_refs(repo, |r| r.remove(*name));
            String::new()
        }
        ["update-ref", name, value, ..] => {
            if lost(repo, value) {
                return Err(format!("fatal: {value}: not a valid object"));
            }
            with_refs(repo, |r| r.insert(name.to_string(), value.to_string()));
            String::new()
        }
        ["reset", "--hard", "-q", "HEAD"] => {
            std::fs::write(repo.join("file"), b"clean").unwrap();
            std::fs::write(gd.join("index"), b"clean-index").unwrap();
            std::fs::remove_file(gd.join("MERGE_HEAD")).unwrap();
            String::new()
        }
        ["read-tree", "-m", "-u", ..] => {
            std::fs::write(repo.join("file"), b"filtered").unwrap();
            std::fs::write(gd.join("index"), b"tree-index").unwrap();
            String::new()
        }
        _ => return Err(format!("Unimplemented fake Git: {args:?}")),
    };
    Ok(value)
}
pub fn run_with_index(repo: &Path, index: &str, args: &[&str]) -> Result<String, String> {
    match args {
        ["ls-files", "-u", "-z"] | ["ls-files", "--resolve-undo"] | ["add", ..] => {
            Ok(String::new())
        }
        ["ls-files", "-u"] => Ok("100644 base 1\tfile\n".into()),
        ["write-tree"] => {
            let _ = (repo, index);
            Ok("tree".into())
        }
        _ => Err(format!("fake index {args:?}")),
    }
}
pub fn run_call(repo: Option<&Path>, args: &[&str], call: Call) -> Result<Vec<u8>, String> {
    let input = String::from_utf8(call.stdin.unwrap_or_default()).unwrap();
    let mut out = String::new();
    match flushed(args) {
        ["update-index", ..] => {}
        ["pack-objects", ..] => {
            let repo = repo.unwrap();
            let needed = ["snapshot", "head", "theirs", "base", "tree ", "blob file"];
            let there = needed.iter().filter(|o| !lost(repo, o));
            let there: String = there.map(|o| format!("{o}\n")).collect();
            assert_eq!(input, there);
            if lost(repo, "blob") {
                return Err("fatal: loose object blob is corrupt".into());
            }
        }
        ["cat-file", "--batch-check"] => {
            for id in input.lines() {
                let gone = lost(repo.unwrap(), id);
                out += &format!("{id} {}\n", if gone { "missing" } else { "blob 1" });
            }
        }
        _ => return Err(format!("Unimplemented fake Git call: {args:?}")),
    }
    Ok(out.into_bytes())
}
pub fn run_env(_: Option<&Path>, _: &[&str], _: &[(&str, &str)]) -> Result<String, String> {
    Ok("snapshot".into())
}
pub fn run_bytes(_: Option<&Path>, _: &[&str]) -> Result<Vec<u8>, String> {
    Ok(b"clean".to_vec())
}
