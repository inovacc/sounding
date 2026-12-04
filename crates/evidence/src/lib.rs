//! The local evidence store (operator's directive «Local Organizational Intelligence and Evidence Correlation», §2;
//! `docs/superpowers/specs/2026-12-04-org-intelligence/`).
//!
//! It keeps evidence records in the shape of the shared contract `acquisition/1` (`inovacc-shared/specs`, folder
//! `acquisition/`, vendored under `contract/acquisition/` at the commit `SOURCE` names), in its own SQLite file
//! beside the index, apart from it so that ingestion never holds the index's lock. An artifact (a screenshot, a
//! downloaded file) is copied into `objects/<first two hex>/<sha256>`, so equal bytes are stored once.
//!
//! What it guarantees:
//! - A record is stored only if it validates against `evidence-record.v1` with format checking on, and its
//!   `content_sha256` is the SHA-256 of what it carries (the text's UTF-8 bytes, or the artifact's bytes).
//! - The record is kept as it arrived (`original_json`); corrections and interpretations are never written into it.
//! - The same item seen again (same source, locator and hash) is not stored twice.
//! - A changed item (same source and locator, another hash) is a new version that names the one it supersedes; the
//!   older one stays.
//! - A record refused is kept in `rejections` with its reason, so a failed acquisition is never mistaken for none.

pub mod acquire;
pub mod gaps;

use std::fmt;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use jsonschema::{Draft, Validator};
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// The contract version this store reads.
pub const PROTOCOL_VERSION: &str = "acquisition/1";

const EVIDENCE_RECORD_SCHEMA: &str =
    include_str!("../contract/acquisition/schema/evidence-record.v1.schema.json");

const SCHEMA_SQL: &str = "
CREATE TABLE IF NOT EXISTS evidence (
    evidence_id     TEXT PRIMARY KEY,
    source          TEXT NOT NULL,
    source_locator  TEXT NOT NULL,
    event_at        TEXT,
    acquired_at     TEXT NOT NULL,
    stored_at       INTEGER NOT NULL,
    content_sha256  TEXT NOT NULL,
    artifact_object TEXT,
    sensitivity     TEXT NOT NULL,
    completeness    TEXT NOT NULL,
    request_id      TEXT NOT NULL,
    execution_id    TEXT NOT NULL,
    version         INTEGER NOT NULL,
    supersedes      TEXT REFERENCES evidence(evidence_id),
    original_json   TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS evidence_same_item ON evidence(source, source_locator, content_sha256);
CREATE INDEX IF NOT EXISTS evidence_by_locator ON evidence(source, source_locator, version);
CREATE TABLE IF NOT EXISTS rejections (
    id            INTEGER PRIMARY KEY,
    received_at   INTEGER NOT NULL,
    reason        TEXT NOT NULL,
    original_json TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS relations (
    id           INTEGER PRIMARY KEY,
    from_kind    TEXT NOT NULL,
    from_key     TEXT NOT NULL,
    kind         TEXT NOT NULL CHECK (kind IN ('originates_from', 'documents', 'implements', 'contradicts',
                     'depends_on', 'affects', 'validates', 'supersedes', 'blocks', 'has_evidence')),
    to_kind      TEXT NOT NULL,
    to_key       TEXT NOT NULL,
    origin       TEXT NOT NULL CHECK (origin IN ('evidence', 'inferred')),
    rationale    TEXT,
    created_at   INTEGER NOT NULL,
    UNIQUE (from_kind, from_key, kind, to_kind, to_key, origin)
);
CREATE TABLE IF NOT EXISTS relation_support (
    relation_id  INTEGER NOT NULL REFERENCES relations(id),
    evidence_id  TEXT NOT NULL REFERENCES evidence(evidence_id),
    PRIMARY KEY (relation_id, evidence_id)
);
CREATE INDEX IF NOT EXISTS relations_from ON relations(from_kind, from_key);
CREATE INDEX IF NOT EXISTS relations_to ON relations(to_kind, to_key);
";

/// The relations of the organizational knowledge model (directive §3).
pub const RELATION_KINDS: [&str; 10] = [
    "originates_from",
    "documents",
    "implements",
    "contradicts",
    "depends_on",
    "affects",
    "validates",
    "supersedes",
    "blocks",
    "has_evidence",
];

/// Whether a relation was established by a stored record, or inferred and justified apart (directive §3: the two
/// must always be told apart).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Evidence,
    Inferred,
}

impl Origin {
    fn as_str(self) -> &'static str {
        match self {
            Origin::Evidence => "evidence",
            Origin::Inferred => "inferred",
        }
    }
}

