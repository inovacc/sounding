//! Local SQLite index: the durable record of what a scan read.
//!
//! A snapshot is persisted in one transaction, so a reader never sees a
//! repository half-replaced.

mod text;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub use text::{match_query, query_words, words};

use domain::origin::normalize_origin;
use domain::{CommitInfo, FileEntry, RefInfo, RefKind, RepoSnapshot, StashInfo};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum IndexError {
    #[error("sqlite operation failed")]
    Sqlite(#[from] rusqlite::Error),
    #[error("index schema version {found} is newer than this build supports ({supported})")]
    SchemaTooNew { found: i64, supported: i64 },
    #[error("repository {0} is not in the index")]
    UnknownRepository(String),
    #[error("embedding vector is empty or contains a non-finite value")]
    InvalidEmbedding,
    #[error("artifact {0} does not exist")]
    ArtifactNotFound(String),
    #[error("artifact content exceeds the 32 MiB limit")]
    ArtifactTooLarge,
    #[error("artifact {0} has invalid or corrupted content")]
    ArtifactCorrupt(String),
    #[error("artifact {id} changed: expected revision {expected}, current revision is {current}")]
    ArtifactConflict {
        id: String,
        expected: i64,
        current: i64,
    },
    #[error("artifact metadata is invalid")]
    InvalidArtifactMetadata,
    #[error("workstream due time does not fit in 64 bits")]
    WorkstreamOverflow,
}

const MAX_ARTIFACT_BYTES: usize = 32 * 1024 * 1024;

/// Metadata and first revision for a locally persisted Lumi artifact.
pub struct ArtifactInput<'a> {
    pub id: &'a str,
    pub workspace_id: &'a str,
    pub conversation_id: &'a str,
    pub message_id: &'a str,
    pub author: &'a str,
    pub mime_type: &'a str,
    pub filename: Option<&'a str>,
    pub content: &'a str,
    pub draft: bool,
    pub metadata_json: &'a str,
    pub audit_json: &'a str,
}

/// Current immutable revision and the artifact's stable association fields.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Artifact {
    pub id: String,
    pub workspace_id: String,
    pub conversation_id: String,
    pub message_id: String,
    pub author: String,
    pub mime_type: String,
    pub filename: Option<String>,
    pub checksum: String,
    pub current_revision: i64,
    pub draft: bool,
    pub metadata_json: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub content: String,
}

/// One immutable content revision, including the bounded audit metadata for its change.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ArtifactRevision {
    pub artifact_id: String,
    pub revision: i64,
    pub content: String,
    pub checksum: String,
    pub author: String,
    pub created_at: i64,
    pub audit_json: String,
}

/// Integrity and format checks for a stored artifact.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ArtifactValidation {
    pub artifact_id: String,
    pub revision: i64,
    pub valid: bool,
    pub reason: Option<String>,
}

/// Ordered migrations; entry `n` moves the schema from version `n` to `n + 1`.
const MIGRATIONS: &[&str] = &[
    r"
CREATE TABLE repositories (
    id          INTEGER PRIMARY KEY,
    root        TEXT NOT NULL UNIQUE,
    head        TEXT,
    head_ref    TEXT,
    commits_truncated INTEGER NOT NULL,
    scanned_at  INTEGER NOT NULL
);
CREATE TABLE commits (
    repo_id        INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    oid            TEXT NOT NULL,
    ord            INTEGER NOT NULL,
    parents        TEXT NOT NULL,
    author_name    TEXT NOT NULL,
    author_email   TEXT NOT NULL,
    author_time    INTEGER NOT NULL,
    committer_time INTEGER NOT NULL,
    summary        TEXT NOT NULL,
    PRIMARY KEY (repo_id, oid)
);
CREATE INDEX commits_by_ord ON commits(repo_id, ord);
CREATE TABLE refs (
    repo_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    name    TEXT NOT NULL,
    kind    TEXT NOT NULL,
    target  TEXT,
    PRIMARY KEY (repo_id, name)
);
CREATE TABLE files (
    repo_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    path    TEXT NOT NULL,
    size    INTEGER NOT NULL,
    blob    TEXT NOT NULL,
    PRIMARY KEY (repo_id, path)
);
",
    r"
CREATE TABLE knowledge (
    repo_id      INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    doc          TEXT NOT NULL,
    markdown     TEXT NOT NULL,
    head         TEXT,
    model        TEXT NOT NULL,
    generated_at INTEGER NOT NULL,
    PRIMARY KEY (repo_id, doc)
);
",
    r"
CREATE TABLE knowledge_graphs (
    repo_id      INTEGER PRIMARY KEY REFERENCES repositories(id) ON DELETE CASCADE,
    head         TEXT NOT NULL,
    graph_json   TEXT NOT NULL,
    generated_at INTEGER NOT NULL
);
CREATE TABLE knowledge_embeddings (
    repo_id      INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    node_id      TEXT NOT NULL,
    head         TEXT NOT NULL,
    model        TEXT NOT NULL,
    dimensions   INTEGER NOT NULL,
    vector       BLOB NOT NULL,
    PRIMARY KEY (repo_id, node_id)
);
CREATE INDEX knowledge_embeddings_by_head ON knowledge_embeddings(repo_id, head);
",
    r"
CREATE TABLE knowledge_vector_refs (
    repo_id    INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    head       TEXT NOT NULL,
    vector_id  TEXT NOT NULL,
    PRIMARY KEY (repo_id, head, vector_id)
);
CREATE INDEX knowledge_vector_refs_by_repo ON knowledge_vector_refs(repo_id, head);
",
    r"
CREATE TABLE upload_rows (
    id             INTEGER PRIMARY KEY,
    at             INTEGER NOT NULL,
    provider       TEXT NOT NULL,
    model          TEXT NOT NULL,
    route          TEXT NOT NULL,
    bytes          INTEGER NOT NULL,
    sha256         TEXT NOT NULL,
    kinds          TEXT NOT NULL,
    status         TEXT NOT NULL,
    outcome        TEXT,
    response_bytes INTEGER,
    duration_ms    INTEGER
);
",
    r"
CREATE TABLE security_events (
    id    INTEGER PRIMARY KEY,
    at    TEXT NOT NULL,
    event TEXT NOT NULL
);
",
    // Organizar, slice 1: what identifies a repository as one copy of a project. dirty_count and stash_count are
    // NULL until a scan with this version reads them (NULL means unknown, never zero); nested_in is the indexed
    // repository whose working tree holds this one.
    r"
ALTER TABLE repositories ADD COLUMN origin TEXT;
ALTER TABLE repositories ADD COLUMN origin_key TEXT;
ALTER TABLE repositories ADD COLUMN root_commit TEXT;
ALTER TABLE repositories ADD COLUMN dirty_count INTEGER;
ALTER TABLE repositories ADD COLUMN stash_count INTEGER;
ALTER TABLE repositories ADD COLUMN nested_in INTEGER REFERENCES repositories(id) ON DELETE SET NULL;
CREATE TABLE stashes (
    repo_id INTEGER NOT NULL REFERENCES repositories(id) ON DELETE CASCADE,
    idx     INTEGER NOT NULL,
    oid     TEXT NOT NULL,
    message TEXT NOT NULL,
    PRIMARY KEY (repo_id, idx)
);
CREATE INDEX repositories_by_origin_key ON repositories(origin_key);
",
    // Organizar: a fingerprint of each copy's uncommitted changes (R-6, R-8), so identical changes on two copies are
    // told apart from different ones. NULL when clean, unreadable or never read.
    r"
ALTER TABLE repositories ADD COLUMN dirty_hash TEXT;
",
    // Organizar: the state of a repository the reader could not open (a `.git` without HEAD, a gitfile into a
    // missing gitdir) is recorded instead of dropped, and a linked worktree is told apart. linked_worktree is NULL
    // until a scan with this version reads it.
    r"
ALTER TABLE repositories ADD COLUMN linked_worktree INTEGER;
CREATE TABLE unreadable_repositories (
    root    TEXT PRIMARY KEY,
    state   TEXT NOT NULL,
    detail  TEXT NOT NULL,
    objects INTEGER NOT NULL,
    seen_at INTEGER NOT NULL
);
",
    // Organizar slice 3 (R-19, R-20): the destinations Sounding owns and the journal of the apply step, one row per
    // (destination, project, step) so an interrupted apply resumes and a finished one is told apart from a started one.
    r"
CREATE TABLE organize_destinations (
    dest       TEXT PRIMARY KEY,
    format     INTEGER NOT NULL,
    created_at TEXT NOT NULL
);
CREATE TABLE organize_journal (
    dest        TEXT NOT NULL,
    project     TEXT NOT NULL,
    step        TEXT NOT NULL,
    status      TEXT NOT NULL,
    detail      TEXT NOT NULL DEFAULT '',
    error       TEXT,
    started_at  TEXT NOT NULL,
    finished_at TEXT,
    PRIMARY KEY (dest, project, step)
);
",
    // Organizar: one row per running apply (a part `I/N` of a parallel run, or `1/1`), so the window shows any apply,
    // whoever started it (the command line or Lumi): how many of its projects are through, and where it is now.
    // updated_at is a heartbeat; a row whose heartbeat stopped without finished_at is an apply that was killed.
    r"
CREATE TABLE organize_runs (
    id          INTEGER PRIMARY KEY,
    dest        TEXT NOT NULL,
    part        TEXT NOT NULL,
    total       INTEGER NOT NULL,
    done        INTEGER NOT NULL DEFAULT 0,
    failed      INTEGER NOT NULL DEFAULT 0,
    project     TEXT,
    step        TEXT,
    started_at  TEXT NOT NULL,
    updated_at  TEXT NOT NULL,
    finished_at TEXT
);
",
    // Organizar: the person's own organizations live under a root of their choosing instead of the destination
    // (operator, 2026-11-13).
    r"
CREATE TABLE organize_homes (
    org  TEXT PRIMARY KEY COLLATE NOCASE,
    root TEXT NOT NULL
);
",
    // The person's own values (their account, their clients' names): kept in their index, never in the product's
    // code (operator, 2026-11-14: personal information seen in the app).
    r"
CREATE TABLE settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
",
    // Lumi rich-chat artifacts: stable identity plus immutable, checksummed revisions (spec/28 R-28.11).
    r"
CREATE TABLE lumi_artifacts (
    id                TEXT PRIMARY KEY,
    workspace_id      TEXT NOT NULL,
    conversation_id   TEXT NOT NULL,
    message_id        TEXT NOT NULL,
    author            TEXT NOT NULL,
    mime_type         TEXT NOT NULL,
    filename          TEXT,
    current_revision  INTEGER NOT NULL CHECK (current_revision >= 1),
    draft             INTEGER NOT NULL CHECK (draft IN (0, 1)),
    metadata_json     TEXT NOT NULL,
    created_at        INTEGER NOT NULL,
    updated_at        INTEGER NOT NULL
);
CREATE INDEX lumi_artifacts_by_conversation ON lumi_artifacts(conversation_id, created_at);
CREATE TABLE lumi_artifact_revisions (
    artifact_id  TEXT NOT NULL REFERENCES lumi_artifacts(id) ON DELETE CASCADE,
    revision    INTEGER NOT NULL CHECK (revision >= 1),
    content     TEXT NOT NULL,
    checksum    TEXT NOT NULL,
    author      TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    audit_json  TEXT NOT NULL,
    PRIMARY KEY (artifact_id, revision)
);
",
    // The strings of the indexed files: the words of each distinct content (see `text`).
    text::MIGRATION,
    // Workstreams: what `sounding feature` opens, with the time its creator estimated. Reopening a branch is a new
    // row; a closed row keeps its estimate (operator, 2026-12-16).
    r"
CREATE TABLE workstreams (
    id            INTEGER PRIMARY KEY,
    repo          TEXT NOT NULL,
    branch        TEXT NOT NULL,
    owner         TEXT NOT NULL,
    opened        INTEGER NOT NULL,
    estimate_secs INTEGER NOT NULL,
    due           INTEGER NOT NULL,
    closed        INTEGER,
    how           TEXT
);
CREATE INDEX workstreams_by_branch ON workstreams(repo, branch);
",
];

