//! Synergy (operator, 2026-11-14: *"tienen varios proyectos que son de la misma cosa, solo que con diferentes nombres,
//! o hacen 90% de la misma cosa"*): which indexed repositories hold the same code. Each repository's files are reduced
//! to a MinHash fingerprint of their contents (the blob ids of its HEAD tree, boilerplate left out), repositories alike
//! are found by locality-sensitive hashing of those fingerprints, and the pairs at or above the asked share are grouped.
//! A pair with one history (same root commit or same origin) is a copy of one project, which Organizar already brings
//! together; a pair with two histories is two projects doing the same, which is what this report is for.
//! Reads the index only.
//!
//! Both stages are estimates. The share is the fraction of 128 MinHash slots two fingerprints agree on (about ±0.04).
//! Candidates come from 64 bands of 2 slots ([`BANDS`]): a pair at 0.4 is missed about once in 70 000, one at 0.3 about
//! once in 400; below that the report does not promise to find it.

pub mod lines;

use std::collections::{BTreeMap, HashMap};

use serde::Serialize;

/// Slots of a fingerprint; the share two fingerprints agree on estimates the Jaccard share of their contents, to about
/// ±0.04 at this size.
const SLOTS: usize = 128;
/// Bands of the hashing that finds candidates (`SLOTS / BANDS` slots each): with 2 slots per band a pair at share `s` is
/// compared with probability `1 - (1 - s^2)^64`: 0.93 at 0.2, 0.998 at 0.3, 0.99999 at 0.4.
const BANDS: usize = 64;
/// A bucket larger than this is many copies of one tree: every pair is compared among its first members, and each later
/// member is compared with all of those first ones, so it still joins its group (a pair of two later members is then
/// found only through that group, not as a pair of its own).
const BUCKET_CAP: usize = 64;

/// The empty file: shared by everything, says nothing.
const EMPTY_BLOB: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

/// File names whose content is the same across unrelated projects (licences, editor and ignore files).
fn boilerplate(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or(path).to_lowercase();
    name.starts_with("license")
        || name.starts_with("licence")
        || name.starts_with("copying")
        || name.starts_with("code_of_conduct")
        || name.starts_with("contributing")
        || name.starts_with("security.md")
        || matches!(
            name.as_str(),
            ".gitignore"
                | ".gitattributes"
                | ".editorconfig"
                | ".prettierrc"
                | ".npmrc"
                | ".nvmrc"
                | "rust-toolchain"
                | "rust-toolchain.toml"
                | "rustfmt.toml"
                | ".rustfmt.toml"
                | "desktop.ini"
                | ".ds_store"
                | "thumbs.db"
        )
}

/// One repository the analysis reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Repo {
    pub id: i64,
    pub root: String,
    /// The project identity of its origin, when it has one.
    pub origin_key: Option<String>,
    pub root_commit: Option<String>,
}

/// What [`analyze`] is asked for.
#[derive(Debug, Clone, Copy)]
pub struct Options {
    /// The least share of contents (0 to 1) for two repositories to be named alike.
    pub min: f64,
    /// Repositories with fewer files (after boilerplate) are left out: a handful of files is alike by chance.
    pub min_files: usize,
    /// Keep groups whose repositories all share one history (copies Organizar already handles).
    pub include_copies: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            min: 0.5,
            min_files: 8,
            include_copies: false,
        }
    }
}

/// One repository in a group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Member {
    pub root: String,
    pub files: usize,
}

/// Two repositories alike.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Pair {
    pub a: String,
    pub b: String,
    /// Estimated share of contents in common (Jaccard), 0 to 1.
    pub share: f64,
    /// One history: same root commit or same origin.
    pub same_history: bool,
}

/// Repositories linked by pairs at or above the share.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Group {
    pub members: Vec<Member>,
    pub pairs: Vec<Pair>,
    /// Every pair shares one history: copies of one project.
    pub copies_only: bool,
    /// Distinct histories among the members (root commit, else origin, else the repository itself).
    pub histories: usize,
    /// What the group suggests, in one sentence.
    pub advice: String,
}

/// The report.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub compared: usize,
    pub too_small: usize,
    pub min: f64,
    pub groups: Vec<Group>,
    /// Groups of copies only, left out unless `include_copies`.
    pub copy_groups_left_out: usize,
}

