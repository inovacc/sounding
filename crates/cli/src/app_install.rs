//! Signed NSIS installation entry point. Keep this before `Index::open`: opening the normal
//! index runs schema migrations, so the live database must be snapshotted first.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context as _, Result, bail};
use rusqlite::Connection;

const MAX_SETUP_BYTES: u64 = 1024 * 1024 * 1024;

// Must match `plugins.updater.pubkey` in crates/app/tauri.conf.json. It verifies the same
// signature Sounding's Tauri updater checks before installing an update.
const UPDATER_PUBKEY_B64: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEYxMzU4N0YzMkE2RTI0RkIKUldUN0pHNHE4NGMxOFl4ZjY0dVFlRW0rbENIOHd4QmpjMmxkeWQ1QjNaZ1VTeHFKYldoQzBIU3AK";

/// Verifies a local NSIS package, snapshots the current index, then opens the ordinary setup.
/// The app's existing `Index::open` migration chain runs on its next start.
pub(super) fn install(setup: &Path) -> Result<()> {
    if !cfg!(windows) {
        bail!("Sounding's NSIS installer is available on Windows only");
    }
    if !setup.is_file()
        || !setup
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
    {
        bail!(
            "the setup path must be an existing .exe file: {}",
            setup.display()
        );
    }

    let signature_path = append_suffix(setup, ".sig");
    let signature = std::fs::read_to_string(&signature_path).with_context(|| {
        format!(
            "missing or unreadable updater signature: {}",
            signature_path.display()
        )
    })?;
    let metadata = std::fs::metadata(setup)?;
    if metadata.len() == 0 || metadata.len() > MAX_SETUP_BYTES {
        bail!("the setup is empty or exceeds the 1 GiB installation limit");
    }
    let bytes = std::fs::read(setup)
        .with_context(|| format!("could not read setup package: {}", setup.display()))?;
    update::manifest::verify_artifact(&bytes, signature.trim(), UPDATER_PUBKEY_B64)
        .map_err(|error| anyhow::anyhow!("setup signature was refused: {error}"))?;

    let (data_dir, database, migrate_to) = data_paths()?;
    let mut backup = match database.filter(|path| path.is_file()) {
        Some(path) => Some(snapshot_database(&path, &data_dir)?),
        None => None,
    };

    if let Some(destination) = migrate_to {
        std::fs::remove_dir(&destination)
            .with_context(|| format!("could not remove empty folder {}", destination.display()))?;
        std::fs::rename(&data_dir, &destination).with_context(|| {
            format!(
                "could not move legacy data folder {} to {}",
                data_dir.display(),
                destination.display()
            )
        })?;
        if let Some((path, _)) = &mut backup {
            let filename = path
                .file_name()
                .context("the backup filename is missing")?
                .to_owned();
            *path = destination.join("backups").join(filename);
        }
    }

    if let Some((path, version)) = &backup {
        println!("Copia SQLite creada: {}", path.display());
        println!("Versión del esquema antes de instalar: {version}");
    } else {
        println!("No existe todavía un índice SQLite que copiar.");
    }
    println!("Abriendo el instalador firmado: {}", setup.display());
    println!("Sounding aplicará las migraciones SQLite cuando se inicie después de instalar.");

    let status = Command::new(setup)
        .status()
        .with_context(|| format!("could not start NSIS setup: {}", setup.display()))?;
    if !status.success() {
        bail!("the NSIS setup exited with status {status}");
    }
    Ok(())
}

fn data_paths() -> Result<(PathBuf, Option<PathBuf>, Option<PathBuf>)> {
    let local = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .context("LOCALAPPDATA is not set; Sounding's Windows data location is unknown")?;
    let current = local.join("Sounding");
    let legacy = local.join("d-coder");
    let (data_dir, migrate_to) = if current.is_dir() && legacy.is_dir() {
        let current_has_data = has_entries(&current)?;
        let legacy_has_data = has_entries(&legacy)?;
        if current_has_data && legacy_has_data {
            bail!(
                "both data folders contain files; resolve them before installing: {} and {}",
                current.display(),
                legacy.display()
            );
        }
        if legacy_has_data {
            // The new folder is empty; snapshot the legacy database there first, then move
            // the old folder into Sounding so the existing app reads the preserved data.
            (legacy, Some(current))
        } else {
            (current, None)
        }
    } else if current.is_dir() || !legacy.is_dir() {
        (current, None)
    } else {
        // The app's existing default_path migration will rename this folder on first launch.
        (legacy, None)
    };
    let database = data_dir.join("index.sqlite");
    Ok((data_dir, Some(database), migrate_to))
}

fn has_entries(dir: &Path) -> Result<bool> {
    Ok(std::fs::read_dir(dir)
        .with_context(|| format!("could not inspect data folder {}", dir.display()))?
        .next()
        .is_some())
}

fn snapshot_database(database: &Path, data_dir: &Path) -> Result<(PathBuf, i64)> {
    let source = Connection::open(database).with_context(|| {
        format!(
            "could not open index for a consistent backup: {}",
            database.display()
        )
    })?;
    source.busy_timeout(Duration::from_secs(30))?;
    let schema_version: i64 = source.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let backups = data_dir.join("backups");
    std::fs::create_dir_all(&backups)
        .with_context(|| format!("could not create backup folder: {}", backups.display()))?;

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_millis();
    let mut destination = None;
    for attempt in 0..8u8 {
        let path = backups.join(format!("index-{now}-{attempt}.sqlite"));
        if !path.exists() {
            destination = Some(path);
            break;
        }
    }
    let destination = destination.context("could not allocate a unique SQLite backup path")?;
    let destination_sql = destination.to_string_lossy().into_owned();
    if let Err(error) = source.execute("VACUUM INTO ?1", [&destination_sql]) {
        let _ = std::fs::remove_file(&destination);
        return Err(error).with_context(|| {
            format!(
                "consistent SQLite snapshot failed for {}",
                database.display()
            )
        });
    }
    Ok((destination, schema_version))
}

fn append_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}