/// One end of a relation: an entity (`jira_issue`, `repository`, `person`, `project`, `document`, `meeting`, …) or
/// a stored record (`evidence`, keyed by its id).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Node {
    pub kind: String,
    pub key: String,
}

impl Node {
    pub fn new(kind: &str, key: &str) -> Node {
        Node { kind: kind.to_owned(), key: key.to_owned() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relation {
    pub from: Node,
    pub kind: String,
    pub to: Node,
    pub origin: Origin,
    pub rationale: Option<String>,
    /// The records the relation rests on.
    pub support: Vec<String>,
}

/// Which time a window bounds (directive §4: event time and acquisition time are kept apart).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Basis {
    /// When the thing happened (`event_at`).
    Event,
    /// When it was captured (`acquired_at`).
    Acquired,
}

/// A closed time window in UTC seconds, `from <= t <= to`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    pub from: i64,
    pub to: i64,
    pub basis: Basis,
}

impl Window {
    /// The last `seconds` up to `now`.
    pub fn last(seconds: i64, now: i64, basis: Basis) -> Result<Window, EvidenceError> {
        let from = now
            .checked_sub(seconds)
            .ok_or_else(|| EvidenceError::Rejected("ventana fuera de rango".into()))?;
        Window::between(from, now, basis)
    }

    pub fn between(from: i64, to: i64, basis: Basis) -> Result<Window, EvidenceError> {
        if from > to {
            return Err(EvidenceError::Rejected("la ventana empieza después de terminar".into()));
        }
        Ok(Window { from, to, basis })
    }

    /// `24h`, `7d`, `30d` (any count of `h` or `d`) back from `now`, or `<from>..<to>` with RFC 3339 instants or
    /// dates (`2026-09-01..2026-12-04`; a date alone is its whole UTC day).
    pub fn parse(spec: &str, now: i64, basis: Basis) -> Result<Window, EvidenceError> {
        let bad = || EvidenceError::Rejected(format!("ventana «{spec}»: usa 24h, 7d, 30d o <desde>..<hasta>"));
        let spec = spec.trim();
        if let Some((a, b)) = spec.split_once("..") {
            let from = instant(a.trim(), false).ok_or_else(bad)?;
            let to = instant(b.trim(), true).ok_or_else(bad)?;
            return Window::between(from, to, basis);
        }
        let (count, per) = if let Some(c) = spec.strip_suffix('h') {
            (c, 3600)
        } else if let Some(c) = spec.strip_suffix('d') {
            (c, 86_400)
        } else {
            return Err(bad());
        };
        let count: i64 = count.parse().map_err(|_| bad())?;
        if count <= 0 {
            return Err(bad());
        }
        let seconds = count.checked_mul(per).ok_or_else(bad)?;
        Window::last(seconds, now, basis)
    }
}

/// UTC seconds of an RFC 3339 instant, or of a date's first (or, with `end`, last) second.
fn instant(text: &str, end: bool) -> Option<i64> {
    if let Ok(ts) = text.parse::<jiff::Timestamp>() {
        return Some(ts.as_second());
    }
    let date: jiff::civil::Date = text.parse().ok()?;
    let start = date.to_zoned(jiff::tz::TimeZone::UTC).ok()?.timestamp().as_second();
    if end { start.checked_add(86_399) } else { Some(start) }
}

/// The records of a window, in time order, and how many records had no event time when the window bounds events.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    pub items: Vec<TimelineItem>,
    /// Records with no `event_at`: they cannot be placed on an event timeline and are counted, not hidden.
    pub undated: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineItem {
    /// The time the window bounds (event or acquisition), UTC seconds.
    pub at: i64,
    pub summary: Summary,
}

/// Seconds since the Unix epoch, now.
pub fn now() -> i64 {
    now_unix()
}

#[derive(Debug, thiserror::Error)]
pub enum EvidenceError {
    #[error("base de evidencias: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("carpeta de evidencias: {0}")]
    Io(#[from] std::io::Error),
    #[error("rechazado: {0}")]
    Rejected(String),
}

/// What an import did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Imported {
    /// Stored as `version` of its item; `supersedes` is the previous version, when there was one.
    Stored { evidence_id: String, version: i64, supersedes: Option<String> },
    /// The same item (source, locator and hash) was already stored under `existing`; nothing was written.
    Duplicate { existing: String },
}

impl fmt::Display for Imported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Imported::Stored { evidence_id, version, supersedes: None } => {
                write!(f, "guardado {evidence_id} (versión {version})")
            }
            Imported::Stored { evidence_id, version, supersedes: Some(prev) } => {
                write!(f, "guardado {evidence_id} (versión {version}, reemplaza a {prev}, que se conserva)")
            }
            Imported::Duplicate { existing } => write!(f, "ya estaba: {existing}"),
        }
    }
}