/// The account Organizar puts a repository with no `origin` under ([`Index::setting`]).
pub const SETTING_OWNER_WITHOUT_ORIGIN: &str = "owner_without_origin";
/// The names that mark a repository as a client's, comma-separated ([`Index::setting`]).
pub const SETTING_CLIENT_NAMES: &str = "client_names";
/// The folder that is the one place of every repository, `<destination>\<org>\<repo>` ([`Index::setting`]).
pub const SETTING_DESTINATION: &str = "destination";
/// The folder of the repositories in use, `<workspace>\<org>\<repo>` (`B:\platform`); a copy there is the canonical one
/// before any other ([`Index::setting`]).
pub const SETTING_WORKSPACE: &str = "workspace";
/// The harness sessions the person keeps, as JSON ([`Index::setting`]): name, folder, harness and arguments of each.
pub const SETTING_SESSIONS: &str = "sessions";

/// The per-user folder of the app's data (index, paired agents, instance id).
const APP_DIR: &str = "Sounding";
/// The folder's name before the product was renamed (operator, 2026-10-26). Deprecated: the
/// move in [`default_path`] is removed on 2026-11-26.
const LEGACY_APP_DIR: &str = "d-coder";

/// The per-user index location: `%LOCALAPPDATA%\Sounding\index.sqlite`, or
/// `./Sounding/index.sqlite` when that variable is unset.
///
/// When only the folder of the old name exists, it is moved to the new name first, so the index,
/// the paired agents and the instance id carry over; if it cannot be moved (another copy of the
/// app holds it open), the old folder is used as it is.
pub fn default_path() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map_or_else(|| std::path::PathBuf::from("."), std::path::PathBuf::from);
    let dir = base.join(APP_DIR);
    let legacy = base.join(LEGACY_APP_DIR);
    if !dir.exists() && legacy.is_dir() {
        match std::fs::rename(&legacy, &dir) {
            Ok(()) => eprintln!(
                "moved {} to {} (deprecated folder name)",
                legacy.display(),
                dir.display()
            ),
            Err(e) => {
                eprintln!(
                    "{} could not be moved ({e}); using it as it is",
                    legacy.display()
                );
                return legacy.join("index.sqlite");
            }
        }
    }
    dir.join("index.sqlite")
}

fn workstream_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Workstream> {
    Ok(Workstream {
        id: r.get(0)?,
        repo: r.get(1)?,
        branch: r.get(2)?,
        owner: r.get(3)?,
        opened: r.get(4)?,
        estimate_secs: r.get(5)?,
        due: r.get(6)?,
        closed: r.get(7)?,
        how: r.get(8)?,
    })
}

/// A workstream: a branch and its folder opened with an estimate.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Workstream {
    pub id: i64,
    pub repo: String,
    pub branch: String,
    pub owner: String,
    pub opened: i64,
    pub estimate_secs: i64,
    pub due: i64,
    pub closed: Option<i64>,
    pub how: Option<String>,
}

/// Summary row for one indexed repository.
#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct RepositoryRow {
    pub id: i64,
    pub root: String,
    pub head: Option<String>,
    pub head_ref: Option<String>,
    pub commits: i64,
    pub files: i64,
    pub commits_truncated: bool,
    pub scanned_at: i64,
    /// The `origin` URL as configured, which can carry credentials: not for display.
    pub origin: Option<String>,
    /// The project identity of `origin` ([`domain::origin::normalize_origin`]); `None` without a usable origin.
    pub origin_key: Option<String>,
    /// The oldest parentless commit reachable from HEAD; `None` when it could not be told.
    pub root_commit: Option<String>,
    /// Uncommitted files; `None` when never read (a row scanned by an older version, or an unreadable tree).
    pub dirty_count: Option<u32>,
    /// Fingerprint of the uncommitted changes ([`domain::RepoSnapshot::dirty_hash`]); `None` when clean, unreadable or
    /// never read.
    pub dirty_hash: Option<String>,
    /// Stash entries; `None` when never read.
    pub stash_count: Option<u32>,
    /// The indexed repository whose working tree contains this one (submodule, vendored copy, linked worktree).
    pub nested_in: Option<i64>,
    /// A linked worktree; `None` when never read.
    pub linked_worktree: Option<bool>,
}

/// A folder with a `.git` that was recorded with its state instead of being indexed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct UnreadableRow {
    pub root: String,
    pub state: domain::UnreadableState,
    pub detail: String,
    pub objects: u64,
    /// When a scan last recorded it, Unix seconds.
    pub seen_at: i64,
}

/// One apply run (or one part `I/N` of a parallel run), as `organize_runs` records it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RunRow {
    pub id: i64,
    pub dest: String,
    pub part: String,
    pub total: i64,
    pub done: i64,
    pub failed: i64,
    pub project: Option<String>,
    pub step: Option<String>,
    pub started_at: String,
    pub updated_at: String,
    pub finished_at: Option<String>,
}

/// One step of Organizar's apply, as the journal records it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct JournalRow {
    pub dest: String,
    pub project: String,
    pub step: String,
    /// `started`, `done` or `failed`.
    pub status: String,
    pub detail: String,
    pub error: Option<String>,
    pub started_at: String,
    pub finished_at: Option<String>,
}

/// A commit's place in the history graph: what Organizar needs to compare two copies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitNode {
    pub oid: String,
    pub parents: Vec<String>,
    pub committer_time: i64,
}

/// A knowledge-base document Lumi wrote about a repository, as kept in the index.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct KnowledgeDoc {
    /// Which document: `overview`, `history`, `c4-context`, `c4-container`, `c4-component`.
    pub doc: String,
    pub markdown: String,
    /// The HEAD it was written from.
    pub head: Option<String>,
    pub model: String,
    /// Seconds since the Unix epoch.
    pub generated_at: i64,
}

/// A commit whose summary contains the query, or whose id starts with it.
#[derive(Debug, Clone, serde::Serialize)]
pub struct CommitHit {
    pub repo_id: i64,
    pub oid: String,
    pub summary: String,
    pub author_name: String,
    pub author_time: i64,
}

/// A HEAD-tree file whose path contains the query.
#[derive(Debug, Clone, serde::Serialize)]
pub struct FileHit {
    pub repo_id: i64,
    pub path: String,
    pub size: i64,
}

/// An embedding vector kept only in Sounding's local SQLite index.
#[derive(Debug, Clone)]
pub struct KnowledgeEmbedding {
    pub node_id: String,
    pub model: String,
    pub vector: Vec<f32>,
}

/// A request about to leave the machine, as its upload row is committed before it is sent (Lumi spec `08`
/// section 4.2): evidence only, never the body.
#[derive(Debug, Clone)]
pub struct UploadStart<'a> {
    pub provider: &'a str,
    pub model: &'a str,
    /// The path requested on the provider, without the host.
    pub route: &'a str,
    /// Length of the exact bytes sent.
    pub bytes: i64,
    /// SHA-256 of those bytes, lowercase hex.
    pub sha256: &'a str,
    /// The data kinds the request carries, comma-separated codes.
    pub kinds: &'a str,
}

/// An upload row as kept: `status` is `committed` until the request ends, then `completed`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct UploadRow {
    pub id: i64,
    /// Milliseconds since the Unix epoch, when the row was committed.
    pub at: i64,
    pub provider: String,
    pub model: String,
    pub route: String,
    pub bytes: i64,
    pub sha256: String,
    pub kinds: String,
    pub status: String,
    /// `http_<status>`, `timeout` or `unreachable`; none while `committed`.
    pub outcome: Option<String>,
    pub response_bytes: Option<i64>,
    pub duration_ms: Option<i64>,
}

