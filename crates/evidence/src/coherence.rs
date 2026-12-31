//! What a person said (Google Chat, Gmail) checked against Jira and the code, deterministically:
//! 1. [`link_mentions`] reads the Jira keys (`PAY-123`) each record names and records who names what: a Jira record
//!    `documents` its own issue; any other record is evidence the issue `has_evidence`.
//! 2. [`link_code`] looks for each issue's key in each repository's branches and commit messages, and records
//!    `repository implements jira_issue` (inferred, with the commit or branch as its reason).
//! 3. [`check`] says, per issue, where it is: said, in Jira, in the code; and what is missing.
//!
//! What a message *claims* (a date, a rule) is not read here; that is Lumi's reading, recorded as relations.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde_json::{Value, json};

use crate::{EvidenceError, Node, Origin, Store};

/// The Jira keys in `text`, in order of first appearance: a project key of 2 to 10 capital letters or digits starting
/// with a letter, a hyphen, and 1 to 7 digits, not glued to another word.
#[must_use]
pub fn jira_keys(text: &str) -> Vec<String> {
    let b = text.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let starts = b[i].is_ascii_uppercase() && (i == 0 || !is_word(b[i - 1]));
        if !starts {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < b.len() && (b[j].is_ascii_uppercase() || b[j].is_ascii_digit()) {
            j += 1;
        }
        let project = j - i;
        if (2..=10).contains(&project) && j < b.len() && b[j] == b'-' {
            let mut k = j + 1;
            while k < b.len() && b[k].is_ascii_digit() {
                k += 1;
            }
            let digits = k - j - 1;
            if (1..=7).contains(&digits) && (k == b.len() || !is_word(b[k])) {
                let key = &text[i..k];
                if !out.iter().any(|o| o == key) {
                    out.push(key.to_owned());
                }
                i = k;
                continue;
            }
        }
        i = j.max(i + 1);
    }
    out
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// What [`link_mentions`] recorded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Mentions {
    pub records_read: usize,
    pub relations: usize,
}

/// Records, for each text record, the Jira issues it names.
///
/// # Errors
/// When the store cannot be read or written.
pub fn link_mentions(store: &mut Store) -> Result<Mentions, EvidenceError> {
    let texts = store.texts()?;
    let mut m = Mentions {
        records_read: texts.len(),
        relations: 0,
    };
    for (id, source, locator, text) in texts {
        let record = Node::new("evidence", &id);
        let own = if source == "jira" {
            jira_keys(&locator).into_iter().next()
        } else {
            None
        };
        let mut keys = jira_keys(&text);
        for k in jira_keys(&locator) {
            if !keys.contains(&k) {
                keys.push(k);
            }
        }
        for key in keys {
            let issue = Node::new("jira_issue", &key);
            if own.as_deref() == Some(key.as_str()) {
                store.relate(
                    &record,
                    "documents",
                    &issue,
                    Origin::Evidence,
                    None,
                    &[id.as_str()],
                )?;
            } else if source != "jira" {
                store.relate(
                    &issue,
                    "has_evidence",
                    &record,
                    Origin::Evidence,
                    None,
                    &[id.as_str()],
                )?;
            } else {
                continue; // a Jira issue naming another is Jira's own link, not business evidence
            }
            m.relations += 1;
        }
    }
    Ok(m)
}

/// One repository found to hold an issue's key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeHit {
    pub issue: String,
    pub repository: String,
    /// The branch name or `commit <short> <subject>` that names it.
    pub reason: String,
}

/// Looks for every known issue key in each repository's branch names and commit messages (all refs), and records
/// `repository implements jira_issue` for each hit. A repository git cannot read is skipped and named in the error
/// list.
///
/// # Errors
/// When the store cannot be read or written.
pub fn link_code(
    store: &mut Store,
    repositories: &[(String, PathBuf)],
) -> Result<(Vec<CodeHit>, Vec<String>), EvidenceError> {
    let issues: Vec<String> = known_issues(store)?;
    let mut hits = Vec::new();
    let mut unreadable = Vec::new();
    for (name, root) in repositories {
        let refs = match git(
            root,
            &[
                "for-each-ref",
                "--format=%(refname:short)",
                "refs/heads",
                "refs/remotes",
            ],
        ) {
            Some(r) => r,
            None => {
                unreadable.push(format!("{name}: git no pudo leer {}", root.display()));
                continue;
            }
        };
        for key in &issues {
            let reason = refs
                .lines()
                .find(|r| jira_keys(r).iter().any(|k| k == key))
                .map(|r| format!("rama {r}"))
                .or_else(|| {
                    git(
                        root,
                        &[
                            "log",
                            "--all",
                            "-n",
                            "1",
                            "--format=%h %s",
                            &format!("--grep={key}"),
                            "-F",
                        ],
                    )
                    .map(|l| l.trim().to_owned())
                    .filter(|l| !l.is_empty() && jira_keys(l).iter().any(|k| k == key))
                    .map(|l| format!("commit {l}"))
                });
            if let Some(reason) = reason {
                store.relate(
                    &Node::new("repository", name),
                    "implements",
                    &Node::new("jira_issue", key),
                    Origin::Inferred,
                    Some(&reason),
                    &[],
                )?;
                hits.push(CodeHit {
                    issue: key.clone(),
                    repository: name.clone(),
                    reason,
                });
            }
        }
    }
    Ok((hits, unreadable))
}

