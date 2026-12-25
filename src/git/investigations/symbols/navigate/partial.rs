//! The files of a commit with a name, in a partial clone that lacks some of them. `git grep`
//! fails there; here the missing files are named, and the others are searched.
use super::search::{BATCH, nearness, object, shown};
use super::{Limits, Reader, Why, syntax, words};

/// At most so much source is searched.
const MAX_SEARCHED: usize = 256 << 20;

/// The files of a commit in the supported languages, by whether they are in this clone.
pub(super) struct Tree {
    missing: Vec<String>,
    /// Object, size and path.
    present: Vec<(String, usize, String)>,
    /// The paths that aren't UTF-8, as they are shown.
    pub odd: Vec<String>,
}

/// `None` when nothing is missing, as in any clone that isn't partial.
pub(super) fn fetched(reader: &Reader, rev: &str) -> Result<Option<Tree>, String> {
    let promised = reader.run(
        &[
            "config",
            "--get-regexp",
            r"^(extensions\.partialclone|remote\..*\.(promisor|partialclonefilter))$",
        ],
        vec![],
        &[0, 1],
    )?;
    if promised.is_empty() {
        return Ok(None);
    }
    // Every file: `git grep` fails for any that is missing.
    // `<mode> <type> <object>\t<path>\0`
    let tree = reader
        .run(&["ls-tree", "-r", "-z", "--full-tree", rev], vec![], &[0])
        // The trees may be missing too (`--filter=tree:0`).
        .map_err(|error| match reader.active() {
            true => crate::i18n::message(
                "symbol-nav-no-tree",
                &[("rev", rev.get(..8).unwrap_or(rev).to_owned().into())],
            ),
            false => error,
        })?;
    let mut odd = Vec::new();
    let files: Vec<(&str, String)> = tree
        .split(|b| *b == 0)
        .filter_map(|entry| {
            let tab = entry.iter().position(|b| *b == b'\t')?;
            let mut fields = std::str::from_utf8(&entry[..tab]).ok()?.split(' ');
            // No submodule or symbolic link, which `git grep` leaves out too.
            let file = fields.next()?.starts_with("100");
            let path = shown(&entry[tab + 1..], &mut odd);
            fields.nth(1).filter(|_| file).map(|id| (id, path))
        })
        .collect();
    let input: String = files.iter().map(|(id, _)| format!("{id}\n")).collect();
    let sizes = reader.run(
        &["cat-file", "--batch-check=%(objectsize)"],
        input.into_bytes(),
        &[0],
    )?;
    let sizes = String::from_utf8_lossy(&sizes);
    let sizes = sizes.lines().map(|line| line.parse::<usize>().ok());
    let mut complete = true;
    let mut tree = Tree {
        missing: Vec::new(),
        present: Vec::new(),
        odd,
    };
    for ((id, path), size) in files.into_iter().zip(sizes) {
        complete &= size.is_some();
        match size {
            _ if syntax::family(&path).is_none() => {}
            Some(size) => tree.present.push((id.to_owned(), size, path)),
            None => tree.missing.push(path),
        }
    }
    Ok((!complete).then_some(tree))
}

impl Tree {
    /// The files of `family` with `name` as a word, and on how many lines; the nearest to `near`
    /// are searched first. Whether a missing one has it isn't known: they are in the `limits`.
    pub fn named(
        self,
        reader: &Reader,
        name: &str,
        (family, near): (Option<&str>, Option<&str>),
        limits: &mut Limits,
    ) -> Result<Vec<(String, usize)>, String> {
        let wanted = |path: &str| family.is_none_or(|f| syntax::family(path) == Some(f));
        let missing = self.missing.into_iter().filter(|path| wanted(path));
        limits
            .unread
            .extend(missing.map(|path| (path, Why::Missing)));
        let mut named = Vec::new();
        let mut searched = 0;
        let mut present = self.present;
        present.retain(|(_, _, path)| wanted(path));
        present.sort_by_cached_key(|(_, _, path)| nearness(near, path));
        let mut rest = present.as_slice();
        while let Some((_, first, path)) = rest.first() {
            if *first > BATCH {
                limits.unread.push((path.clone(), Why::TooBig));
                rest = &rest[1..];
                continue;
            }
            let mut bytes = 0;
            let count = rest
                .iter()
                .take_while(|(_, size, _)| {
                    bytes += size;
                    bytes <= BATCH
                })
                .count();
            let (batch, after) = rest.split_at(count);
            rest = after;
            searched += batch.iter().map(|(_, size, _)| size).sum::<usize>();
            if searched > MAX_SEARCHED {
                limits.beyond += batch.len();
                continue;
            }
            search(reader, batch, name, &mut named)?;
        }
        Ok(named)
    }
}

fn search(
    reader: &Reader,
    batch: &[(String, usize, String)],
    name: &str,
    named: &mut Vec<(String, usize)>,
) -> Result<(), String> {
    let input: String = batch.iter().map(|(id, _, _)| format!("{id}\n")).collect();
    let out = reader.run(&["cat-file", "--batch"], input.into_bytes(), &[0])?;
    let mut out = out.as_slice();
    for (_, _, path) in batch {
        let (text, after) = object(out);
        out = after;
        let text = String::from_utf8_lossy(text.unwrap_or_default());
        let has = |line: &&str| {
            line.contains(name) && words(Some(path), line).iter().any(|(_, w)| *w == name)
        };
        let lines = text.lines().filter(has).count();
        if lines > 0 {
            named.push((path.clone(), lines));
        }
    }
    Ok(())
}
