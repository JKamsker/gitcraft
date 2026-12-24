//! The files of a commit that have a name, read from its objects and parsed.
use super::{Answer, Definition, Limits, Reference, Why, syntax};
use crate::git::investigations::Reader;
use std::{collections::HashMap, sync::Arc};
use syntax::names::Found;

/// At most so many files are parsed for one revision. A name in this many is in half of a
/// large project, whose definition should still be found.
const MAX_FILES: usize = 4000;
/// Bigger files are not parsed.
pub(super) const MAX_TEXT: usize = 1 << 20;
/// How much source is read for one revision, and in one go.
const MAX_BYTES: usize = 64 << 20;
const BATCH: usize = 8 << 20;
/// At most so many references are kept.
pub(super) const MAX_REFERENCES: usize = 2000;

type Parsed = Result<Arc<Found>, Why>;

pub(super) struct Search<'a> {
    reader: &'a Reader<'a>,
    name: &'a str,
    pub max_files: usize,
    /// By object and language: the two sides of a diff share most files.
    parsed: HashMap<(String, &'static str), Parsed>,
}

impl<'a> Search<'a> {
    pub fn new(reader: &'a Reader<'a>, name: &'a str) -> Self {
        Self {
            reader,
            name,
            max_files: MAX_FILES,
            parsed: HashMap::new(),
        }
    }

    /// When the name at `at` of the file is a variable or parameter of a function: that
    /// function's uses of it are the whole answer.
    pub fn local(
        &mut self,
        rev: &str,
        path: &str,
        at: (usize, usize),
    ) -> Result<Option<Answer>, String> {
        let files = [path.to_owned()];
        let Some((_, Ok(found))) = self.read(rev, &files, &mut 0)?.pop() else {
            return Ok(None);
        };
        if found.not_names.contains(&at) {
            return Err(crate::i18n::message(
                "symbol-nav-not-a-name",
                &[("name", self.name.to_owned().into())],
            ));
        }
        let Some(index) = found.local_at(at) else {
            return Ok(None);
        };
        let local = &found.locals[index];
        Ok(Some(Answer {
            rev: rev.to_owned(),
            local: Some(local.function.clone()),
            definitions: vec![placed(&local.definition, path)],
            references: sorted(
                found
                    .uses
                    .iter()
                    .filter(|u| u.local == Some(index))
                    .map(|u| in_file(&u.reference, path))
                    .collect(),
            ),
            limits: Limits {
                read: 1,
                in_text: local.in_text(&found.in_text),
                unseen: found.unseen,
                broken: found.broken.then(|| path.to_owned()).into_iter().collect(),
                ..Limits::default()
            },
            other: None,
        }))
    }

    /// Everything the commit `rev` has under the name, in the language of `near` (nearest
    /// files first), or in every supported one.
    pub fn side(&mut self, rev: &str, near: Option<&str>) -> Result<Answer, String> {
        let family = near.and_then(syntax::family);
        let mut limits = Limits::default();
        let mut files = Vec::new();
        for (path, lines) in self.grep(rev)? {
            match syntax::family(&path) {
                Some(f) if family.is_none_or(|family| family == f) => files.push(path),
                _ => limits.other_language.push((path, lines)),
            }
        }
        files.sort_by_cached_key(|path| nearness(near, path));
        self.absent(rev, family, &mut limits)?;
        limits
            .unread
            .sort_by_cached_key(|(path, _)| nearness(near, path));
        limits.beyond = files.len().saturating_sub(self.max_files);
        files.truncate(self.max_files);
        let mut definitions = Vec::new();
        let mut references = Vec::new();
        for (path, parsed) in self.read(rev, &files, &mut limits.beyond)? {
            let found = match parsed {
                Ok(found) => found,
                Err(why) => {
                    limits.unread.push((path, why));
                    continue;
                }
            };
            limits.read += 1;
            limits.in_text += found.in_text.len();
            limits.unseen += found.unseen;
            if found.broken {
                limits.broken.push(path.clone());
            }
            definitions.extend(found.definitions.iter().map(|d| placed(d, &path)));
            for u in &found.uses {
                if u.local.is_some() {
                    limits.shadowed += 1;
                } else if references.len() < MAX_REFERENCES {
                    references.push(in_file(&u.reference, &path));
                } else {
                    limits.cut += 1;
                }
            }
        }
        // Signatures without a body come after what has one, else the nearest file first.
        definitions.sort_by_key(|d: &Definition| d.kind == super::Kind::Declaration);
        Ok(Answer {
            rev: rev.to_owned(),
            local: None,
            definitions,
            references: sorted(references),
            limits,
            other: None,
        })
    }

