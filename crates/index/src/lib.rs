//! Local SQLite index: the durable record of what a scan read.
//!
//! A snapshot is persisted in one transaction, so a reader never sees a
//! repository half-replaced.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use domain::{CommitInfo, FileEntry, RefInfo, RefKind, RepoSnapshot};
use rusqlite::{Connection, OptionalExtension, params};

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
];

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

/// Summary row for one indexed repository.
#[derive(Debug, Clone, serde::Serialize)]
pub struct RepositoryRow {
    pub id: i64,
    pub root: String,
    pub head: Option<String>,
    pub head_ref: Option<String>,
    pub commits: i64,
    pub files: i64,
    pub commits_truncated: bool,
    pub scanned_at: i64,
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
        let tx = self.conn.transaction()?;
        let id: i64 = tx.query_row(
            "INSERT INTO repositories (root, head, head_ref, commits_truncated, scanned_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT(root) DO UPDATE SET head = excluded.head, head_ref = excluded.head_ref,
                 commits_truncated = excluded.commits_truncated, scanned_at = excluded.scanned_at
             RETURNING id",
            params![root, snap.head, snap.head_ref, snap.commits_truncated, now],
            |r| r.get(0),
        )?;
        for table in ["commits", "refs", "files"] {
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
        }
        tx.commit()?;
        Ok(id)
    }

    /// Every indexed repository, ordered by root.
    ///
    /// # Errors
    /// Fails on any SQLite error.
    pub fn repositories(&self) -> Result<Vec<RepositoryRow>, IndexError> {
        let mut stmt = self.conn.prepare(
            "SELECT r.id, r.root, r.head, r.head_ref, r.commits_truncated, r.scanned_at,
                    (SELECT COUNT(*) FROM commits c WHERE c.repo_id = r.id),
                    (SELECT COUNT(*) FROM files f WHERE f.repo_id = r.id)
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
        }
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
        Ok(())
    }
}