fn splitmix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A blob id (hex) as a number: its first 16 hex digits, uniformly spread for SHA-1 and SHA-256 ids.
fn blob_key(blob: &str) -> u64 {
    let head = blob.get(..16).unwrap_or(blob);
    u64::from_str_radix(head, 16).unwrap_or_else(|_| {
        blob.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
    })
}

struct Print {
    slots: [u64; SLOTS],
    files: usize,
}

impl Print {
    fn new() -> Self {
        Self {
            slots: [u64::MAX; SLOTS],
            files: 0,
        }
    }

    fn add(&mut self, key: u64, seeds: &[u64; SLOTS]) {
        self.files += 1;
        for (slot, seed) in self.slots.iter_mut().zip(seeds) {
            let h = splitmix(key ^ seed);
            if h < *slot {
                *slot = h;
            }
        }
    }

    #[allow(clippy::cast_precision_loss)]
    fn share(&self, other: &Print) -> f64 {
        let same = self
            .slots
            .iter()
            .zip(&other.slots)
            .filter(|(a, b)| a == b)
            .count();
        same as f64 / SLOTS as f64
    }
}

/// What hands every file to the analysis: it calls the sink once per `(repo_id, path, blob)`.
pub type Source<'a> = dyn FnMut(&mut dyn FnMut(i64, &str, &str)) + 'a;

/// A group being gathered: its repositories (positions in `repos`) and its pairs `(a, b, share)`.
type Grouping = (Vec<usize>, Vec<(usize, usize, f64)>);

fn find(parent: &mut [usize], mut i: usize) -> usize {
    while parent[i] != i {
        parent[i] = parent[parent[i]];
        i = parent[i];
    }
    i
}

