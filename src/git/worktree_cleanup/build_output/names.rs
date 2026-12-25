//! Which names in a `target` folder are Cargo's own. Cargo ends the name of what it builds
//! with a 16-digit hash (`serde-0f3a…`, `libserde-0f3a….rlib`), and rustc the folders of
//! incremental builds with one of its own; nobody names a file of theirs that way.

/// The folders of a profile (`target/debug`) that hold what Cargo builds.
pub(super) const FOLDERS: [&str; 5] = ["deps", "build", "incremental", ".fingerprint", "examples"];

/// The files Cargo locks while it builds in a profile, by version.
pub(super) const LOCKS: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];

/// Whether `name`, in the profile's `folder`, is an entry Cargo made.
pub(super) fn made_by_cargo(folder: &str, name: &str, is_dir: bool) -> bool {
    match folder {
        "deps" | "examples" => hashed(name),
        "build" | ".fingerprint" => is_dir && hashed(name),
        "incremental" => is_dir && incremental(name),
        _ => false,
    }
}

/// `name-<16 hex digits>`, alone or followed by an extension.
fn hashed(name: &str) -> bool {
    name.match_indices('-').any(|(at, _)| {
        let rest = &name.as_bytes()[at + 1..];
        let hex = |b: &u8| b.is_ascii_digit() || matches!(b, b'a'..=b'f');
        at > 0
            && rest.len() >= 16
            && rest[..16].iter().all(hex)
            && rest.get(16).is_none_or(|b| *b == b'.')
    })
}

/// `crate_name-<base 36 hash>`.
fn incremental(name: &str) -> bool {
    name.rsplit_once('-').is_some_and(|(krate, hash)| {
        !krate.is_empty()
            && (10..=32).contains(&hash.len())
            && hash
                .bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
    })
}

#[cfg(test)]
mod tests {
    use super::made_by_cargo;

    #[test]
    fn only_names_with_cargos_hash_are_its_own() {
        for (folder, name, is_dir) in [
            ("deps", "app-0123456789abcdef", false),
            ("deps", "libserde_json-0123456789abcdef.rlib", false),
            ("deps", "app-0123456789abcdef.app.1a2b-cgu.0.rcgu.o", false),
            ("examples", "demo-0123456789abcdef.d", false),
            ("build", "naga-types-0123456789abcdef", true),
            (".fingerprint", "app-0123456789abcdef", true),
            ("incremental", "app-1vyq0xk2ab3cd", true),
        ] {
            assert!(made_by_cargo(folder, name, is_dir), "{folder}/{name}");
        }
        for (folder, name, is_dir) in [
            ("deps", "notes.txt", false),
            ("deps", ".env", false),
            ("deps", "app", false),
            ("deps", "-0123456789abcdef", false),
            ("deps", "app-0123456789ABCDEF", false),
            ("deps", "app-0123456789abcdef-mine.txt", false),
            ("deps", "app-0123456789abcde", false),
            ("examples", "demo.sqlite", false),
            ("build", "app-0123456789abcdef", false),
            ("build", "my scripts", true),
            ("incremental", "my-notes", true),
            ("incremental", "app-1vyq0xk2ab3cd", false),
            ("doc", "app-0123456789abcdef", true),
        ] {
            assert!(!made_by_cargo(folder, name, is_dir), "{folder}/{name}");
        }
    }
}
