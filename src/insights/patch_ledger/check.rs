//! What Git says of the ledger's patches now. Reads only: neither the ledger nor a branch is
//! changed by it.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::signs::{self, Sign};
use super::store::{Entry, Ledger, Status};
use crate::git;
use crate::git::simulate::{self, Features, Outcome};
use crate::insights::cherry_plan::Brief;
use crate::insights::{Provenance, same_patch};

/// Patches checked at once.
const WORKERS: usize = 4;
/// So many commits not written down are listed.
const MAX_UNRECORDED: usize = 300;
/// With more patches before it than this, a conflicting one isn't tried after them.
const MAX_BEFORE: usize = 60;
/// The upstream commits said to have changed a conflicting file.
const MAX_TOUCHING: &str = "-n3";

/// Where upstream's branch usually is, when nobody said.
const GUESSES: [&str; 5] = [
    "refs/remotes/upstream/HEAD",
    "refs/remotes/upstream/main",
    "refs/remotes/upstream/master",
    "refs/remotes/upstream/develop",
    "refs/remotes/upstream/dev",
];

/// Whether the fork's branch has the patch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Its commit isn't in the repository (any more).
    Missing,
    /// The branch has the commit.
    On,
    /// The branch has the same change as this commit (it was rebased, amended in its message…).
    Rewritten(Brief),
    /// The branch has neither; `alike`: a commit of the fork's with the same title.
    Off { alike: Option<Brief> },
}

/// A file a patch conflicts in, and the latest upstream commits that changed it since the patch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    pub kinds: Vec<String>,
    pub changed_by: Vec<Brief>,
}

/// Whether the patch applies on upstream, by a simulated cherry-pick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Applying {
    Clean,
    /// Only after the fork's patches that come before it.
    AfterEarlier,
    Conflicts(Vec<Conflict>),
    /// It couldn't be told, and why.
    Unsure(String),
}

/// What was found of a patch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked {
    /// The entry's id.
    pub id: u64,
    /// Its commit, when it is there.
    pub commit: Option<Brief>,
    pub standing: Standing,
    /// Why upstream may have it, if anything says so.
    pub signs: Vec<Sign>,
    /// `None`: not compared (no upstream, no commit, or upstream has the commit).
    pub applying: Option<Applying>,
    /// Why part of it couldn't be read.
    pub error: Option<String>,
}

/// What the user may want to look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flag {
    /// Upstream may have it: it may be obsolete.
    PossiblyUpstreamed,
    /// It doesn't apply on upstream as it is now.
    Conflicts,
    /// The fork's branch doesn't have it, though the ledger says that it is carried.
    NotOnBranch,
    /// The fork's branch has it still, though the ledger says that it is done with.
    StillOnBranch,
}

impl Checked {
    /// What stands out, given where the user says that the patch stands.
    pub fn flags(&self, status: Status) -> Vec<Flag> {
        let there = matches!(self.standing, Standing::On | Standing::Rewritten(_));
        let upstreamed = self.signs.contains(&Sign::Contains);
        let mut flags = Vec::new();
        if status.open() {
            if !self.signs.is_empty() {
                flags.push(Flag::PossiblyUpstreamed);
            }
            if matches!(self.applying, Some(Applying::Conflicts(_))) {
                flags.push(Flag::Conflicts);
            }
            if !there {
                flags.push(Flag::NotOnBranch);
            }
        } else if there && !upstreamed {
            flags.push(Flag::StillOnBranch);
        }
        flags
    }
}

/// Upstream's branch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Upstream {
    /// None is set, and none is where it usually is.
    Unset,
    /// The one set isn't there.
    Gone(String),
    At {
        name: String,
        tip: String,
        /// Not set by the user.
        guessed: bool,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    /// In the ledger's order.
    pub entries: Vec<Checked>,
    pub upstream: Upstream,
    /// The fork's branch, and where it was.
    pub branch: (String, String),
    /// The fork's own commits that the ledger doesn't have, newest first.
    pub unrecorded: Vec<Brief>,
    pub provenance: Provenance,
}

/// `refs/remotes/upstream/main` as people name it.
pub fn short_ref(name: &str) -> &str {
    git::short_ref(name)
}

fn upstream(repo: &Path, ledger: &Ledger) -> Upstream {
    let at = |name: &str, guessed| {
        git::resolve(repo, name).ok().map(|tip| Upstream::At {
            name: name.to_owned(),
            tip,
            guessed,
        })
    };
    match &ledger.upstream {
        Some(name) => at(name, false).unwrap_or_else(|| Upstream::Gone(name.clone())),
        None => GUESSES
            .iter()
            .find_map(|name| at(name, true))
            .unwrap_or(Upstream::Unset),
    }
}