/// The groups of repositories alike among `repos`, reading every file once from `files` (`(repo_id, path, blob)`, in
/// any order). `progress(files_read)` is called every 100 000 files.
pub fn analyze(
    repos: &[Repo],
    files: &mut Source<'_>,
    opts: Options,
    progress: &mut dyn FnMut(u64),
) -> Report {
    let mut seeds = [0u64; SLOTS];
    for (i, s) in seeds.iter_mut().enumerate() {
        *s = splitmix(0x5EED_0000 + i as u64);
    }
    let by_id: HashMap<i64, usize> = repos.iter().enumerate().map(|(i, r)| (r.id, i)).collect();
    let mut prints: Vec<Print> = repos.iter().map(|_| Print::new()).collect();
    let mut read = 0u64;
    files(&mut |id, path, blob| {
        read += 1;
        if read.is_multiple_of(100_000) {
            progress(read);
        }
        if blob == EMPTY_BLOB || boilerplate(path) {
            return;
        }
        if let Some(&i) = by_id.get(&id) {
            prints[i].add(blob_key(blob), &seeds);
        }
    });

    let usable: Vec<usize> = (0..repos.len())
        .filter(|&i| prints[i].files >= opts.min_files)
        .collect();
    let rows = SLOTS / BANDS;
    let mut candidates: BTreeMap<(usize, usize), ()> = BTreeMap::new();
    for band in 0..BANDS {
        let mut buckets: HashMap<u64, Vec<usize>> = HashMap::new();
        for &i in &usable {
            let key = prints[i].slots[band * rows..(band + 1) * rows]
                .iter()
                .fold(splitmix(band as u64), |h, v| splitmix(h ^ v));
            buckets.entry(key).or_default().push(i);
        }
        for members in buckets.values() {
            let head = &members[..members.len().min(BUCKET_CAP)];
            for (x, &a) in head.iter().enumerate() {
                for &b in &head[x + 1..] {
                    candidates.insert((a.min(b), a.max(b)), ());
                }
            }
            for &late in &members[head.len()..] {
                for &a in head {
                    candidates.insert((a.min(late), a.max(late)), ());
                }
            }
        }
    }

    let same_history = |a: &Repo, b: &Repo| {
        (a.root_commit.is_some() && a.root_commit == b.root_commit)
            || (a.origin_key.is_some() && a.origin_key == b.origin_key)
    };
    let mut pairs: Vec<(usize, usize, f64)> = Vec::new();
    for &(a, b) in candidates.keys() {
        let share = prints[a].share(&prints[b]);
        if share >= opts.min {
            pairs.push((a, b, share));
        }
    }
    let mut parent: Vec<usize> = (0..repos.len()).collect();
    for &(a, b, _) in &pairs {
        let (ra, rb) = (find(&mut parent, a), find(&mut parent, b));
        if ra != rb {
            parent[ra] = rb;
        }
    }
    let mut groups: BTreeMap<usize, Grouping> = BTreeMap::new();
    for &(a, b, s) in &pairs {
        let r = find(&mut parent, a);
        let g = groups.entry(r).or_default();
        g.1.push((a, b, s));
        for i in [a, b] {
            if !g.0.contains(&i) {
                g.0.push(i);
            }
        }
    }
    let mut out = Vec::new();
    let mut left_out = 0;
    for (members, gp) in groups.into_values() {
        let pairs: Vec<Pair> = gp
            .iter()
            .map(|&(a, b, share)| Pair {
                a: repos[a].root.clone(),
                b: repos[b].root.clone(),
                share,
                same_history: same_history(&repos[a], &repos[b]),
            })
            .collect();
        let copies_only = pairs.iter().all(|p| p.same_history);
        if copies_only && !opts.include_copies {
            left_out += 1;
            continue;
        }
        let top = pairs
            .iter()
            .filter(|p| !p.same_history)
            .map(|p| p.share)
            .fold(0.0_f64, f64::max);
        let advice = if copies_only {
            "copias de un mismo proyecto: Organizar las une (sounding organize plan / apply)"
                .to_owned()
        } else if top >= 0.9 {
            "casi el mismo código con otra historia: uno es copia del otro; quédate con uno y trae el otro como copia/* (sounding organize join)".to_owned()
        } else {
            "comparten buena parte del código: candidatos a unirse o a sacar lo común a una librería".to_owned()
        };
        let histories = {
            let mut seen: Vec<String> = members
                .iter()
                .map(|&i| {
                    let r = &repos[i];
                    r.root_commit
                        .clone()
                        .or_else(|| r.origin_key.clone())
                        .unwrap_or_else(|| format!("repo:{}", r.id))
                })
                .collect();
            seen.sort();
            seen.dedup();
            seen.len()
        };
        let mut members: Vec<Member> = members
            .into_iter()
            .map(|i| Member {
                root: repos[i].root.clone(),
                files: prints[i].files,
            })
            .collect();
        members.sort_by(|a, b| a.root.cmp(&b.root));
        let mut pairs = pairs;
        // two histories first: they are what the report is for; copies of one history follow
        pairs.sort_by(|a, b| {
            a.same_history
                .cmp(&b.same_history)
                .then(b.share.total_cmp(&a.share))
                .then(a.a.cmp(&b.a))
        });
        out.push(Group {
            members,
            pairs,
            copies_only,
            histories,
            advice,
        });
    }
    out.sort_by(|a, b| {
        a.copies_only
            .cmp(&b.copies_only)
            .then(b.members.len().cmp(&a.members.len()))
            .then(a.members[0].root.cmp(&b.members[0].root))
    });
    Report {
        compared: usable.len(),
        too_small: repos.len() - usable.len(),
        min: opts.min,
        groups: out,
        copy_groups_left_out: left_out,
    }
}