/// `q` as a LIKE operand matched literally, with `\` as the escape character.
fn like_literal(q: &str) -> String {
    q.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// A path compared the way Windows does: separators as `/`, no trailing one, lowercase.
fn path_key(path: &str) -> String {
    path.replace('\\', "/").trim_end_matches('/').to_lowercase()
}

/// `child` is inside the folder `parent`: a whole folder name, not a shared text prefix.
fn is_under(child: &str, parent: &str) -> bool {
    child.len() > parent.len()
        && child.starts_with(parent)
        && child.as_bytes().get(parent.len()) == Some(&b'/')
}

/// Sets `nested_in` for the repository just saved at `root` and for every indexed repository inside its
/// working tree: the repository whose root is the longest folder above it (a submodule, a vendored copy, a
/// linked worktree). Only those can change when `root` is saved, so a scan of a whole disk stays linear.
fn relink_nested(tx: &rusqlite::Transaction<'_>, id: i64, root: &str) -> Result<(), IndexError> {
    let all: Vec<(i64, String)> = tx
        .prepare("SELECT id, root FROM repositories")?
        .query_map([], |r| Ok((r.get(0)?, path_key(&r.get::<_, String>(1)?))))?
        .collect::<Result<_, _>>()?;
    let saved = path_key(root);
    for (repo, key) in all
        .iter()
        .filter(|(repo, key)| *repo == id || is_under(key, &saved))
    {
        let parent = all
            .iter()
            .filter(|(other, other_key)| other != repo && is_under(key, other_key))
            .max_by_key(|(_, other_key)| other_key.len())
            .map(|(other, _)| *other);
        tx.execute(
            "UPDATE repositories SET nested_in = ?1 WHERE id = ?2",
            params![parent, repo],
        )?;
    }
    Ok(())
}

fn unix_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis() as i64)
}

fn artifact_checksum(content: &str) -> String {
    format!("{:x}", Sha256::digest(content.as_bytes()))
}

fn validate_artifact_text(content: &str, audit_json: &str) -> Result<(), IndexError> {
    if content.len() > MAX_ARTIFACT_BYTES {
        return Err(IndexError::ArtifactTooLarge);
    }
    if audit_json.len() > 16 * 1024
        || serde_json::from_str::<serde_json::Value>(audit_json).is_err()
    {
        return Err(IndexError::InvalidArtifactMetadata);
    }
    Ok(())
}

fn validate_artifact_input(input: &ArtifactInput<'_>) -> Result<(), IndexError> {
    validate_artifact_text(input.content, input.audit_json)?;
    if input.id.is_empty()
        || input.id.len() > 128
        || input.workspace_id.is_empty()
        || input.workspace_id.len() > 256
        || input.conversation_id.is_empty()
        || input.conversation_id.len() > 256
        || input.message_id.is_empty()
        || input.message_id.len() > 256
        || input.author.is_empty()
        || input.author.len() > 128
        || input.mime_type.is_empty()
        || input.mime_type.len() > 128
        || input.filename.is_some_and(|name| name.len() > 1024)
        || input.metadata_json.len() > 64 * 1024
        || serde_json::from_str::<serde_json::Value>(input.metadata_json).is_err()
    {
        return Err(IndexError::InvalidArtifactMetadata);
    }
    Ok(())
}

fn load_artifact(conn: &Connection, id: &str) -> Result<Option<Artifact>, IndexError> {
    let row = conn
        .query_row(
            "SELECT a.id, a.workspace_id, a.conversation_id, a.message_id, a.author, a.mime_type,
                    a.filename, a.current_revision, a.draft, a.metadata_json, a.created_at,
                    a.updated_at, r.content, r.checksum
             FROM lumi_artifacts a
             JOIN lumi_artifact_revisions r
               ON r.artifact_id = a.id AND r.revision = a.current_revision
             WHERE a.id = ?1",
            [id],
            |row| {
                Ok(Artifact {
                    id: row.get(0)?,
                    workspace_id: row.get(1)?,
                    conversation_id: row.get(2)?,
                    message_id: row.get(3)?,
                    author: row.get(4)?,
                    mime_type: row.get(5)?,
                    filename: row.get(6)?,
                    current_revision: row.get(7)?,
                    draft: row.get(8)?,
                    metadata_json: row.get(9)?,
                    created_at: row.get(10)?,
                    updated_at: row.get(11)?,
                    content: row.get(12)?,
                    checksum: row.get(13)?,
                })
            },
        )
        .optional()?;
    if let Some(artifact) = row {
        if artifact.content.len() > MAX_ARTIFACT_BYTES
            || artifact_checksum(&artifact.content) != artifact.checksum
        {
            return Err(IndexError::ArtifactCorrupt(id.to_owned()));
        }
        Ok(Some(artifact))
    } else {
        Ok(None)
    }
}

pub struct Index {
    conn: Connection,
}

impl Index {
    /// Opens (creating if needed) the index at `path` and applies pending migrations.
    ///
    /// # Errors
    /// Fails when the file cannot be opened or its schema is newer than this build.
    pub fn open(path: &Path) -> Result<Self, IndexError> {
        Self::init(Connection::open(path)?)
    }

    /// An index that lives only in memory, for tests.
    ///
    /// # Errors
    /// Fails only if SQLite cannot allocate the database.
    pub fn open_in_memory() -> Result<Self, IndexError> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Self, IndexError> {
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        // The app keeps one connection and the upload rows open their own: a write waits for the other's instead of
        // failing at once.
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        let mut index = Self { conn };
        index.migrate()?;
        Ok(index)
    }

    fn migrate(&mut self) -> Result<(), IndexError> {
        let supported = MIGRATIONS.len() as i64;
        let found: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |r| r.get(0))?;
        if found > supported {
            return Err(IndexError::SchemaTooNew { found, supported });
        }
        for (version, sql) in MIGRATIONS.iter().enumerate().skip(found as usize) {
            let tx = self.conn.transaction()?;
            tx.execute_batch(sql)?;
            tx.pragma_update(None, "user_version", version as i64 + 1)?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Creates an artifact and its first immutable, checksummed revision in one transaction.
    pub fn create_artifact(&mut self, input: &ArtifactInput<'_>) -> Result<Artifact, IndexError> {
        validate_artifact_input(input)?;
        let now = unix_millis();
        let checksum = artifact_checksum(input.content);
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO lumi_artifacts
             (id, workspace_id, conversation_id, message_id, author, mime_type, filename,
              current_revision, draft, metadata_json, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8, ?9, ?10, ?10)",
            params![
                input.id,
                input.workspace_id,
                input.conversation_id,
                input.message_id,
                input.author,
                input.mime_type,
                input.filename,
                input.draft,
                input.metadata_json,
                now,
            ],
        )?;
        tx.execute(
            "INSERT INTO lumi_artifact_revisions
             (artifact_id, revision, content, checksum, author, created_at, audit_json)
             VALUES (?1, 1, ?2, ?3, ?4, ?5, ?6)",
            params![
                input.id,
                input.content,
                checksum,
                input.author,
                now,
                input.audit_json
            ],
        )?;
        let artifact = load_artifact(&tx, input.id)?
            .ok_or_else(|| IndexError::ArtifactNotFound(input.id.to_owned()))?;
        tx.commit()?;
        Ok(artifact)
    }

    /// Reads the current revision after checking its stored checksum.
    pub fn artifact(&self, id: &str) -> Result<Option<Artifact>, IndexError> {
        load_artifact(&self.conn, id)
    }