/// One stored record, as listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub evidence_id: String,
    pub source: String,
    pub source_locator: String,
    pub event_at: Option<String>,
    pub acquired_at: String,
    pub version: i64,
    pub completeness: String,
    pub sensitivity: String,
}

pub struct Store {
    conn: Connection,
    objects: PathBuf,
    validator: Validator,
}

impl Store {
    /// Opens (creating when missing) the store in `dir`: `dir\evidence.sqlite` and `dir\objects\`.
    pub fn open(dir: &Path) -> Result<Store, EvidenceError> {
        std::fs::create_dir_all(dir)?;
        let objects = dir.join("objects");
        std::fs::create_dir_all(&objects)?;
        let conn = Connection::open(dir.join("evidence.sqlite"))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        conn.execute_batch(SCHEMA_SQL)?;
        migrate_times(&conn)?;
        Ok(Store { conn, objects, validator: record_validator() })
    }

    /// Validates one evidence record (`acquisition/1` JSON) and stores it. `handoff_dir` is the folder the acquirer
    /// named in its response; an artifact's path is read relative to it and must stay inside it.
    pub fn import(&mut self, record_json: &str, handoff_dir: Option<&Path>) -> Result<Imported, EvidenceError> {
        match self.check(record_json, handoff_dir) {
            Ok(checked) => self.store(record_json, checked),
            Err(reason) => {
                self.conn.execute(
                    "INSERT INTO rejections (received_at, reason, original_json) VALUES (?1, ?2, ?3)",
                    params![now_unix(), reason, record_json],
                )?;
                Err(EvidenceError::Rejected(reason))
            }
        }
    }

