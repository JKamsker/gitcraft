//! What Git says of the ledger's patches now. Reads only: neither the ledger nor a branch is
//! changed by it.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::signs::{self, Sign};
use super::standing::{Located, Standing, locate};
use super::store::{Entry, Ledger, Status};
use crate::git;
use crate::git::simulate::{self, Features, Outcome};
use crate::insights::cherry_plan::Brief;
use crate::insights::{Provenance, commits};

/// Patches checked at once.
const WORKERS: usize = 4;
/// So many commits not written down are listed.
const MAX_UNRECORDED: usize = 300;
/// With more patches before it than this, a conflicting one isn't tried after them.
const MAX_BEFORE: usize = 60;
/// So many of those before it are left out for conflicting themselves.
const MAX_DROPPED: usize = 10;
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
    /// The entry's id, and the commit it named.
    pub id: u64,
    pub named: String,
    /// Its commit, when it is there.
    pub commit: Option<Brief>,
    pub standing: Standing,
    /// The commit on the fork's branch whose message says that it reverts the patch.
    pub reverted: Option<Brief>,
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
    /// The fork's branch has its commit, and one that reverts it.
    PossiblyReverted,
    /// The fork's branch has it still, though the ledger says that it is done with.
    StillOnBranch,
}

impl Checked {
    /// What stands out, given where the user says that the patch stands.
    pub fn flags(&self, status: Status) -> Vec<Flag> {
        let there = matches!(self.standing, Standing::On | Standing::Rewritten(_));
        let back = |hash: &str| {
            let is = |s: &Sign| matches!(s, Sign::TakenBack { of, .. } if of == hash);
            self.signs.iter().any(is)
        };
        // Taken back and made again there, nothing is left of it to pick.
        let nothing_left = self.signs.contains(&Sign::NothingLeft);
        let contains = self.signs.contains(&Sign::Contains) && (nothing_left || !back(&self.named));
        let named = |s: &Sign| match s {
            Sign::TakenBack { .. } => false,
            sign => sign.commit().is_some_and(|c| !back(&c.hash)),
        };
        let upstreamed = nothing_left || contains || self.signs.iter().any(named);
        let mut flags = Vec::new();
        if status.open() {
            if upstreamed {
                flags.push(Flag::PossiblyUpstreamed);
            }
            if matches!(self.applying, Some(Applying::Conflicts(_))) {
                flags.push(Flag::Conflicts);
            }
            if !there {
                flags.push(Flag::NotOnBranch);
            }
            if self.reverted.is_some() {
                flags.push(Flag::PossiblyReverted);
            }
        } else if there && !contains && self.reverted.is_none() {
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
        let tip = git::resolve(repo, name).ok()?;
        // `upstream/HEAD` is said as the branch it stands for.
        let branch = git::run(Some(repo), &["symbolic-ref", "-q", "--", name]);
        let branch = branch.ok().map(|b| b.trim().to_owned());
        Some(Upstream::At {
            name: branch.unwrap_or_else(|| name.to_owned()),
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
    upstream: Option<&'a str>,
    /// Where the fork's branch is.
    branch: &'a str,
    features: Result<Features, String>,
    /// The fork's own commits, by hash: how many come before each.
    own: HashMap<String, usize>,
    /// The ledger's commits on the fork's branch, in the branch's order.
    carried: Vec<(usize, String)>,
    /// How many conflicting ones have too many patches before them to be tried after them.
    untried: AtomicUsize,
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
    let located = each(&ledger.entries, |entry| {
        locate(repo, &entry.commit, &branch_tip, upstream_tip)
    });
    let located: Vec<Located> = located
        .into_iter()
        .map(|found| {
            found.unwrap_or_else(|| Located {
                error: Some(broken_off()),
                ..Located::default()
            })
        })
        .collect();
    let on_branch = located.iter().filter_map(Located::on_branch);
    let mut carried: Vec<(usize, String)> = on_branch
        .filter_map(|hash| Some((*own.get(hash)?, hash.to_owned())))
        .collect();
    carried.sort();
    carried.dedup();
    let against = Against {
        repo,
        upstream: upstream_tip,
        branch: &branch_tip,
        features: simulate::features(repo),
        own,
        carried,
        untried: AtomicUsize::new(0),
    };
    let entries = check_all(&ledger.entries, &located, &against);
    let mut gaps = Vec::new();
    if commits::is_shallow(repo)? {
        gaps.push(crate::i18n::text("patch-ledger-gap-shallow").to_owned());
    }
    let untried = against.untried.load(Ordering::Relaxed);
    if untried > 0 {
        let args = [("count", untried.into()), ("before", MAX_BEFORE.into())];
        gaps.push(crate::i18n::message("patch-ledger-gap-untried", &args));
    }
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
        gaps.push(crate::i18n::message(
            "patch-ledger-gap-unrecorded",
            &[("count", unrecorded.len().into())],
        ));
        unrecorded.truncate(MAX_UNRECORDED);
    }
    if !gaps.is_empty() {
        provenance = provenance.partial(gaps.join("\n"));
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
    let args = [
        "--topo-order",
        "--cherry-mark",
        "--right-only",
        "--no-merges",
        &sides,
        "--",
    ];
    commits::marked(repo, &args)
}

/// What `work` gives for each of `items`, a few at a time, in their order; `None` where it
/// broke off.
fn each<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<Option<R>> {
    let next = AtomicUsize::new(0);
    let run = || {
        // Said for each thread: nothing a partial clone lacks is fetched.
        git::offline(|| {
            let mut done = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else {
                    return done;
                };
                done.push((i, work(item)));
            }
        })
    };
    let mut done: HashMap<usize, R> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..WORKERS.min(items.len()))
            .map(|_| scope.spawn(run))
            .collect();
        let done = workers.into_iter().map(|w| w.join().unwrap_or_default());
        done.flatten().collect()
    });
    (0..items.len()).map(|i| done.remove(&i)).collect()
}