/// What the patches are compared with.
struct Against<'a> {
    repo: &'a Path,
    branch: &'a str,
    upstream: Option<&'a str>,
    features: Result<Features, String>,
    /// The fork's own commits, by hash: how many come before each.
    own: HashMap<String, usize>,
    /// The ledger's commits on the fork's branch, in the branch's order.
    carried: Vec<(usize, String)>,
}

/// Checks every patch of `ledger`.
pub fn check(repo: &Path, ledger: &Ledger) -> Result<Report, String> {
    let branch = ledger.branch.clone().unwrap_or_else(|| "HEAD".to_owned());
    let branch_tip = git::resolve(repo, &branch)?;
    let upstream = upstream(repo, ledger);
    let mut provenance = Provenance::new(
        "git cherry, git merge-tree, git log",
        crate::i18n::text("patch-ledger-scope"),
    )
    .tip(short_ref(&branch), &branch_tip);
    let upstream_tip = match &upstream {
        Upstream::At { name, tip, .. } => {
            provenance = provenance.tip(short_ref(name), tip);
            Some(tip.as_str())
        }
        _ => None,
    };
    let mut own_commits = match upstream_tip {
        Some(tip) => own(repo, tip, &branch_tip)?,
        None => Vec::new(),
    };
    let own: HashMap<String, usize> = own_commits
        .iter()
        .rev()
        .enumerate()
        .map(|(i, (_, c))| (c.hash.clone(), i))
        .collect();
    let mut carried: Vec<(usize, String)> = ledger
        .entries
        .iter()
        .filter_map(|e| Some((*own.get(&e.commit)?, e.commit.clone())))
        .collect();
    carried.sort();
    carried.dedup();
    let against = Against {
        repo,
        branch: &branch_tip,
        upstream: upstream_tip,
        features: simulate::features(repo),
        own,
        carried,
    };
    let entries = check_all(&ledger.entries, &against);
    let known: BTreeSet<&str> = ledger
        .entries
        .iter()
        .map(|e| e.commit.as_str())
        .chain(entries.iter().filter_map(|c| match &c.standing {
            Standing::Rewritten(now) => Some(now.hash.as_str()),
            _ => None,
        }))
        .collect();
    // Those upstream has as well are no deviation.
    own_commits.retain(|(mark, c)| *mark != '=' && !known.contains(c.hash.as_str()));
    let mut unrecorded: Vec<Brief> = own_commits.into_iter().map(|(_, c)| c).collect();
    if unrecorded.len() > MAX_UNRECORDED {
        provenance = provenance.partial(crate::i18n::message(
            "patch-ledger-gap-unrecorded",
            &[("count", unrecorded.len().into())],
        ));
        unrecorded.truncate(MAX_UNRECORDED);
    }
    Ok(Report {
        entries,
        upstream,
        branch: (branch, branch_tip),
        unrecorded,
        provenance,
    })
}

/// The commits of `branch` that `upstream` doesn't have, newest first, without merges: `=` marks
/// one whose change upstream has.
fn own(repo: &Path, upstream: &str, branch: &str) -> Result<Vec<(char, Brief)>, String> {
    let sides = format!("{upstream}...{branch}");
    let out = git::run(
        Some(repo),
        &[
            "log",
            "--no-show-signature",
            "--encoding=UTF-8",
            "--topo-order",
            "--cherry-mark",
            "--right-only",
            "--no-merges",
            "-z",
            "--format=%m%x1f%H%x1f%an%x1f%ct%x1f%s",
            &sides,
            "--",
        ],
    )?;
    Ok(out
        .split('\0')
        .filter_map(|record| {
            let mut fields = record.trim_matches('\n').splitn(5, '\x1f');
            let mark = fields.next()?.chars().next()?;
            let commit = Brief {
                hash: fields.next()?.to_owned(),
                author: fields.next()?.to_owned(),
                time: fields.next()?.parse().unwrap_or(0),
                summary: fields.next()?.to_owned(),
            };
            Some((mark, commit))
        })
        .collect())
}

/// Every entry checked, a few at a time, in the ledger's order.
fn check_all(entries: &[Entry], against: &Against) -> Vec<Checked> {
    let next = AtomicUsize::new(0);
    let work = || {
        // Said for each thread: nothing a partial clone lacks is fetched.
        git::offline(|| {
            let mut done = Vec::new();
            while let Some(entry) = entries.get(next.fetch_add(1, Ordering::Relaxed)) {
                done.push(check_one(entry, against));
            }
            done
        })
    };
    let mut done: HashMap<u64, Checked> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS.min(entries.len()))
            .map(|_| scope.spawn(work))
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap_or_default())
            .map(|c| (c.id, c))
            .collect()
    });
    let missing = |entry: &Entry| Checked {
        id: entry.id,
        commit: None,
        standing: Standing::Missing,
        signs: Vec::new(),
        applying: None,
        error: Some(crate::i18n::text("patch-ledger-error-check").to_owned()),
    };
    entries
        .iter()
        .map(|e| done.remove(&e.id).unwrap_or_else(|| missing(e)))
        .collect()
}