/// [`analyze`] over the index: every repository but linked worktrees and repositories nested in another.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn from_index(
    index: &index::Index,
    opts: Options,
    progress: &mut dyn FnMut(u64),
) -> Result<Report, index::IndexError> {
    let repos: Vec<Repo> = index
        .repositories()?
        .into_iter()
        .filter(|r| r.linked_worktree != Some(true) && r.nested_in.is_none())
        .map(|r| Repo {
            id: r.id,
            root: r.root,
            origin_key: r.origin_key,
            root_commit: r.root_commit,
        })
        .collect();
    let mut failure = None;
    let report = analyze(
        &repos,
        &mut |sink| {
            if let Err(e) = index.for_each_file(sink) {
                failure = Some(e);
            }
        },
        opts,
        progress,
    );
    match failure {
        Some(e) => Err(e),
        None => Ok(report),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blob(i: u32) -> String {
        // a deterministic stand-in for a blob id
        format!("{:016x}{:024x}", splitmix(u64::from(i)), i)
    }

    fn repo(id: i64, root: &str, rc: Option<&str>) -> Repo {
        Repo {
            id,
            root: root.into(),
            origin_key: None,
            root_commit: rc.map(str::to_owned),
        }
    }

    fn run(repos: &[Repo], files: &[(i64, String)], opts: Options) -> Report {
        analyze(
            repos,
            &mut |sink| {
                for (id, b) in files {
                    sink(*id, &format!("src/{b}.rs"), b);
                }
            },
            opts,
            &mut |_| {},
        )
    }

    #[test]
    fn two_projects_with_the_same_code_and_two_histories_are_one_group_and_an_unrelated_one_is_not()
    {
        let repos = [
            repo(1, "B:\\a\\vpn", Some("r1")),
            repo(2, "B:\\b\\tunnel", Some("r2")),
            repo(3, "B:\\c\\shop", Some("r3")),
        ];
        let mut files = Vec::new();
        for i in 0..100 {
            files.push((1, blob(i)));
            if i < 95 {
                files.push((2, blob(i)));
            }
        }
        for i in 1000..1100 {
            files.push((3, blob(i)));
        }
        let r = run(&repos, &files, Options::default());
        assert_eq!(r.compared, 3);
        assert_eq!(r.groups.len(), 1, "{r:#?}");
        let g = &r.groups[0];
        assert_eq!(g.members.len(), 2);
        assert!(!g.copies_only);
        assert!(g.pairs[0].share > 0.85, "{g:#?}");
        assert_eq!(g.histories, 2);
        assert!(g.advice.contains("casi el mismo código"), "{g:#?}");
    }

    #[test]
    fn a_bucket_larger_than_the_cap_still_brings_every_member_into_its_group() {
        let n = BUCKET_CAP + 6;
        let repos: Vec<Repo> = (0..n)
            .map(|i| {
                let id = i64::try_from(i).unwrap_or(0);
                Repo {
                    id,
                    root: format!("r{i:03}"),
                    origin_key: None,
                    root_commit: Some(format!("h{i}")),
                }
            })
            .collect();
        let files: Vec<(i64, String)> = repos
            .iter()
            .flat_map(|r| (0..30).map(move |b| (r.id, blob(b))))
            .collect();
        let r = run(&repos, &files, Options::default());
        assert_eq!(r.groups.len(), 1);
        assert_eq!(
            r.groups[0].members.len(),
            n,
            "every member past the cap joins"
        );
    }

    #[test]
    fn copies_of_one_history_are_left_to_organizar_unless_asked() {
        let repos = [
            repo(1, "B:\\a\\x", Some("r")),
            repo(2, "D:\\copy\\x", Some("r")),
        ];
        let files: Vec<(i64, String)> =
            (0..50).flat_map(|i| [(1, blob(i)), (2, blob(i))]).collect();
        let r = run(&repos, &files, Options::default());
        assert!(r.groups.is_empty());
        assert_eq!(r.copy_groups_left_out, 1);
        let r = run(
            &repos,
            &files,
            Options {
                include_copies: true,
                ..Options::default()
            },
        );
        assert_eq!(r.groups.len(), 1);
        assert!(r.groups[0].copies_only);
    }

    #[test]
    fn boilerplate_and_tiny_repositories_do_not_make_projects_alike() {
        let repos = [repo(1, "a", None), repo(2, "b", None), repo(3, "c", None)];
        let mut files = Vec::new();
        // the same licence and ignore file everywhere, different code
        for id in [1, 2] {
            files.push((id, "lic".to_owned()));
        }
        let r = analyze(
            &repos,
            &mut |sink| {
                for id in [1_i64, 2] {
                    // forty licence and ignore files the same in both: without the boilerplate rule, half of
                    // each repository would be shared and they would be named alike
                    for n in 0..39 {
                        sink(id, &format!("LICENSE-{n}"), &blob(5000 + n));
                    }
                    sink(id, ".gitignore", &blob(6000));
                    for i in 0..20 {
                        sink(
                            id,
                            &format!("src/{i}.rs"),
                            &blob(u32::try_from(id).unwrap_or(0) * 1000 + i),
                        );
                    }
                }
                for i in 0..3 {
                    sink(3, &format!("{i}"), &blob(i));
                }
            },
            Options::default(),
            &mut |_| {},
        );
        assert!(r.groups.is_empty(), "{r:#?}");
        assert_eq!(r.too_small, 1, "c has three files");
    }
}