fn broken_off() -> String {
    crate::i18n::text("patch-ledger-error-check").to_owned()
}

fn check_all(entries: &[Entry], located: &[Located], against: &Against) -> Vec<Checked> {
    let both: Vec<(&Entry, &Located)> = entries.iter().zip(located).collect();
    let checked = each(&both, |(entry, located)| check_one(entry, located, against));
    checked
        .into_iter()
        .zip(both)
        .map(|(checked, (entry, located))| {
            checked.unwrap_or_else(|| Checked {
                error: Some(broken_off()),
                ..unchecked(entry, located)
            })
        })
        .collect()
}

fn unchecked(entry: &Entry, located: &Located) -> Checked {
    Checked {
        id: entry.id,
        named: entry.commit.clone(),
        commit: located.patch.clone(),
        standing: located.standing.clone(),
        reverted: located.reverted.clone(),
        signs: Vec::new(),
        applying: None,
        error: located.error.clone(),
    }
}

fn check_one(entry: &Entry, located: &Located, against: &Against) -> Checked {
    let mut found = unchecked(entry, located);
    // Picked again since it was reverted, nothing of it is missing there.
    if let (Some(_), Some(hash), Ok(features)) =
        (&found.reverted, located.on_branch(), &against.features)
        && let Ok(again) = simulate::cherry_pick(against.repo, *features, against.branch, &[hash])
        && again.outcome == (Outcome::Clean { changes: false })
    {
        found.reverted = None;
    }
    if let Some(patch) = &located.patch
        && let Err(e) = examine(entry, patch, located, against, &mut found)
    {
        found.error = Some(e);
    }
    found
}

/// Whether upstream has `patch`, and whether it applies there: as it is on the fork's branch
/// now, if it is there.
fn examine(
    entry: &Entry,
    patch: &Brief,
    located: &Located,
    against: &Against,
    found: &mut Checked,
) -> Result<(), String> {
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
    let hash = located.on_branch().unwrap_or(&patch.hash);
    let alone = simulate::cherry_pick(against.repo, features, upstream, &[hash]);
    found.applying = match alone.map(|p| p.outcome) {
        Err(e) | Ok(Outcome::Unsure(e)) => Some(Applying::Unsure(e)),
        Ok(Outcome::Clean { changes: true }) => Some(Applying::Clean),
        Ok(Outcome::Clean { changes: false }) => {
            found.signs.push(Sign::NothingLeft);
            None
        }
        Ok(Outcome::Conflicts { .. }) if applies_after(hash, against, features, upstream) => {
            Some(Applying::AfterEarlier)
        }
        Ok(Outcome::Conflicts { files, .. }) => {
            let range = format!("{hash}..{upstream}");
            let files = files.into_iter().map(|file| {
                let args = ["--no-merges", MAX_TOUCHING, &range, "--", &file.path];
                let changed_by = commits::log(against.repo, &args)?;
                Ok(Conflict {
                    path: file.path,
                    kinds: file.kinds,
                    changed_by,
                })
            });
            Some(Applying::Conflicts(files.collect::<Result<_, String>>()?))
        }
    };
    Ok(())
}

/// Whether the commit `hash` applies on upstream once the ledger's patches before it on the fork's branch
/// are there.
fn applies_after(hash: &str, against: &Against, features: Features, upstream: &str) -> bool {
    let Some(at) = against.own.get(hash) else {
        return false;
    };
    let mut picks: Vec<&str> = against
        .carried
        .iter()
        .take_while(|(i, _)| i < at)
        .map(|(_, hash)| hash.as_str())
        .collect();
    if picks.len() > MAX_BEFORE {
        against.untried.fetch_add(1, Ordering::Relaxed);
        return false;
    }
    if picks.is_empty() {
        return false;
    }
    picks.push(hash);
    for _ in 0..=MAX_DROPPED {
        let tried = simulate::cherry_pick(against.repo, features, upstream, &picks);
        match tried.map(|p| p.outcome) {
            Ok(Outcome::Clean { .. }) => return true,
            // One before it conflicts itself: this one may not need it.
            Ok(Outcome::Conflicts {
                stop: Some(stop), ..
            }) if (1..picks.len()).contains(&stop.index) && picks.len() > 2 => {
                picks.remove(stop.index - 1);
            }
            _ => return false,
        }
    }
    false
}