    /// Every stored record, newest acquisition first.
    pub fn list(&self) -> Result<Vec<Summary>, EvidenceError> {
        let mut stmt = self.conn.prepare(
            "SELECT evidence_id, source, source_locator, event_at, acquired_at, version, completeness, sensitivity
             FROM evidence ORDER BY acquired_at DESC, evidence_id",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(Summary {
                evidence_id: r.get(0)?,
                source: r.get(1)?,
                source_locator: r.get(2)?,
                event_at: r.get(3)?,
                acquired_at: r.get(4)?,
                version: r.get(5)?,
                completeness: r.get(6)?,
                sensitivity: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The records inside `window`, oldest first; only the newest version of each item (superseded ones are history,
    /// read with [`Store::original`]). A record with no event time is counted in `undated`, not placed.
    pub fn timeline(&self, window: Window, source: Option<&str>) -> Result<Timeline, EvidenceError> {
        let column = match window.basis {
            Basis::Event => "event_unix",
            Basis::Acquired => "acquired_unix",
        };
        let latest = "NOT EXISTS (SELECT 1 FROM evidence n WHERE n.supersedes = e.evidence_id)";
        let by_source = "(?3 IS NULL OR e.source = ?3)";
        let sql = format!(
            "SELECT {column}, evidence_id, source, source_locator, event_at, acquired_at, version, completeness,
                    sensitivity
             FROM evidence e
             WHERE {column} BETWEEN ?1 AND ?2 AND {latest} AND {by_source}
             ORDER BY {column}, evidence_id"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let items = stmt
            .query_map(params![window.from, window.to, source], |r| {
                Ok(TimelineItem {
                    at: r.get(0)?,
                    summary: Summary {
                        evidence_id: r.get(1)?,
                        source: r.get(2)?,
                        source_locator: r.get(3)?,
                        event_at: r.get(4)?,
                        acquired_at: r.get(5)?,
                        version: r.get(6)?,
                        completeness: r.get(7)?,
                        sensitivity: r.get(8)?,
                    },
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let undated = match window.basis {
            Basis::Acquired => 0,
            Basis::Event => {
                let n: i64 = self.conn.query_row(
                    &format!("SELECT COUNT(*) FROM evidence e WHERE event_unix IS NULL AND {latest} AND {by_source}"),
                    params![0, 0, source],
                    |r| r.get(0),
                )?;
                usize::try_from(n).unwrap_or(0)
            }
        };
        Ok(Timeline { items, undated })
    }

    /// Records a relation. One that rests on records (`Origin::Evidence`) needs at least one stored record; one that
    /// is inferred needs its rationale. The same relation recorded again adds its new support and changes nothing
    /// else. Returns the relation's id.
    pub fn relate(
        &mut self,
        from: &Node,
        kind: &str,
        to: &Node,
        origin: Origin,
        rationale: Option<&str>,
        support: &[&str],
    ) -> Result<i64, EvidenceError> {
        let refuse = |m: String| Err(EvidenceError::Rejected(m));
        if !RELATION_KINDS.contains(&kind) {
            return refuse(format!("relación «{kind}» desconocida; las que hay: {}", RELATION_KINDS.join(", ")));
        }
        for n in [from, to] {
            if n.kind.trim().is_empty() || n.key.trim().is_empty() {
                return refuse("cada extremo necesita tipo y clave".into());
            }
        }
        match origin {
            Origin::Evidence if support.is_empty() => {
                return refuse("una relación por evidencia necesita al menos un registro que la sostenga".into());
            }
            Origin::Inferred if rationale.is_none_or(|r| r.trim().is_empty()) => {
                return refuse("una relación inferida necesita su justificación".into());
            }
            _ => {}
        }
        let tx = self.conn.transaction()?;
        for id in support {
            let known: bool =
                tx.query_row("SELECT 1 FROM evidence WHERE evidence_id = ?1", [id], |_| Ok(true)).optional()?.is_some();
            if !known {
                return refuse(format!("el registro {id} no está en el almacén"));
            }
        }
        tx.execute(
            "INSERT INTO relations (from_kind, from_key, kind, to_kind, to_key, origin, rationale, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (from_kind, from_key, kind, to_kind, to_key, origin) DO NOTHING",
            params![from.kind, from.key, kind, to.kind, to.key, origin.as_str(), rationale, now_unix()],
        )?;
        let id: i64 = tx.query_row(
            "SELECT id FROM relations WHERE from_kind = ?1 AND from_key = ?2 AND kind = ?3 AND to_kind = ?4
                 AND to_key = ?5 AND origin = ?6",
            params![from.kind, from.key, kind, to.kind, to.key, origin.as_str()],
            |r| r.get(0),
        )?;
        for evidence_id in support {
            tx.execute(
                "INSERT OR IGNORE INTO relation_support (relation_id, evidence_id) VALUES (?1, ?2)",
                params![id, evidence_id],
            )?;
        }
        tx.commit()?;
        Ok(id)
    }

    /// Every relation in the store, with the records each rests on.
    pub fn all_relations(&self) -> Result<Vec<Relation>, EvidenceError> {
        let mut seen = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        let ends: Vec<(String, String)> = self
            .conn
            .prepare("SELECT DISTINCT from_kind, from_key FROM relations")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<Result<_, _>>()?;
        for (kind, key) in ends {
            for rel in self.relations_of(&Node { kind, key })? {
                let id = (rel.from.clone(), rel.kind.clone(), rel.to.clone(), rel.origin.as_str());
                if seen.insert(id) {
                    out.push(rel);
                }
            }
        }
        Ok(out)
    }

    /// The `related_entities` the newest version of each record names, as `(evidence_id, source, kind, value)`: what the
    /// acquirer copied from the application (a Jira key on an email, a repository on a review).
    pub fn related_entities(&self) -> Result<Vec<(String, String, String, String)>, EvidenceError> {
        let rows: Vec<(String, String, String)> = self
            .conn
            .prepare(
                "SELECT evidence_id, source, original_json FROM evidence e
                 WHERE NOT EXISTS (SELECT 1 FROM evidence n WHERE n.supersedes = e.evidence_id)
                 ORDER BY evidence_id",
            )?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        let mut out = Vec::new();
        for (id, source, json) in rows {
            let v: Value = serde_json::from_str(&json).unwrap_or(Value::Null);
            for e in v["related_entities"].as_array().into_iter().flatten() {
                if let (Some(k), Some(val)) = (e["kind"].as_str(), e["value"].as_str()) {
                    out.push((id.clone(), source.clone(), k.to_owned(), val.to_owned()));
                }
            }
        }
        Ok(out)
    }

    /// Every relation that touches `node`, in either direction, with the records it rests on.
    pub fn relations_of(&self, node: &Node) -> Result<Vec<Relation>, EvidenceError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, from_kind, from_key, kind, to_kind, to_key, origin, rationale FROM relations
             WHERE (from_kind = ?1 AND from_key = ?2) OR (to_kind = ?1 AND to_key = ?2)
             ORDER BY id",
        )?;
        let rows = stmt
            .query_map(params![node.kind, node.key], |r| {
                let origin: String = r.get(6)?;
                Ok((
                    r.get::<_, i64>(0)?,
                    Relation {
                        from: Node { kind: r.get(1)?, key: r.get(2)? },
                        kind: r.get(3)?,
                        to: Node { kind: r.get(4)?, key: r.get(5)? },
                        origin: if origin == "inferred" { Origin::Inferred } else { Origin::Evidence },
                        rationale: r.get(7)?,
                        support: Vec::new(),
                    },
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        let mut support =
            self.conn.prepare("SELECT evidence_id FROM relation_support WHERE relation_id = ?1 ORDER BY evidence_id")?;
        let mut out = Vec::with_capacity(rows.len());
        for (id, mut rel) in rows {
            rel.support = support.query_map([id], |r| r.get(0))?.collect::<Result<_, _>>()?;
            out.push(rel);
        }
        Ok(out)
    }

    /// The record exactly as it was received.
    pub fn original(&self, evidence_id: &str) -> Result<Option<String>, EvidenceError> {
        Ok(self
            .conn
            .query_row("SELECT original_json FROM evidence WHERE evidence_id = ?1", [evidence_id], |r| r.get(0))
            .optional()?)
    }

    /// How many records were refused, with their reasons, newest first.
    pub fn rejections(&self) -> Result<Vec<String>, EvidenceError> {
        let mut stmt = self.conn.prepare("SELECT reason FROM rejections ORDER BY id DESC")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Where an artifact with this hash is kept.
    pub fn object_path(&self, sha256: &str) -> PathBuf {
        self.objects.join(&sha256[..2]).join(sha256)
    }

    fn check(&self, record_json: &str, handoff_dir: Option<&Path>) -> Result<Checked, String> {
        let record: Value = serde_json::from_str(record_json).map_err(|e| format!("no es JSON: {e}"))?;
        let errors: Vec<String> = self.validator.iter_errors(&record).map(|e| format!("{} ({})", e, e.instance_path())).collect();
        if !errors.is_empty() {
            return Err(format!("no cumple {PROTOCOL_VERSION}: {}", errors.join("; ")));
        }
        let text = |key: &str| record[key].as_str().unwrap_or_default().to_owned();
        let declared = text("content_sha256");
        let content = &record["content"];
        let artifact = match content["kind"].as_str() {
            Some("text") => {
                let body = content["text"].as_str().unwrap_or_default();
                let actual = hex_sha256(body.as_bytes());
                if actual != declared {
                    return Err(format!("content_sha256 no es el SHA-256 del texto (declarado {declared}, calculado {actual})"));
                }
                None
            }
            Some("artifact") => {
                let dir = handoff_dir.ok_or("el registro trae un artefacto y no se indicó la carpeta de entrega")?;
                let relative = content["artifact"].as_str().unwrap_or_default();
                let path = inside(dir, relative)?;
                let bytes = std::fs::read(&path).map_err(|e| format!("artefacto {}: {e}", path.display()))?;
                let declared_size = content["size_bytes"].as_u64().ok_or("size_bytes no es un entero sin signo")?;
                let actual_size = u64::try_from(bytes.len()).map_err(|_| "artefacto demasiado grande".to_owned())?;
                if actual_size != declared_size {
                    return Err(format!("el artefacto mide {actual_size} bytes y el registro dice {declared_size}"));
                }
                let actual = hex_sha256(&bytes);
                if actual != declared {
                    return Err(format!("content_sha256 no es el SHA-256 del artefacto (declarado {declared}, calculado {actual})"));
                }
                Some(bytes)
            }
            _ => return Err("content sin tipo".to_owned()),
        };
        Ok(Checked {
            evidence_id: text("evidence_id"),
            source: text("source"),
            source_locator: text("source_locator"),
            event_at: record["event_at"].as_str().map(str::to_owned),
            acquired_at: text("acquired_at"),
            content_sha256: declared,
            sensitivity: text("sensitivity"),
            completeness: text("completeness"),
            request_id: text("request_id"),
            execution_id: text("execution_id"),
            artifact,
        })
    }

    fn store(&mut self, record_json: &str, c: Checked) -> Result<Imported, EvidenceError> {
        let objects = self.objects.clone();
        let tx = self.conn.transaction()?;
        let same: Option<String> = tx
            .query_row(
                "SELECT evidence_id FROM evidence WHERE source = ?1 AND source_locator = ?2 AND content_sha256 = ?3",
                params![c.source, c.source_locator, c.content_sha256],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(existing) = same {
            return Ok(Imported::Duplicate { existing });
        }
        let taken: bool = tx
            .query_row("SELECT 1 FROM evidence WHERE evidence_id = ?1", [&c.evidence_id], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        if taken {
            drop(tx);
            let reason = format!("evidence_id {} ya existe con otro contenido", c.evidence_id);
            self.conn.execute(
                "INSERT INTO rejections (received_at, reason, original_json) VALUES (?1, ?2, ?3)",
                params![now_unix(), reason, record_json],
            )?;
            return Err(EvidenceError::Rejected(reason));
        }
        let previous: Option<(String, i64)> = tx
            .query_row(
                "SELECT evidence_id, version FROM evidence WHERE source = ?1 AND source_locator = ?2
                 ORDER BY version DESC LIMIT 1",
                params![c.source, c.source_locator],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let version = match &previous {
            Some((_, v)) => v.checked_add(1).ok_or_else(|| EvidenceError::Rejected("demasiadas versiones".into()))?,
            None => 1,
        };
        let artifact_object = match &c.artifact {
            Some(bytes) => Some(Self::put_object(&objects, &c.content_sha256, bytes)?),
            None => None,
        };
        let supersedes = previous.map(|(id, _)| id);
        tx.execute(
            "INSERT INTO evidence (evidence_id, source, source_locator, event_at, acquired_at, stored_at,
                 content_sha256, artifact_object, sensitivity, completeness, request_id, execution_id, version,
                 supersedes, original_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                c.evidence_id,
                c.source,
                c.source_locator,
                c.event_at,
                c.acquired_at,
                now_unix(),
                c.content_sha256,
                artifact_object,
                c.sensitivity,
                c.completeness,
                c.request_id,
                c.execution_id,
                version,
                supersedes,
                record_json,
            ],
        )?;
        // The schema asserts both formats, so both parse; a record that still does not is stored with no time.
        tx.execute(
            "UPDATE evidence SET event_unix = ?2, acquired_unix = ?3 WHERE evidence_id = ?1",
            params![
                c.evidence_id,
                c.event_at.as_deref().and_then(|e| instant(e, false)),
                instant(&c.acquired_at, false).unwrap_or(0)
            ],
        )?;
        tx.commit()?;
        Ok(Imported::Stored { evidence_id: c.evidence_id, version, supersedes })
    }

/// Writes the artifact under its hash (a temporary name, then a rename), unless the same bytes are there.
fn put_object(objects: &Path, sha256: &str, bytes: &[u8]) -> Result<String, EvidenceError> {
        let path = objects.join(&sha256[..2]).join(sha256);
        if !path.exists() {
            let dir = path.parent().expect("an object has a folder");
            std::fs::create_dir_all(dir)?;
            let tmp = dir.join(format!("{sha256}.tmp"));
            std::fs::write(&tmp, bytes)?;
            std::fs::rename(&tmp, &path)?;
        }
        Ok(format!("{}/{}", &sha256[..2], sha256))
    }
}

struct Checked {
    evidence_id: String,
    source: String,
    source_locator: String,
    event_at: Option<String>,
    acquired_at: String,
    content_sha256: String,
    sensitivity: String,
    completeness: String,
    request_id: String,
    execution_id: String,
    artifact: Option<Vec<u8>>,
}

/// A store made before the time columns existed gets them, filled from the records' own times.
fn migrate_times(conn: &Connection) -> Result<(), EvidenceError> {
    let has: bool = conn
        .prepare("SELECT 1 FROM pragma_table_info('evidence') WHERE name = 'event_unix'")?
        .exists([])?;
    if has {
        return Ok(());
    }
    conn.execute_batch(
        "ALTER TABLE evidence ADD COLUMN event_unix INTEGER;
         ALTER TABLE evidence ADD COLUMN acquired_unix INTEGER NOT NULL DEFAULT 0;",
    )?;
    let rows: Vec<(String, Option<String>, String)> = conn
        .prepare("SELECT evidence_id, event_at, acquired_at FROM evidence")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (id, event, acquired) in rows {
        conn.execute(
            "UPDATE evidence SET event_unix = ?2, acquired_unix = ?3 WHERE evidence_id = ?1",
            params![id, event.as_deref().and_then(|e| instant(e, false)), instant(&acquired, false).unwrap_or(0)],
        )?;
    }
    Ok(())
}

/// The validator of `evidence-record.v1`, formats asserted, no network.
fn record_validator() -> Validator {
    let schema: Value = serde_json::from_str(EVIDENCE_RECORD_SCHEMA).expect("the vendored schema is JSON");
    jsonschema::options()
        .with_draft(Draft::Draft202012)
        .should_validate_formats(true)
        .offline()
        .build(&schema)
        .expect("the vendored schema compiles")
}

/// `relative` resolved under `dir`, refused when it is absolute or climbs out with `..`.
fn inside(dir: &Path, relative: &str) -> Result<PathBuf, String> {
    let rel = Path::new(relative);
    if rel.components().any(|c| !matches!(c, Component::Normal(_))) {
        return Err(format!("la ruta del artefacto «{relative}» sale de la carpeta de entrega"));
    }
    Ok(dir.join(rel))
}

fn hex_sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_secs()).ok())
        .unwrap_or(0)
}
