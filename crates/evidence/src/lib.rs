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
";

#[derive(Debug, thiserror::Error)]
pub enum EvidenceError {
    #[error("base de evidencias: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("carpeta de evidencias: {0}")]
    Io(#[from] std::io::Error),
    #[error("registro rechazado: {0}")]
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