    /// Appends a new revision only when the caller's expected revision is current.
    pub fn update_artifact(
        &mut self,
        id: &str,
        expected_revision: i64,
        author: &str,
        content: &str,
        audit_json: &str,
    ) -> Result<Artifact, IndexError> {
        validate_artifact_text(content, audit_json)?;
        let now = unix_millis();
        let checksum = artifact_checksum(content);
        let tx = self.conn.transaction()?;
        let current: Option<i64> = tx
            .query_row(
                "SELECT current_revision FROM lumi_artifacts WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?;
        let Some(current) = current else {
            return Err(IndexError::ArtifactNotFound(id.to_owned()));
        };
        if current != expected_revision {
            return Err(IndexError::ArtifactConflict {
                id: id.to_owned(),
                expected: expected_revision,
                current,
            });
        }
        let revision = current + 1;
        tx.execute(
            "INSERT INTO lumi_artifact_revisions
             (artifact_id, revision, content, checksum, author, created_at, audit_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![id, revision, content, checksum, author, now, audit_json],
        )?;
        tx.execute(
            "UPDATE lumi_artifacts SET current_revision = ?2, author = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, revision, author, now],
        )?;
        let artifact =
            load_artifact(&tx, id)?.ok_or_else(|| IndexError::ArtifactNotFound(id.to_owned()))?;
        tx.commit()?;
        Ok(artifact)
    }

    /// Applies a UTF-8 byte-range patch as a new immutable revision.
    pub fn patch_artifact(
        &mut self,
        id: &str,
        expected_revision: i64,
        author: &str,
        start_byte: usize,
        delete_bytes: usize,
        insert: &str,
    ) -> Result<Artifact, IndexError> {
        let current = self
            .artifact(id)?
            .ok_or_else(|| IndexError::ArtifactNotFound(id.to_owned()))?;
        if current.current_revision != expected_revision {
            return Err(IndexError::ArtifactConflict {
                id: id.to_owned(),
                expected: expected_revision,
                current: current.current_revision,
            });
        }
        let end_byte = start_byte.saturating_add(delete_bytes);
        if start_byte > current.content.len()
            || end_byte > current.content.len()
            || !current.content.is_char_boundary(start_byte)
            || !current.content.is_char_boundary(end_byte)
        {
            return Err(IndexError::InvalidArtifactMetadata);
        }
        let mut content = current.content;
        content.replace_range(start_byte..end_byte, insert);
        let audit = serde_json::json!({
            "action": "patch",
            "start_byte": start_byte,
            "delete_bytes": delete_bytes,
        })
        .to_string();
        self.update_artifact(id, expected_revision, author, &content, &audit)
    }

    /// Loads a historical revision and verifies its checksum.
    pub fn artifact_revision(
        &self,
        id: &str,
        revision: i64,
    ) -> Result<Option<ArtifactRevision>, IndexError> {
        let row = self
            .conn
            .query_row(
                "SELECT artifact_id, revision, content, checksum, author, created_at, audit_json
                 FROM lumi_artifact_revisions WHERE artifact_id = ?1 AND revision = ?2",
                params![id, revision],
                |row| {
                    Ok(ArtifactRevision {
                        artifact_id: row.get(0)?,
                        revision: row.get(1)?,
                        content: row.get(2)?,
                        checksum: row.get(3)?,
                        author: row.get(4)?,
                        created_at: row.get(5)?,
                        audit_json: row.get(6)?,
                    })
                },
            )
            .optional()?;
        match row {
            Some(revision) if artifact_checksum(&revision.content) == revision.checksum => {
                Ok(Some(revision))
            }
            Some(_) => Err(IndexError::ArtifactCorrupt(id.to_owned())),
            None => Ok(None),
        }
    }

    /// Creates a new current revision from a prior one; existing history is never overwritten.
    pub fn restore_artifact(
        &mut self,
        id: &str,
        expected_revision: i64,
        restore_revision: i64,
        author: &str,
    ) -> Result<Artifact, IndexError> {
        let historical = self
            .artifact_revision(id, restore_revision)?
            .ok_or_else(|| IndexError::ArtifactNotFound(format!("{id}@{restore_revision}")))?;
        let audit = serde_json::json!({
            "action": "restore",
            "revision": restore_revision,
        })
        .to_string();
        self.update_artifact(id, expected_revision, author, &historical.content, &audit)
    }

    /// Validates JSON artifacts and checks the current revision's integrity checksum.
    pub fn validate_artifact(&self, id: &str) -> Result<ArtifactValidation, IndexError> {
        let artifact = self
            .artifact(id)?
            .ok_or_else(|| IndexError::ArtifactNotFound(id.to_owned()))?;
        let json_type =
            artifact.mime_type == "application/json" || artifact.mime_type.ends_with("+json");
        let json_valid =
            !json_type || serde_json::from_str::<serde_json::Value>(&artifact.content).is_ok();
        Ok(ArtifactValidation {
            artifact_id: artifact.id,
            revision: artifact.current_revision,
            valid: json_valid,
            reason: (!json_valid).then(|| "El contenido no es JSON válido.".to_owned()),
        })
    }

    /// Returns two integrity-checked revisions for a deterministic UI comparison.
    pub fn compare_artifact(
        &self,
        id: &str,
        left_revision: i64,
        right_revision: i64,
    ) -> Result<(ArtifactRevision, ArtifactRevision), IndexError> {
        let left = self
            .artifact_revision(id, left_revision)?
            .ok_or_else(|| IndexError::ArtifactNotFound(format!("{id}@{left_revision}")))?;
        let right = self
            .artifact_revision(id, right_revision)?
            .ok_or_else(|| IndexError::ArtifactNotFound(format!("{id}@{right_revision}")))?;
        Ok((left, right))
    }

    /// Commits the upload row of a request before it is sent; its id.
    ///
    /// # Errors
    /// Fails on any SQLite error; the request must then not be sent.
    pub fn commit_upload(&self, u: &UploadStart<'_>) -> Result<i64, IndexError> {
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis() as i64);
        self.conn.execute(
            "INSERT INTO upload_rows (at, provider, model, route, bytes, sha256, kinds, status)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'committed')",
            params![at, u.provider, u.model, u.route, u.bytes, u.sha256, u.kinds],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Completes upload row `id` with the request's outcome, the response's size and the duration.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn complete_upload(
        &self,
        id: i64,
        outcome: &str,
        response_bytes: Option<i64>,
        duration_ms: i64,
    ) -> Result<(), IndexError> {
        self.conn.execute(
            "UPDATE upload_rows SET status = 'completed', outcome = ?2, response_bytes = ?3, duration_ms = ?4
             WHERE id = ?1",
            params![id, outcome, response_bytes, duration_ms],
        )?;
        Ok(())
    }

    /// The latest `limit` upload rows, newest first.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn uploads(&self, limit: i64) -> Result<Vec<UploadRow>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, at, provider, model, route, bytes, sha256, kinds, status, outcome, response_bytes, duration_ms
             FROM upload_rows ORDER BY id DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map([limit], |r| {
            Ok(UploadRow {
                id: r.get(0)?,
                at: r.get(1)?,
                provider: r.get(2)?,
                model: r.get(3)?,
                route: r.get(4)?,
                bytes: r.get(5)?,
                sha256: r.get(6)?,
                kinds: r.get(7)?,
                status: r.get(8)?,
                outcome: r.get(9)?,
                response_bytes: r.get(10)?,
                duration_ms: r.get(11)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Appends a security event of Lumi's gate (spec `19` section 5.5): its time, RFC 3339 UTC, and its JSON, which
    /// never holds the PIN or anything derived from it.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn add_security_event(&self, at: &str, event: &str) -> Result<(), IndexError> {
        self.conn.execute(
            "INSERT INTO security_events (at, event) VALUES (?1, ?2)",
            params![at, event],
        )?;
        Ok(())
    }

    /// The latest `limit` security events' JSON, newest first.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn security_events(&self, limit: i64) -> Result<Vec<String>, IndexError> {
        let mut stmt = self
            .conn
            .prepare("SELECT event FROM security_events ORDER BY id DESC LIMIT ?1")?;
        let rows = stmt.query_map([limit], |r| r.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Replaces everything recorded for `snap.root` with `snap`, atomically.
    ///
    /// # Errors
    /// Fails on any SQLite error; the previous record is then left intact.
    pub fn save_snapshot(&mut self, snap: &RepoSnapshot) -> Result<i64, IndexError> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        let root = snap.root.to_string_lossy();
        let origin_key = snap
            .origin
            .as_deref()
            .and_then(normalize_origin)
            .map(|k| k.key);
        let tx = self.conn.transaction()?;
        let id: i64 = tx.query_row(
            "INSERT INTO repositories (root, head, head_ref, commits_truncated, scanned_at,
                 origin, origin_key, root_commit, dirty_count, stash_count, dirty_hash, linked_worktree)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
             ON CONFLICT(root) DO UPDATE SET head = excluded.head, head_ref = excluded.head_ref,
                 commits_truncated = excluded.commits_truncated, scanned_at = excluded.scanned_at,
                 origin = excluded.origin, origin_key = excluded.origin_key,
                 root_commit = excluded.root_commit, dirty_count = excluded.dirty_count,
                 stash_count = excluded.stash_count, dirty_hash = excluded.dirty_hash,
                 linked_worktree = excluded.linked_worktree
             RETURNING id",
            params![
                root,
                snap.head,
                snap.head_ref,
                snap.commits_truncated,
                now,
                snap.origin,
                origin_key,
                snap.root_commit,
                snap.dirty_count,
                snap.stash_count(),
                snap.dirty_hash,
                snap.linked_worktree
            ],
            |r| r.get(0),
        )?;
        tx.execute(
            "DELETE FROM unreadable_repositories WHERE root = ?1",
            [&*root],
        )?;
        for table in ["commits", "refs", "files", "stashes"] {
            tx.execute(&format!("DELETE FROM {table} WHERE repo_id = ?1"), [id])?;
        }
        {
            let mut stmt = tx.prepare(
                "INSERT INTO commits (repo_id, oid, ord, parents, author_name, author_email,
                     author_time, committer_time, summary)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for (ord, c) in snap.commits.iter().enumerate() {
                stmt.execute(params![
                    id,
                    c.id,
                    ord as i64,
                    c.parents.join(" "),
                    c.author_name,
                    c.author_email,
                    c.author_time,
                    c.committer_time,
                    c.summary
                ])?;
            }
            let mut stmt = tx.prepare(
                "INSERT INTO refs (repo_id, name, kind, target) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for r in &snap.refs {
                stmt.execute(params![id, r.name, r.kind.as_str(), r.target])?;
            }
            let mut stmt = tx
                .prepare("INSERT INTO files (repo_id, path, size, blob) VALUES (?1, ?2, ?3, ?4)")?;
            for f in &snap.files {
                stmt.execute(params![id, f.path, f.size as i64, f.blob_id])?;
            }
            let mut stmt = tx.prepare(
                "INSERT INTO stashes (repo_id, idx, oid, message) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for st in snap.stashes.iter().flatten() {
                stmt.execute(params![id, st.index as i64, st.oid, st.message])?;
            }
        }
        relink_nested(&tx, id, &root)?;
        tx.commit()?;
        Ok(id)
    }

    /// Registers a new open workstream of `branch` in `repo`: who opened it, when (seconds since 1970) and the
    /// estimate in seconds; it is due at `opened + estimate_secs`. A branch opened again is a new row.
    ///
    /// # Errors
    /// Fails when the due time overflows or on any SQLite error.
    pub fn open_workstream(
        &mut self,
        repo: &str,
        branch: &str,
        owner: &str,
        opened: i64,
        estimate_secs: i64,
    ) -> Result<i64, IndexError> {
        let due = opened
            .checked_add(estimate_secs)
            .ok_or(IndexError::WorkstreamOverflow)?;
        self.conn.execute(
            "INSERT INTO workstreams (repo, branch, owner, opened, estimate_secs, due)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![repo, branch, owner, opened, estimate_secs, due],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Closes the open workstreams of `branch` in `repo` at `closed` with `how`; returns how many were open.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn close_workstreams(
        &mut self,
        repo: &str,
        branch: &str,
        closed: i64,
        how: &str,
    ) -> Result<usize, IndexError> {
        Ok(self.conn.execute(
            "UPDATE workstreams SET closed = ?3, how = ?4
             WHERE repo = ?1 AND branch = ?2 AND closed IS NULL",
            params![repo, branch, closed, how],
        )?)
    }

    /// The open workstreams, of `repo` when given, oldest first.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn open_workstreams(&self, repo: Option<&str>) -> Result<Vec<Workstream>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, repo, branch, owner, opened, estimate_secs, due, closed, how
             FROM workstreams WHERE closed IS NULL AND (?1 IS NULL OR repo = ?1) ORDER BY opened, id",
        )?;
        let rows = stmt
            .query_map([repo], workstream_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Every workstream of `repo`, open and closed, oldest first.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn workstream_history(&self, repo: &str) -> Result<Vec<Workstream>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, repo, branch, owner, opened, estimate_secs, due, closed, how
             FROM workstreams WHERE repo = ?1 ORDER BY id",
        )?;
        let rows = stmt
            .query_map([repo], workstream_from_row)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    /// Every indexed repository, ordered by root.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn repositories(&self) -> Result<Vec<RepositoryRow>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.root, r.head, r.head_ref, r.commits_truncated, r.scanned_at,
                    (SELECT COUNT(*) FROM commits c WHERE c.repo_id = r.id),
                    (SELECT COUNT(*) FROM files f WHERE f.repo_id = r.id),
                    r.origin, r.origin_key, r.root_commit, r.dirty_count, r.stash_count, r.nested_in, r.dirty_hash, r.linked_worktree
             FROM repositories r ORDER BY r.root",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(RepositoryRow {
                id: r.get(0)?,
                root: r.get(1)?,
                head: r.get(2)?,
                head_ref: r.get(3)?,
                commits_truncated: r.get(4)?,
                scanned_at: r.get(5)?,
                commits: r.get(6)?,
                files: r.get(7)?,
                origin: r.get(8)?,
                origin_key: r.get(9)?,
                root_commit: r.get(10)?,
                dirty_count: r.get(11)?,
                stash_count: r.get(12)?,
                nested_in: r.get(13)?,
                dirty_hash: r.get(14)?,
                linked_worktree: r.get::<_, Option<i64>>(15)?.map(|v| v != 0),
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Records a folder whose `.git` could not be read, with what was found, replacing an earlier record of it.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn record_unreadable(&self, root: &str, u: &domain::Unreadable) -> Result<(), IndexError> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64);
        self.conn.execute(
            "INSERT INTO unreadable_repositories (root, state, detail, objects, seen_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(root) DO UPDATE SET state = excluded.state, detail = excluded.detail,
                 objects = excluded.objects, seen_at = excluded.seen_at",
            params![root, u.state.as_str(), u.detail, u.objects as i64, now],
        )?;
        Ok(())
    }

    /// Every recorded unreadable folder, ordered by root.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn unreadable(&self) -> Result<Vec<UnreadableRow>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT root, state, detail, objects, seen_at FROM unreadable_repositories ORDER BY root",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(UnreadableRow {
                root: r.get(0)?,
                state: domain::UnreadableState::parse(&r.get::<_, String>(1)?),
                detail: r.get(2)?,
                objects: r.get::<_, i64>(3)?.max(0) as u64,
                seen_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The stash entries recorded for a repository, newest first.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn stashes(&self, repo_id: i64) -> Result<Vec<StashInfo>, IndexError> {
        let mut stmt = self
            .conn
            .prepare("SELECT idx, oid, message FROM stashes WHERE repo_id = ?1 ORDER BY idx")?;
        let rows = stmt.query_map([repo_id], |r| {
            Ok(StashInfo {
                index: r.get::<_, i64>(0)? as usize,
                oid: r.get(1)?,
                message: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Whether the repository recorded at `root` (as stored) has stashes nobody could read; `false` without a row.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn stashes_unknown(&self, root: &str) -> Result<bool, IndexError> {
        Ok(self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM repositories WHERE root = ?1 AND stash_count IS NULL)",
            [root],
            |r| r.get(0),
        )?)
    }

    /// Every indexed commit of a repository as a graph node, without the author and summary text.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn commit_graph(&self, repo_id: i64) -> Result<Vec<CommitNode>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT oid, parents, committer_time FROM commits WHERE repo_id = ?1 ORDER BY ord",
        )?;
        let rows = stmt.query_map([repo_id], |r| {
            let parents: String = r.get(1)?;
            Ok(CommitNode {
                oid: r.get(0)?,
                parents: parents.split_whitespace().map(str::to_owned).collect(),
                committer_time: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Id of the repository recorded at `root`.
    ///
    /// # Errors
    /// [`IndexError::UnknownRepository`] when it was never scanned.
    pub fn repository_id(&self, root: &str) -> Result<i64, IndexError> {
        self.conn
            .query_row("SELECT id FROM repositories WHERE root = ?1", [root], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or_else(|| IndexError::UnknownRepository(root.to_owned()))
    }

    /// Root path recorded for repository `id`. Only roots that a scan
    /// recorded can be returned, which is what bounds the app's file access.
    ///
    /// # Errors
    /// [`IndexError::UnknownRepository`] when no repository has that id.
    pub fn repository_root(&self, id: i64) -> Result<String, IndexError> {
        self.conn
            .query_row("SELECT root FROM repositories WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or_else(|| IndexError::UnknownRepository(id.to_string()))
    }

    /// The knowledge-base documents generated for a repository.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn knowledge(&self, repo_id: i64) -> Result<Vec<KnowledgeDoc>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT doc, markdown, head, model, generated_at FROM knowledge WHERE repo_id = ?1 ORDER BY doc",
        )?;
        let rows = stmt.query_map([repo_id], |r| {
            Ok(KnowledgeDoc {
                doc: r.get(0)?,
                markdown: r.get(1)?,
                head: r.get(2)?,
                model: r.get(3)?,
                generated_at: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Keeps `doc` for a repository, replacing an earlier version of it.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn save_knowledge(&self, repo_id: i64, doc: &KnowledgeDoc) -> Result<(), IndexError> {
        self.conn.execute(
            "INSERT INTO knowledge (repo_id, doc, markdown, head, model, generated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(repo_id, doc) DO UPDATE SET markdown = excluded.markdown, head = excluded.head,
             model = excluded.model, generated_at = excluded.generated_at",
            params![repo_id, doc.doc, doc.markdown, doc.head, doc.model, doc.generated_at],
        )?;
        Ok(())
    }

    /// Loads the parsed source graph only when it describes the repository's current HEAD.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn knowledge_graph(&self, repo_id: i64, head: &str) -> Result<Option<String>, IndexError> {
        self.conn
            .query_row(
                "SELECT graph_json FROM knowledge_graphs WHERE repo_id = ?1 AND head = ?2",
                params![repo_id, head],
                |row| row.get(0),
            )
            .optional()
            .map_err(Into::into)
    }

    /// Replaces the local graph for a repository at the stated HEAD.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn save_knowledge_graph(
        &self,
        repo_id: i64,
        head: &str,
        graph_json: &str,
        generated_at: i64,
    ) -> Result<(), IndexError> {
        self.conn.execute(
            "INSERT INTO knowledge_graphs (repo_id, head, graph_json, generated_at) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(repo_id) DO UPDATE SET head = excluded.head, graph_json = excluded.graph_json,
             generated_at = excluded.generated_at",
            params![repo_id, head, graph_json, generated_at],
        )?;
        Ok(())
    }

    /// Replaces the local embeddings for one repository snapshot in a single transaction.
    ///
    /// # Errors
    /// Fails on invalid vectors or any SQLite error.
    pub fn replace_knowledge_embeddings(
        &mut self,
        repo_id: i64,
        head: &str,
        embeddings: &[KnowledgeEmbedding],
    ) -> Result<(), IndexError> {
        if embeddings
            .iter()
            .any(|e| e.vector.is_empty() || e.vector.iter().any(|value| !value.is_finite()))
        {
            return Err(IndexError::InvalidEmbedding);
        }
        if let Some(first) = embeddings.first()
            && embeddings.iter().any(|embedding| {
                embedding.model != first.model || embedding.vector.len() != first.vector.len()
            })
        {
            return Err(IndexError::InvalidEmbedding);
        }
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM knowledge_embeddings WHERE repo_id = ?1",
            [repo_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO knowledge_embeddings (repo_id, node_id, head, model, dimensions, vector)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for embedding in embeddings {
                let bytes: Vec<u8> = embedding
                    .vector
                    .iter()
                    .flat_map(|value| value.to_le_bytes())
                    .collect();
                stmt.execute(params![
                    repo_id,
                    embedding.node_id,
                    head,
                    embedding.model,
                    embedding.vector.len() as i64,
                    bytes
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Reads vectors matching the exact current repository snapshot.
    ///
    /// # Errors
    /// Fails on any SQLite error or corrupt stored vector.
    pub fn knowledge_embeddings(
        &self,
        repo_id: i64,
        head: &str,
    ) -> Result<Vec<KnowledgeEmbedding>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT node_id, model, dimensions, vector FROM knowledge_embeddings
             WHERE repo_id = ?1 AND head = ?2 ORDER BY node_id",
        )?;
        let rows = stmt.query_map(params![repo_id, head], |row| {
            let node_id = row.get(0)?;
            let model = row.get(1)?;
            let dimensions: i64 = row.get(2)?;
            let bytes: Vec<u8> = row.get(3)?;
            let expected_bytes = usize::try_from(dimensions)
                .ok()
                .and_then(|dimensions| dimensions.checked_mul(4));
            if expected_bytes != Some(bytes.len()) || dimensions <= 0 {
                return Err(rusqlite::Error::InvalidQuery);
            }
            let vector = bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|chunk| f32::from_le_bytes(*chunk))
                .collect();
            Ok(KnowledgeEmbedding {
                node_id,
                model,
                vector,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Lists platform vector IDs recorded for a repository, excluding the active HEAD.
    /// These are synchronization references only; vector values and source text stay in the platform.
    pub fn obsolete_knowledge_vector_ids(
        &self,
        repo_id: i64,
        active_head: &str,
    ) -> Result<Vec<String>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT vector_id FROM knowledge_vector_refs WHERE repo_id = ?1 AND head != ?2 ORDER BY vector_id",
        )?;
        let rows = stmt.query_map(params![repo_id, active_head], |row| row.get(0))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Records current platform vector IDs locally for later stale-vector cleanup.
    pub fn save_knowledge_vector_ids(
        &mut self,
        repo_id: i64,
        head: &str,
        vector_ids: &[String],
    ) -> Result<(), IndexError> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM knowledge_vector_refs WHERE repo_id = ?1 AND head = ?2",
            params![repo_id, head],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO knowledge_vector_refs (repo_id, head, vector_id) VALUES (?1, ?2, ?3)",
            )?;
            for vector_id in vector_ids {
                stmt.execute(params![repo_id, head, vector_id])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Forgets old remote IDs after the platform confirms their deletion.
    pub fn clear_obsolete_knowledge_vector_ids(
        &mut self,
        repo_id: i64,
        active_head: &str,
    ) -> Result<(), IndexError> {
        self.conn.execute(
            "DELETE FROM knowledge_vector_refs WHERE repo_id = ?1 AND head != ?2",
            params![repo_id, active_head],
        )?;
        Ok(())
    }

    /// A page of commits, newest first in walk order.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn commits(
        &self,
        repo_id: i64,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<CommitInfo>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT oid, parents, author_name, author_email, author_time, committer_time, summary
             FROM commits WHERE repo_id = ?1 ORDER BY ord LIMIT ?2 OFFSET ?3",
        )?;
        let rows = stmt.query_map(params![repo_id, limit, offset], |r| {
            let parents: String = r.get(1)?;
            Ok(CommitInfo {
                id: r.get(0)?,
                parents: parents.split_whitespace().map(str::to_owned).collect(),
                author_name: r.get(2)?,
                author_email: r.get(3)?,
                author_time: r.get(4)?,
                committer_time: r.get(5)?,
                summary: r.get(6)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Files of the indexed HEAD tree, ordered by path.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn files(&self, repo_id: i64) -> Result<Vec<FileEntry>, IndexError> {
        let mut stmt = self
            .conn
            .prepare("SELECT path, size, blob FROM files WHERE repo_id = ?1 ORDER BY path")?;
        let rows = stmt.query_map([repo_id], |r| {
            Ok(FileEntry {
                path: r.get(0)?,
                size: r.get::<_, i64>(1)? as u64,
                blob_id: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Every indexed file as `(repo_id, path, blob)`, repository by repository (the table's key order, so nothing is
    /// sorted and nothing is held): what a pass over all the code reads, such as the synergy analysis.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn for_each_file(&self, f: &mut dyn FnMut(i64, &str, &str)) -> Result<(), IndexError> {
        let mut stmt = self
            .conn
            .prepare("SELECT repo_id, path, blob FROM files ORDER BY repo_id, path")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let id: i64 = r.get(0)?;
            let path: String = r.get(1)?;
            let blob: String = r.get(2)?;
            f(id, &path, &blob);
        }
        Ok(())
    }

    /// Forgets a repository and everything recorded for it; the repository on disk is untouched.
    /// Returns whether it was in the index.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn remove_repository(&self, id: i64) -> Result<bool, IndexError> {
        Ok(self
            .conn
            .execute("DELETE FROM repositories WHERE id = ?1", [id])?
            > 0)
    }

    /// Commits across every repository whose summary contains `q` (case-insensitive
    /// for ASCII) or whose id starts with it, newest first.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn search_commits(&self, q: &str, limit: i64) -> Result<Vec<CommitHit>, IndexError> {
        let lit = like_literal(q);
        let mut stmt = self.conn.prepare(
            "SELECT repo_id, oid, summary, author_name, author_time FROM commits
             WHERE summary LIKE '%' || ?1 || '%' ESCAPE '\\' OR oid LIKE ?1 || '%' ESCAPE '\\'
             ORDER BY author_time DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![lit, limit], |r| {
            Ok(CommitHit {
                repo_id: r.get(0)?,
                oid: r.get(1)?,
                summary: r.get(2)?,
                author_name: r.get(3)?,
                author_time: r.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// HEAD-tree files across every repository whose path contains `q`, shortest path first.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn search_files(&self, q: &str, limit: i64) -> Result<Vec<FileHit>, IndexError> {
        let lit = like_literal(q);
        let mut stmt = self.conn.prepare(
            "SELECT repo_id, path, size FROM files
             WHERE path LIKE '%' || ?1 || '%' ESCAPE '\\'
             ORDER BY length(path), path LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![lit, limit], |r| {
            Ok(FileHit {
                repo_id: r.get(0)?,
                path: r.get(1)?,
                size: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// HEAD-tree files whose name (the last component of the path) is `name`, without regard to ASCII case, as
    /// `(repo_id, path)`. It reads only the `(repo_id, path)` key, not the rows (BUG-140).
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn files_by_name(&self, name: &str) -> Result<Vec<(i64, String)>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT repo_id, path FROM files
             WHERE path LIKE ?1 ESCAPE '\\' OR path LIKE '%/' || ?1 ESCAPE '\\'",
        )?;
        let rows = stmt.query_map([like_literal(name)], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Registers `dest` as a destination tree Sounding writes (R-20); the date of the first registration stays.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn register_destination(&self, dest: &str, now: &str) -> Result<(), IndexError> {
        self.conn.execute(
            "INSERT INTO organize_destinations (dest, format, created_at) VALUES (?1, 1, ?2)
             ON CONFLICT(dest) DO NOTHING",
            params![dest, now],
        )?;
        Ok(())
    }

    /// Whether `dest` was registered as a destination.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn destination_registered(&self, dest: &str) -> Result<bool, IndexError> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM organize_destinations WHERE dest = ?1",
                [dest],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// Records that a step is about to run (or runs again): status `started`, before anything is written.
    ///
    /// # Errors
    /// Fails on any SQLite error; the step must then not run.
    pub fn journal_start(
        &self,
        dest: &str,
        project: &str,
        step: &str,
        now: &str,
    ) -> Result<(), IndexError> {
        self.conn.execute(
            "INSERT INTO organize_journal (dest, project, step, status, started_at)
             VALUES (?1, ?2, ?3, 'started', ?4)
             ON CONFLICT(dest, project, step) DO UPDATE SET status = 'started', detail = '', error = NULL,
                 started_at = excluded.started_at, finished_at = NULL",
            params![dest, project, step, now],
        )?;
        Ok(())
    }

    /// Records how a step ended: `done` with a detail, or `failed` with the error.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn journal_finish(
        &self,
        dest: &str,
        project: &str,
        step: &str,
        outcome: Result<&str, &str>,
        now: &str,
    ) -> Result<(), IndexError> {
        let (status, detail, error) = match outcome {
            Ok(detail) => ("done", detail, None),
            Err(error) => ("failed", "", Some(error)),
        };
        self.conn.execute(
            "UPDATE organize_journal SET status = ?4, detail = ?5, error = ?6, finished_at = ?7
             WHERE dest = ?1 AND project = ?2 AND step = ?3",
            params![dest, project, step, status, detail, error, now],
        )?;
        Ok(())
    }

    /// The journal rows of a destination, optionally of one project, in the order the steps started.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn journal(
        &self,
        dest: &str,
        project: Option<&str>,
    ) -> Result<Vec<JournalRow>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT dest, project, step, status, detail, error, started_at, finished_at
             FROM organize_journal WHERE dest = ?1 AND (?2 IS NULL OR project = ?2)
             ORDER BY started_at, rowid",
        )?;
        let rows = stmt.query_map(params![dest, project], |r| {
            Ok(JournalRow {
                dest: r.get(0)?,
                project: r.get(1)?,
                step: r.get(2)?,
                status: r.get(3)?,
                detail: r.get(4)?,
                error: r.get(5)?,
                started_at: r.get(6)?,
                finished_at: r.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The organizations that live under a root of their own (`org`, `root`), by organization.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn homes(&self) -> Result<Vec<(String, String)>, IndexError> {
        let mut stmt = self
            .conn
            .prepare("SELECT org, root FROM organize_homes ORDER BY org")?;
        let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Puts each of `orgs` under `root` (replacing the root an organization had); an empty `root` removes them.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn set_homes(&self, root: &str, orgs: &[String]) -> Result<(), IndexError> {
        for org in orgs {
            if root.is_empty() {
                self.conn
                    .execute("DELETE FROM organize_homes WHERE org = ?1", [org])?;
            } else {
                self.conn.execute(
                    "INSERT INTO organize_homes (org, root) VALUES (?1, ?2)
                     ON CONFLICT(org) DO UPDATE SET root = excluded.root",
                    params![org, root],
                )?;
            }
        }
        Ok(())
    }

    /// The person's value for `key` (one of the `SETTING_*` keys), when they set one.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn setting(&self, key: &str) -> Result<Option<String>, IndexError> {
        Ok(self
            .conn
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |r| {
                r.get(0)
            })
            .optional()?)
    }

    /// Sets `key` to `value`; an empty `value` removes it.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), IndexError> {
        let value = value.trim();
        if value.is_empty() {
            self.conn
                .execute("DELETE FROM settings WHERE key = ?1", [key])?;
        } else {
            self.conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )?;
        }
        Ok(())
    }

    /// [`Self::set_setting`] for several keys at once: all of them are written, or none.
    ///
    /// # Errors
    /// Fails on any SQLite error, and then nothing is written.
    pub fn set_settings(&self, pairs: &[(&str, &str)]) -> Result<(), IndexError> {
        let tx = self.conn.unchecked_transaction()?;
        for (key, value) in pairs {
            self.set_setting(key, value)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// The file this index lives in; `None` in memory.
    pub fn path(&self) -> Option<String> {
        self.conn
            .path()
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
    }

    /// Records the start of an apply run (or a part `I/N` of one) with the projects it will write; its id.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn run_start(
        &self,
        dest: &str,
        part: &str,
        total: i64,
        now: &str,
    ) -> Result<i64, IndexError> {
        self.conn.execute(
            "INSERT INTO organize_runs (dest, part, total, started_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
            params![dest, part, total, now],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Where run `id` is now: the project and step it is on (`step` empty between steps). Also a heartbeat.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn run_at(&self, id: i64, project: &str, step: &str, now: &str) -> Result<(), IndexError> {
        self.conn.execute(
            "UPDATE organize_runs SET project = ?2, step = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, project, step, now],
        )?;
        Ok(())
    }

    /// One project of run `id` ended, done or failed.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn run_project_end(&self, id: i64, failed: bool, now: &str) -> Result<(), IndexError> {
        self.conn.execute(
            "UPDATE organize_runs SET done = done + 1, failed = failed + ?2, updated_at = ?3 WHERE id = ?1",
            params![id, i64::from(failed), now],
        )?;
        Ok(())
    }

    /// The heartbeat of run `id`: it is still alive, even inside one long step.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn run_beat(&self, id: i64, now: &str) -> Result<(), IndexError> {
        self.conn.execute(
            "UPDATE organize_runs SET updated_at = ?2 WHERE id = ?1 AND finished_at IS NULL",
            params![id, now],
        )?;
        Ok(())
    }

    /// Run `id` ended (finished, stopped or failed before its end).
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn run_finish(&self, id: i64, now: &str) -> Result<(), IndexError> {
        self.conn.execute(
            "UPDATE organize_runs SET finished_at = ?2, updated_at = ?2, step = NULL WHERE id = ?1",
            params![id, now],
        )?;
        Ok(())
    }

    /// The runs that are not finished plus those that finished at or after `since`, newest first, at most `limit`.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn runs(&self, since: &str, limit: i64) -> Result<Vec<RunRow>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, dest, part, total, done, failed, project, step, started_at, updated_at, finished_at
             FROM organize_runs WHERE finished_at IS NULL OR finished_at >= ?1
             ORDER BY id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![since, limit], |r| {
            Ok(RunRow {
                id: r.get(0)?,
                dest: r.get(1)?,
                part: r.get(2)?,
                total: r.get(3)?,
                done: r.get(4)?,
                failed: r.get(5)?,
                project: r.get(6)?,
                step: r.get(7)?,
                started_at: r.get(8)?,
                updated_at: r.get(9)?,
                finished_at: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The journal status of one step, `None` when it never started.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn journal_status(
        &self,
        dest: &str,
        project: &str,
        step: &str,
    ) -> Result<Option<String>, IndexError> {
        Ok(self
            .conn
            .query_row(
                "SELECT status FROM organize_journal WHERE dest = ?1 AND project = ?2 AND step = ?3",
                params![dest, project, step],
                |r| r.get(0),
            )
            .optional()?)
    }

    /// References recorded for a repository, ordered by name.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn refs(&self, repo_id: i64) -> Result<Vec<RefInfo>, IndexError> {
        let mut stmt = self
            .conn
            .prepare("SELECT name, kind, target FROM refs WHERE repo_id = ?1 ORDER BY name")?;
        let rows = stmt.query_map([repo_id], |r| {
            Ok(RefInfo {
                name: r.get(0)?,
                kind: RefKind::parse(&r.get::<_, String>(1)?),
                target: r.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn workstreams_open_close_and_list_round_trip() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let a = idx.open_workstream("o/r", "feat/a", "ana", 1_000, 3_600)?;
        let b = idx.open_workstream("o/r", "fix/b", "beto", 2_000, 60)?;
        idx.open_workstream("o/other", "feat/a", "ana", 3_000, 60)?;
        assert_ne!(a, b);
        let mine = idx.open_workstreams(Some("o/r"))?;
        assert_eq!(mine.len(), 2);
        assert_eq!(mine[0].branch, "feat/a");
        assert_eq!(mine[0].owner, "ana");
        assert_eq!(mine[0].due, 4_600, "due = opened + estimate");
        assert_eq!(mine[0].closed, None);
        assert_eq!(idx.open_workstreams(None)?.len(), 3);
        assert_eq!(idx.close_workstreams("o/r", "feat/a", 5_000, "done")?, 1);
        let left = idx.open_workstreams(Some("o/r"))?;
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].branch, "fix/b");
        assert_eq!(
            idx.close_workstreams("o/r", "feat/a", 6_000, "merged")?,
            0,
            "nothing open is left to close"
        );
        Ok(())
    }

    #[test]
    fn reopening_a_branch_is_a_new_row_and_keeps_the_old_estimate() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let first = idx.open_workstream("o/r", "feat/a", "ana", 1_000, 3_600)?;
        idx.close_workstreams("o/r", "feat/a", 2_000, "done")?;
        let second = idx.open_workstream("o/r", "feat/a", "ana", 9_000, 120)?;
        assert_ne!(first, second);
        let open = idx.open_workstreams(Some("o/r"))?;
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].id, second);
        assert_eq!(open[0].estimate_secs, 120);
        let (est, how): (i64, Option<String>) = idx.conn.query_row(
            "SELECT estimate_secs, how FROM workstreams WHERE id = ?1",
            [first],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        assert_eq!(est, 3_600, "the closed row keeps its estimate");
        assert_eq!(how.as_deref(), Some("done"));
        Ok(())
    }

    #[test]
    fn a_due_time_that_overflows_is_refused() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        assert!(idx.open_workstream("o/r", "b", "x", i64::MAX, 1).is_err());
        assert!(idx.open_workstream("o/r", "b", "x", 1, i64::MAX).is_err());
        assert!(idx.open_workstream("o/r", "b", "x", 0, i64::MAX).is_ok());
        Ok(())
    }

    #[test]
    fn the_previous_schema_opens_and_gains_the_workstreams_table()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("sounding-index-ws-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("old.sqlite");
        let previous = MIGRATIONS.len() - 1;
        {
            let conn = Connection::open(&path)?;
            for sql in &MIGRATIONS[..previous] {
                conn.execute_batch(sql)?;
            }
            conn.pragma_update(None, "user_version", previous as i64)?;
            conn.execute(
                "INSERT INTO repositories (root, head, head_ref, commits_truncated, scanned_at)
                 VALUES ('C:/old/repo', 'abc', 'refs/heads/main', 0, 5)",
                [],
            )?;
        }
        let mut idx = Index::open(&path)?;
        assert_eq!(idx.repositories()?.len(), 1, "the old row survives");
        assert!(idx.open_workstreams(None)?.is_empty());
        idx.open_workstream("o/r", "feat/a", "ana", 10, 60)?;
        assert_eq!(idx.open_workstreams(None)?.len(), 1);
        drop(idx);
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    fn snap(head: &str, n: usize) -> RepoSnapshot {
        RepoSnapshot {
            root: PathBuf::from("C:/repo"),
            head: Some(head.to_owned()),
            head_ref: Some("refs/heads/main".to_owned()),
            refs: vec![RefInfo {
                name: "refs/heads/main".to_owned(),
                kind: RefKind::LocalBranch,
                target: Some(head.to_owned()),
            }],
            files: vec![FileEntry {
                path: "src/a.rs".to_owned(),
                size: 3,
                blob_id: "b".to_owned(),
            }],
            commits: (0..n)
                .map(|i| CommitInfo {
                    id: format!("c{i}"),
                    parents: vec![format!("c{}", i + 1)],
                    author_name: "A".to_owned(),
                    author_email: "a@x".to_owned(),
                    author_time: i as i64,
                    committer_time: i as i64,
                    summary: format!("commit {i}"),
                })
                .collect(),
            commits_truncated: false,
            cut_points: 0,
            origin: None,
            root_commit: None,
            dirty_count: None,
            dirty_hash: None,
            stashes: Some(Vec::new()),
            linked_worktree: false,
        }
    }

    #[test]
    fn several_settings_are_written_together_or_not_at_all() -> Result<(), IndexError> {
        let idx = Index::open_in_memory()?;
        idx.set_settings(&[
            (SETTING_DESTINATION, r"D:\repos"),
            (SETTING_WORKSPACE, r"B:\platform"),
        ])?;
        assert_eq!(
            idx.setting(SETTING_DESTINATION)?.as_deref(),
            Some(r"D:\repos")
        );
        assert_eq!(
            idx.setting(SETTING_WORKSPACE)?.as_deref(),
            Some(r"B:\platform")
        );
        // The second write fails (a trigger refuses it): the first one is rolled back with it.
        idx.conn.execute_batch(
            "CREATE TEMP TRIGGER refuse_insert BEFORE INSERT ON settings WHEN NEW.key = 'workspace' BEGIN SELECT RAISE(ABORT, 'no'); END;
             CREATE TEMP TRIGGER refuse_update BEFORE UPDATE ON settings WHEN NEW.key = 'workspace' BEGIN SELECT RAISE(ABORT, 'no'); END;",
        )?;
        assert!(
            idx.set_settings(&[
                (SETTING_DESTINATION, r"E:\other"),
                (SETTING_WORKSPACE, r"E:\work")
            ])
            .is_err()
        );
        assert_eq!(
            idx.setting(SETTING_DESTINATION)?.as_deref(),
            Some(r"D:\repos")
        );
        Ok(())
    }

    #[test]
    fn a_setting_is_kept_replaced_and_removed_by_an_empty_value() -> Result<(), IndexError> {
        let idx = Index::open_in_memory()?;
        assert_eq!(idx.setting(SETTING_OWNER_WITHOUT_ORIGIN)?, None);
        idx.set_setting(SETTING_OWNER_WITHOUT_ORIGIN, " someone ")?;
        assert_eq!(
            idx.setting(SETTING_OWNER_WITHOUT_ORIGIN)?.as_deref(),
            Some("someone")
        );
        idx.set_setting(SETTING_OWNER_WITHOUT_ORIGIN, "other")?;
        assert_eq!(
            idx.setting(SETTING_OWNER_WITHOUT_ORIGIN)?.as_deref(),
            Some("other")
        );
        assert_eq!(idx.setting(SETTING_CLIENT_NAMES)?, None);
        idx.set_setting(SETTING_OWNER_WITHOUT_ORIGIN, "")?;
        assert_eq!(idx.setting(SETTING_OWNER_WITHOUT_ORIGIN)?, None);
        Ok(())
    }

    #[test]
    fn artifacts_keep_identity_revision_history_and_restore_as_a_new_revision()
    -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let first = idx.create_artifact(&ArtifactInput {
            id: "artifact-1",
            workspace_id: "sounding-local",
            conversation_id: "conversation-1",
            message_id: "message-1",
            author: "assistant",
            mime_type: "text/markdown",
            filename: Some("report.md"),
            content: "# First revision",
            draft: true,
            metadata_json: "{}",
            audit_json: "{\"action\":\"create\"}",
        })?;
        assert_eq!(first.current_revision, 1);
        assert_eq!(first.author, "assistant");
        assert_eq!(first.filename.as_deref(), Some("report.md"));
        assert_eq!(first.content, "# First revision");

        let second = idx.update_artifact(
            "artifact-1",
            1,
            "person",
            "# Edited revision",
            "{\"action\":\"edit\"}",
        )?;
        assert_eq!(second.current_revision, 2);
        assert_eq!(
            idx.artifact_revision("artifact-1", 1)?.unwrap().content,
            "# First revision"
        );

        let stale = idx.update_artifact("artifact-1", 1, "person", "stale edit", "{}");
        assert!(matches!(stale, Err(IndexError::ArtifactConflict { .. })));

        let restored = idx.restore_artifact("artifact-1", 2, 1, "person")?;
        assert_eq!(restored.current_revision, 3);
        assert_eq!(restored.content, "# First revision");
        assert_eq!(restored.conversation_id, "conversation-1");
        assert_eq!(restored.message_id, "message-1");
        let (old, current) = idx.compare_artifact("artifact-1", 1, 3)?;
        assert_eq!(old.content, "# First revision");
        assert_eq!(current.checksum, restored.checksum);
        let patched = idx.patch_artifact("artifact-1", 3, "person", 2, 5, "Second")?;
        assert_eq!(patched.current_revision, 4);
        assert_eq!(patched.content, "# Second revision");
        assert!(idx.validate_artifact("artifact-1")?.valid);
        Ok(())
    }

    #[test]
    fn artifacts_survive_index_reopen_and_invalid_json_is_reported()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir =
            std::env::temp_dir().join(format!("sounding-artifact-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("index.sqlite");
        {
            let mut idx = Index::open(&path)?;
            idx.create_artifact(&ArtifactInput {
                id: "persistent-json",
                workspace_id: "sounding-local",
                conversation_id: "conversation-2",
                message_id: "message-7",
                author: "assistant",
                mime_type: "application/json",
                filename: Some("report.json"),
                content: "{not json}",
                draft: false,
                metadata_json: "{}",
                audit_json: "{\"action\":\"create\"}",
            })?;
        }
        let idx = Index::open(&path)?;
        let artifact = idx.artifact("persistent-json")?.unwrap();
        assert_eq!(artifact.content, "{not json}");
        assert_eq!(artifact.current_revision, 1);
        let validation = idx.validate_artifact("persistent-json")?;
        assert!(!validation.valid);
        assert!(validation.reason.as_deref().unwrap().contains("JSON"));
        drop(idx);
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    fn rescan_replaces_previous_record() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let first = idx.save_snapshot(&snap("c0", 5))?;
        let second = idx.save_snapshot(&snap("c0", 2))?;
        assert_eq!(first, second, "same root keeps its id");
        assert_eq!(idx.commits(first, 0, 100)?.len(), 2);
        let ids: Vec<_> = idx
            .commits(first, 0, 100)?
            .into_iter()
            .map(|c| c.id)
            .collect();
        assert_eq!(ids, ["c0", "c1"], "walk order preserved");
        assert_eq!(idx.repositories()?.len(), 1);
        Ok(())
    }

    #[test]
    fn reopening_does_not_rerun_migrations() -> Result<(), Box<dyn std::error::Error>> {
        let dir = std::env::temp_dir().join(format!("sounding-index-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("i.sqlite");
        {
            let mut idx = Index::open(&path)?;
            idx.save_snapshot(&snap("c0", 1))?;
        }
        let idx = Index::open(&path)?;
        assert_eq!(idx.repositories()?.len(), 1);
        drop(idx);
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    fn identified(root: &str, origin: Option<&str>) -> RepoSnapshot {
        let mut s = snap("c0", 3);
        s.root = PathBuf::from(root);
        s.origin = origin.map(str::to_owned);
        s.root_commit = Some("c2".to_owned());
        s.dirty_count = Some(4);
        s.stashes = Some(vec![
            StashInfo {
                index: 0,
                oid: "s0".to_owned(),
                message: "WIP on main".to_owned(),
            },
            StashInfo {
                index: 1,
                oid: "s1".to_owned(),
                message: "On dev: try".to_owned(),
            },
        ]);
        s
    }

    #[test]
    fn unknown_stashes_are_stored_as_unknown_not_as_none() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let id = idx.save_snapshot(&identified("C:/w/omni", None))?;
        assert!(!idx.stashes_unknown("C:/w/omni")?);
        let mut unread = identified("C:/w/omni", None);
        unread.stashes = None;
        assert_eq!(idx.save_snapshot(&unread)?, id);
        assert_eq!(idx.repositories()?[0].stash_count, None);
        assert!(idx.stashes(id)?.is_empty(), "no stash rows are left");
        assert!(idx.stashes_unknown("C:/w/omni")?);
        assert!(!idx.stashes_unknown("C:/w/other")?, "no row, nothing said");
        Ok(())
    }

    #[test]
    fn identity_is_stored_and_read_back() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let id = idx.save_snapshot(&identified(
            "C:/w/omni",
            Some("git@github.com:Inovacc/Omni.git"),
        ))?;
        let rows = idx.repositories()?;
        let row = &rows[0];
        assert_eq!(
            row.origin.as_deref(),
            Some("git@github.com:Inovacc/Omni.git")
        );
        assert_eq!(row.origin_key.as_deref(), Some("github:inovacc/omni"));
        assert_eq!(row.root_commit.as_deref(), Some("c2"));
        assert_eq!(row.dirty_count, Some(4));
        assert_eq!(row.stash_count, Some(2));
        assert_eq!(row.nested_in, None);
        let stashes = idx.stashes(id)?;
        assert_eq!(stashes.len(), 2);
        assert_eq!(stashes[1].message, "On dev: try");
        let graph = idx.commit_graph(id)?;
        assert_eq!(graph.len(), 3);
        assert_eq!(graph[0].oid, "c0");
        assert_eq!(graph[0].parents, ["c1"]);
        Ok(())
    }

    #[test]
    fn a_rescan_replaces_the_stashes_and_a_missing_origin_stays_none() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let id = idx.save_snapshot(&identified("C:/w/omni", Some("https://github.com/a/b")))?;
        let mut again = identified("C:/w/omni", None);
        again.stashes.iter_mut().for_each(|s| s.truncate(1));
        again.dirty_count = None;
        assert_eq!(idx.save_snapshot(&again)?, id);
        let row = idx.repositories()?.remove(0);
        assert_eq!((row.origin, row.origin_key), (None, None));
        assert_eq!(row.stash_count, Some(1));
        assert_eq!(row.dirty_count, None, "unknown stays unknown, not zero");
        assert_eq!(idx.stashes(id)?.len(), 1);
        Ok(())
    }

    #[test]
    fn the_dirty_hash_is_stored_and_a_rescan_replaces_it() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let mut s = identified("C:/a/repo", None);
        s.dirty_count = Some(2);
        s.dirty_hash = Some("abc123".to_owned());
        idx.save_snapshot(&s)?;
        assert_eq!(idx.repositories()?[0].dirty_hash.as_deref(), Some("abc123"));
        s.dirty_count = Some(0);
        s.dirty_hash = None;
        idx.save_snapshot(&s)?;
        assert_eq!(
            idx.repositories()?[0].dirty_hash,
            None,
            "clean again: no hash"
        );
        Ok(())
    }

    #[test]
    fn migration_from_the_previous_schema_keeps_rows_and_adds_the_columns()
    -> Result<(), Box<dyn std::error::Error>> {
        let dir =
            std::env::temp_dir().join(format!("sounding-index-migrate-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        let path = dir.join("old.sqlite");
        let previous = MIGRATIONS.len() - 2;
        {
            let conn = Connection::open(&path)?;
            for sql in &MIGRATIONS[..previous] {
                conn.execute_batch(sql)?;
            }
            conn.pragma_update(None, "user_version", previous as i64)?;
            conn.execute(
                "INSERT INTO repositories (root, head, head_ref, commits_truncated, scanned_at)
                 VALUES ('C:/old/repo', 'abc', 'refs/heads/main', 0, 5)",
                [],
            )?;
        }
        let idx = Index::open(&path)?;
        let rows = idx.repositories()?;
        assert_eq!(rows.len(), 1, "the old row survives");
        assert_eq!(rows[0].root, "C:/old/repo");
        assert_eq!(rows[0].head.as_deref(), Some("abc"));
        assert_eq!(rows[0].origin, None);
        assert_eq!(
            rows[0].dirty_count, None,
            "never read is unknown, not clean"
        );
        assert_eq!(rows[0].stash_count, None);
        assert_eq!(rows[0].nested_in, None);
        assert_eq!(rows[0].dirty_hash, None);
        assert!(idx.stashes(rows[0].id)?.is_empty());
        drop(idx);
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    fn nested_of(idx: &Index, root: &str) -> Result<Option<String>, IndexError> {
        let rows = idx.repositories()?;
        let Some(row) = rows.iter().find(|r| r.root == root) else {
            return Ok(Some("(row missing)".to_owned()));
        };
        Ok(row
            .nested_in
            .and_then(|id| rows.iter().find(|r| r.id == id).map(|r| r.root.clone())))
    }

    #[test]
    fn nesting_is_found_whichever_repository_is_indexed_first() -> Result<(), IndexError> {
        let roots = [
            "C:/w/warden",
            "C:/w/warden/crates",
            "C:/w/warden/crates/core",
            "C:/w/warden2",
        ];
        for order in [[0, 1, 2, 3], [3, 2, 1, 0], [2, 0, 3, 1], [1, 3, 2, 0]] {
            let mut idx = Index::open_in_memory()?;
            for i in order {
                idx.save_snapshot(&identified(roots[i], None))?;
            }
            assert_eq!(nested_of(&idx, roots[0])?, None, "{order:?}");
            assert_eq!(
                nested_of(&idx, roots[1])?.as_deref(),
                Some(roots[0]),
                "{order:?}"
            );
            assert_eq!(
                nested_of(&idx, roots[2])?.as_deref(),
                Some(roots[1]),
                "the nearest indexed parent wins: {order:?}"
            );
            assert_eq!(
                nested_of(&idx, roots[3])?,
                None,
                "warden2 only shares a text prefix with warden: {order:?}"
            );
        }
        Ok(())
    }

    #[test]
    fn forgetting_the_parent_unnests_the_child() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let parent = idx.save_snapshot(&identified("C:/w/warden", None))?;
        idx.save_snapshot(&identified("C:/w/warden/crates", None))?;
        assert!(nested_of(&idx, "C:/w/warden/crates")?.is_some());
        assert!(idx.remove_repository(parent)?);
        assert_eq!(nested_of(&idx, "C:/w/warden/crates")?, None);
        Ok(())
    }

    #[test]
    fn search_matches_literally() -> Result<(), IndexError> {
        let mut idx = Index::open_in_memory()?;
        let mut s = snap("h", 2);
        s.commits[0].summary = "fix 100% of cases".to_owned();
        s.commits[1].summary = "fix 1000 cases".to_owned();
        s.files[0].path = "src/a_b.rs".to_owned();
        idx.save_snapshot(&s)?;
        let hits = idx.search_commits("100%", 10)?;
        assert_eq!(hits.len(), 1, "% must not act as a wildcard");
        assert_eq!(hits[0].summary, "fix 100% of cases");
        assert_eq!(idx.search_commits("c1", 10)?.len(), 1, "id prefix");
        assert_eq!(idx.search_files("a_b", 10)?.len(), 1);
        assert_eq!(
            idx.search_files("axb", 10)?.len(),
            0,
            "_ must not act as a wildcard"
        );
        assert_eq!(
            idx.files_by_name("A_B.rs")?.len(),
            1,
            "the whole name, any case"
        );
        assert_eq!(idx.files_by_name("b.rs")?.len(), 0, "not the end of a name");
        assert_eq!(idx.files_by_name("axb.rs")?.len(), 0, "_ is literal");
        Ok(())
    }
}