fn git(root: &std::path::Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn known_issues(store: &Store) -> Result<Vec<String>, EvidenceError> {
    let mut keys: Vec<String> = store
        .all_relations()?
        .into_iter()
        .flat_map(|r| [r.from, r.to])
        .filter(|n| n.kind == "jira_issue")
        .map(|n| n.key)
        .collect();
    keys.sort();
    keys.dedup();
    Ok(keys)
}

/// Where one issue stands.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct IssueCheck {
    pub key: String,
    /// Records outside Jira that name it, as `(evidence_id, source)`.
    pub said_in: Vec<(String, String)>,
    /// Jira records of the issue itself.
    pub jira: Vec<String>,
    /// `repository: reason`.
    pub code: Vec<String>,
    /// Records that contradict it, with the reason.
    pub contradicted_by: Vec<String>,
}

impl IssueCheck {
    /// `coherente` when it is said, in Jira and in the code with nothing against it; otherwise what is missing.
    #[must_use]
    pub fn verdict(&self) -> String {
        let mut missing = Vec::new();
        if self.jira.is_empty() {
            missing.push("falta en Jira");
        }
        if self.code.is_empty() {
            missing.push("falta en el código");
        }
        if self.said_in.is_empty() {
            missing.push("nadie lo menciona fuera de Jira");
        }
        if !self.contradicted_by.is_empty() {
            missing.push("hay una contradicción");
        }
        if missing.is_empty() {
            "coherente".to_owned()
        } else {
            missing.join("; ")
        }
    }
}

/// The check of every issue the store knows.
///
/// # Errors
/// When the store cannot be read.
pub fn check(store: &Store) -> Result<Vec<IssueCheck>, EvidenceError> {
    let sources: BTreeMap<String, String> = store
        .list()?
        .into_iter()
        .map(|s| (s.evidence_id, s.source))
        .collect();
    let mut by: BTreeMap<String, IssueCheck> = BTreeMap::new();
    for r in store.all_relations()? {
        let (issue, other) = if r.to.kind == "jira_issue" {
            (&r.to, &r.from)
        } else if r.from.kind == "jira_issue" {
            (&r.from, &r.to)
        } else {
            continue;
        };
        let c = by.entry(issue.key.clone()).or_insert_with(|| IssueCheck {
            key: issue.key.clone(),
            ..IssueCheck::default()
        });
        match (r.kind.as_str(), other.kind.as_str()) {
            ("documents", "evidence") => c.jira.push(other.key.clone()),
            ("has_evidence", "evidence") => {
                let source = sources.get(&other.key).cloned().unwrap_or_default();
                c.said_in.push((other.key.clone(), source));
            }
            ("implements", "repository") => {
                c.code.push(format!(
                    "{}: {}",
                    other.key,
                    r.rationale.clone().unwrap_or_default()
                ));
            }
            ("contradicts", _) => c.contradicted_by.push(format!(
                "{}:{}{}",
                other.kind,
                other.key,
                r.rationale
                    .as_deref()
                    .map(|w| format!(" ({w})"))
                    .unwrap_or_default()
            )),
            _ => {}
        }
    }
    Ok(by.into_values().collect())
}

/// An `acquisition/1` request for `source`, over the last `days` days, with the filters given; Motus may read only
/// (navigate, search, open, read, scroll).
///
/// # Errors
/// When there is no randomness for the request id.
#[allow(clippy::too_many_arguments)]
pub fn request(
    source: &str,
    objective: &str,
    instruction: &str,
    participants: &[String],
    keywords: &[String],
    projects: &[String],
    days: u32,
    now: i64,
) -> Result<Value, EvidenceError> {
    let span = i64::from(days.clamp(1, 365))
        .checked_mul(86_400)
        .ok_or_else(|| EvidenceError::Rejected("días".into()))?;
    let at = |t: i64| {
        jiff::Timestamp::from_second(t)
            .map(|t| t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
            .unwrap_or_default()
    };
    let mut filters = serde_json::Map::new();
    for (k, v) in [
        ("participants", participants),
        ("keywords", keywords),
        ("projects", projects),
    ] {
        if !v.is_empty() {
            filters.insert(k.to_owned(), json!(v));
        }
    }
    let mut r = json!({
        "protocol_version": "acquisition/1",
        "request_id": uuid()?,
        "investigation_id": format!("lumi-{}", now),
        "source": source,
        "objective": objective,
        "natural_language_instruction": instruction,
        "time_range": { "from": at(now - span), "to": at(now), "basis": "event" },
        "allowed_actions": ["navigate", "search", "open", "read", "scroll"],
        "execution_limits": { "max_duration_seconds": 900, "max_items": 200, "max_bytes": 20_000_000, "max_screenshots": 0 }
    });
    if !filters.is_empty() {
        r["filters"] = Value::Object(filters);
    }
    Ok(r)
}

fn uuid() -> Result<String, EvidenceError> {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).map_err(|e| EvidenceError::Seal(format!("sin azar: {e}")))?;
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h = crate::seal::hex(&b);
    Ok(format!(
        "{}-{}-{}-{}-{}",
        &h[..8],
        &h[8..12],
        &h[12..16],
        &h[16..20],
        &h[20..]
    ))
}