    /// The files of the commit with the name as a word, and on how many lines.
    fn grep(&self, rev: &str) -> Result<Vec<(String, usize)>, String> {
        let out = self.reader.run(
            &[
                "grep",
                "--no-color",
                "--no-recurse-submodules",
                "--full-name",
                // Also files that attributes say not to diff: they may define the name.
                "--text",
                "-F",
                "-w",
                "-c",
                "-z",
                "-e",
                self.name,
                rev,
                "--",
            ],
            vec![],
            &[0, 1],
        )?;
        // `<commit>:<path>\0<lines>\n`. A path that isn't UTF-8 can't be shown or asked for.
        let mut files = Vec::new();
        let mut rest = out.as_slice();
        while let Some(end) = rest.iter().position(|b| *b == 0) {
            let path = &rest[..end];
            rest = &rest[end + 1..];
            let line = rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
            let lines = std::str::from_utf8(&rest[..line])
                .ok()
                .and_then(|n| n.parse().ok());
            rest = rest.get(line + 1..).unwrap_or_default();
            if let (Ok(path), Some(lines)) = (std::str::from_utf8(path), lines)
                && let Some(path) = path.strip_prefix(rev).and_then(|p| p.strip_prefix(':'))
            {
                files.push((path.to_owned(), lines));
            }
        }
        Ok(files)
    }

    /// In a partial clone, `git grep` leaves out the files whose objects were not fetched
    /// without naming them: whether they have the name isn't known.
    fn absent(&self, rev: &str, family: Option<&str>, limits: &mut Limits) -> Result<(), String> {
        let partial = self.reader.run(
            &[
                "config",
                "--get-regexp",
                r"^(extensions\.partialclone|remote\..*\.(promisor|partialclonefilter))$",
            ],
            vec![],
            &[0, 1],
        )?;
        if partial.is_empty() {
            return Ok(());
        }
        // `<mode> <type> <object>\t<path>\0`
        let tree = self
            .reader
            .run(&["ls-tree", "-r", "-z", "--full-tree", rev], vec![], &[0])?;
        let tree = String::from_utf8_lossy(&tree);
        let files: Vec<(&str, &str)> = tree
            .split('\0')
            .filter_map(|entry| entry.split_once('\t'))
            .filter(|(_, path)| {
                syntax::family(path).is_some_and(|f| family.is_none_or(|family| family == f))
            })
            .filter_map(|(entry, path)| Some((entry.split(' ').nth(2)?, path)))
            .collect();
        let input: String = files.iter().map(|(id, _)| format!("{id}\n")).collect();
        let checked = self.reader.run(
            &["cat-file", "--batch-check=%(objecttype)"],
            input.into_bytes(),
            &[0],
        )?;
        let checked = String::from_utf8_lossy(&checked);
        for ((_, path), line) in files.iter().zip(checked.lines()) {
            if line.ends_with(" missing") {
                limits.unread.push(((*path).to_owned(), Why::Missing));
            }
        }
        Ok(())
    }