fn check_one(entry: &Entry, against: &Against) -> Checked {
    let mut found = Checked {
        id: entry.id,
        commit: None,
        standing: Standing::Missing,
        signs: Vec::new(),
        applying: None,
        error: None,
    };
    let Ok(patch) = git::resolve(against.repo, &entry.commit)
        .and_then(|hash| signs::brief(against.repo, &hash))
    else {
        return found;
    };
    if let Err(e) = examine(entry, &patch, against, &mut found) {
        found.error = Some(e);
    }
    found.commit = Some(patch);
    found
}

fn examine(
    entry: &Entry,
    patch: &Brief,
    against: &Against,
    found: &mut Checked,
) -> Result<(), String> {
    found.standing = standing(patch, against)?;
    let Some(upstream) = against.upstream else {
        return Ok(());
    };
    found.signs = signs::of(against.repo, entry, patch, upstream)?;
    if found.signs == [Sign::Contains] {
        return Ok(());
    }
    let features = match &against.features {
        Ok(features) => *features,
        Err(e) => {
            found.applying = Some(Applying::Unsure(e.clone()));
            return Ok(());
        }
    };
    let alone = simulate::cherry_pick(against.repo, features, upstream, &[&patch.hash]);
    found.applying = match alone.map(|p| p.outcome) {
        Err(e) | Ok(Outcome::Unsure(e)) => Some(Applying::Unsure(e)),
        Ok(Outcome::Clean { changes: true }) => Some(Applying::Clean),
        Ok(Outcome::Clean { changes: false }) => {
            found.signs.push(Sign::NothingLeft);
            None
        }
        Ok(Outcome::Conflicts { .. }) if applies_after(patch, against, features, upstream) => {
            Some(Applying::AfterEarlier)
        }
        Ok(Outcome::Conflicts { files, .. }) => {
            let range = format!("{}..{upstream}", patch.hash);
            let files = files.into_iter().map(|file| {
                let args = ["--no-merges", MAX_TOUCHING, &range, "--", &file.path];
                let changed_by = signs::log(against.repo, &args)?;
                Ok(Conflict {
                    path: file.path,
                    kinds: file.kinds,
                    changed_by: changed_by.into_iter().map(|(c, _)| c).collect(),
                })
            });
            Some(Applying::Conflicts(files.collect::<Result<_, String>>()?))
        }
    };
    Ok(())
}

/// Whether `patch` applies on upstream once the ledger's patches before it on the fork's branch
/// are there.
fn applies_after(patch: &Brief, against: &Against, features: Features, upstream: &str) -> bool {
    let Some(at) = against.own.get(&patch.hash) else {
        return false;
    };
    let mut picks: Vec<&str> = against
        .carried
        .iter()
        .take_while(|(i, _)| i < at)
        .map(|(_, hash)| hash.as_str())
        .collect();
    if picks.is_empty() || picks.len() > MAX_BEFORE {
        return false;
    }
    picks.push(&patch.hash);
    simulate::cherry_pick(against.repo, features, upstream, &picks)
        .is_ok_and(|p| matches!(p.outcome, Outcome::Clean { .. }))
}

fn standing(patch: &Brief, against: &Against) -> Result<Standing, String> {
    let (repo, branch) = (against.repo, against.branch);
    if git::is_ancestor(repo, &patch.hash, branch) {
        return Ok(Standing::On);
    }
    // One upstream made as well is upstream's, not the fork's rewritten.
    let of_upstream = |hash: &str| {
        against
            .upstream
            .is_some_and(|tip| git::is_ancestor(repo, hash, tip))
    };
    for same in same_patch::find(repo, &patch.hash, branch)? {
        if !of_upstream(&same) {
            return Ok(Standing::Rewritten(signs::brief(repo, &same)?));
        }
    }
    let grep = format!("--grep={}", patch.summary);
    let range = format!("{}..{branch}", patch.hash);
    let alike = signs::log(repo, &["--fixed-strings", "-n50", &grep, &range, "--"])?
        .into_iter()
        .map(|(c, _)| c)
        .find(|c| !c.summary.is_empty() && c.summary == patch.summary && !of_upstream(&c.hash));
    Ok(Standing::Off { alike })
}