    /// The files at `rev`, parsed. Those past the bytes read for a revision are counted in
    /// `beyond` instead.
    fn read(
        &mut self,
        rev: &str,
        files: &[String],
        beyond: &mut usize,
    ) -> Result<Vec<(String, Parsed)>, String> {
        let mut out = Vec::new();
        // Asked for by line, so a path with a line break can't be.
        let (asked, odd): (Vec<_>, Vec<_>) = files.iter().partition(|p| !p.contains('\n'));
        out.extend(odd.into_iter().map(|p| (p.clone(), Err(Why::Missing))));
        let input: String = asked.iter().map(|p| format!("{rev}:{p}\n")).collect();
        let sizes = self.reader.run(
            &[
                "cat-file",
                "--batch-check=%(objectname) %(objecttype) %(objectsize)",
            ],
            input.into_bytes(),
            &[0],
        )?;
        let sizes = String::from_utf8_lossy(&sizes);
        let mut wanted = Vec::new();
        let mut total = 0;
        for (path, line) in asked.into_iter().zip(sizes.lines()) {
            let fields: Vec<&str> = line.split(' ').collect();
            let [id, "blob", size] = fields.as_slice() else {
                out.push((path.clone(), Err(Why::Missing)));
                continue;
            };
            let size: usize = size.parse().unwrap_or(usize::MAX);
            if size > MAX_TEXT {
                out.push((path.clone(), Err(Why::TooBig)));
                continue;
            }
            total += size;
            if total > MAX_BYTES {
                *beyond += 1;
                continue;
            }
            wanted.push((path.clone(), (*id).to_owned(), size));
        }
        let mut at = 0;
        while at < wanted.len() {
            let mut bytes = 0;
            let batch = wanted[at..]
                .iter()
                .take_while(|(_, _, size)| {
                    bytes += size;
                    bytes <= BATCH.max(*size)
                })
                .count()
                .max(1);
            self.parse(&wanted[at..at + batch])?;
            at += batch;
        }
        for (path, id, _) in wanted {
            let family = syntax::language_name(&path);
            let parsed = self.parsed.get(&(id, family)).cloned();
            out.push((path, parsed.unwrap_or(Err(Why::Missing))));
        }
        // As asked: the nearest first.
        let order: HashMap<&str, usize> = files
            .iter()
            .enumerate()
            .map(|(i, p)| (p.as_str(), i))
            .collect();
        out.sort_by_key(|(path, _)| order.get(path.as_str()).copied());
        Ok(out)
    }

    /// Reads and parses the objects not parsed yet.
    fn parse(&mut self, files: &[(String, String, usize)]) -> Result<(), String> {
        let new: Vec<_> = files
            .iter()
            .filter(|(path, id, _)| {
                !self
                    .parsed
                    .contains_key(&(id.clone(), syntax::language_name(path)))
            })
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        let input: String = new.iter().map(|(_, id, _)| format!("{id}\n")).collect();
        let out = self
            .reader
            .run(&["cat-file", "--batch"], input.into_bytes(), &[0])?;
        let mut rest = out.as_slice();
        for (path, id, _) in new {
            let (text, after) = object(rest);
            rest = after;
            let parsed = match text.map(std::str::from_utf8) {
                None => Err(Why::Missing),
                Some(Err(_)) => Err(Why::NotText),
                Some(Ok(text)) => {
                    syntax::names::scan(path, text, self.name, &|| self.reader.active())
                        .map(Arc::new)
                        .ok_or(Why::Parse)
                }
            };
            if !self.reader.active() {
                return Err(crate::i18n::text("symbol-nav-stopped").into());
            }
            self.parsed
                .insert((id.clone(), syntax::language_name(path)), parsed);
        }
        Ok(())
    }
}

/// Sorts the files nearest to `near` first.
fn nearness(near: Option<&str>, path: &str) -> (std::cmp::Reverse<usize>, String) {
    let shared = near.map_or(0, |near| {
        near.split('/')
            .zip(path.split('/'))
            .take_while(|(a, b)| a == b)
            .count()
    });
    (std::cmp::Reverse(shared), path.to_owned())
}

/// The next object of `cat-file --batch` (`<id> blob <size>\n<text>\n`), and what follows it.
fn object(out: &[u8]) -> (Option<&[u8]>, &[u8]) {
    let Some(end) = out.iter().position(|b| *b == b'\n') else {
        return (None, &[]);
    };
    let (header, rest) = (&out[..end], &out[end + 1..]);
    let size = std::str::from_utf8(header)
        .ok()
        .and_then(|h| h.split_once(" blob "))
        .and_then(|(_, size)| size.parse::<usize>().ok());
    match size {
        Some(size) if size < rest.len() => (Some(&rest[..size]), &rest[size + 1..]),
        _ => (None, rest),
    }
}

fn placed(definition: &Definition, path: &str) -> Definition {
    Definition {
        path: path.to_owned(),
        ..definition.clone()
    }
}

fn in_file(reference: &Reference, path: &str) -> Reference {
    Reference {
        path: path.to_owned(),
        ..reference.clone()
    }
}

/// Calls, imports, then other uses; each as found: the nearest file first, by line.
fn sorted(mut references: Vec<Reference>) -> Vec<Reference> {
    references.sort_by_key(|r| r.kind);
    references
}
