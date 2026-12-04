//! R2 self-update route, followed by the existing Tauri updater as fallback.
//!
//! The update-control protocol and its signatures live in `inovacc-shared/update` (the same
//! crate Prumo uses). The pinned control-plane response key and release-artifact key are distinct:
//! the former verifies the server's signed decision, while the latter verifies the downloaded
//! installer bytes and digest. Neither public key is the Tauri minisign key in `tauri.conf.json`.
//! Sounding supplies its tenant credential from Credential Manager and its organization id from
//! the existing `SOUNDING_ORGANIZATION_ID` setting. The public keys and Worker host are build
//! configuration; without them this route makes no request and the UI proceeds to the Tauri
//! updater. The release workflow must publish matching signed metadata and compile the same public
//! keys before this path can be used by a release.

use std::path::{Path, PathBuf};

use update::{Artifact, CheckFacts, UpdateClient};

const APP_ID: &str = "sounding";
const COMPONENT: &str = "desktop";
const UPDATE_HOST: &str = "app.inovacc.dev";
const MAX_INSTALLER_BYTES: u64 = 512 * 1024 * 1024;

fn client() -> Option<UpdateClient> {
    let signer =
        option_env!("SOUNDING_UPDATE_SIGNER_PUBKEY").filter(|value| !value.trim().is_empty())?;
    client_with(signer, crate::knowledge::api_credentials().ok())
}

/// The update client for the control plane's response key `signer` and the person's platform `credentials` (key and
/// organization id). It is built only with those credentials. Sounding compiles no application secret in: an HMAC
/// secret inside a distributed binary is recoverable by anyone holding it (`shared/update/src/lib.rs`), which the
/// applications contract forbids ("never embed global secrets"). Releases 0.1.4 to 0.1.7 carried one
/// (`SOUNDING_UPDATE_APP_SECRET`); see `docs/platform-knowledge/2026-12-04-audit.md`, F-5. Without credentials no client
/// is built and the Tauri updater is the update path.
fn client_with(signer: &str, credentials: Option<(String, String)>) -> Option<UpdateClient> {
    let (key, organization_id) = credentials?;
    let host = option_env!("SOUNDING_UPDATE_HOST")
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(UPDATE_HOST);
    let mut builder = UpdateClient::builder()
        .host(host)
        .app_id(APP_ID)
        .signer_pubkey(signer)
        .bearer_key(key, organization_id);
    if let Some(base_url) =
        option_env!("SOUNDING_UPDATE_BASE_URL").filter(|value| !value.trim().is_empty())
    {
        builder = builder.base_url(base_url);
    }
    if let Some(channel) =
        option_env!("SOUNDING_UPDATE_CHANNEL").filter(|value| !value.trim().is_empty())
    {
        builder = builder.channel(channel);
    }
    builder.build().ok()
}

/// Checks the signed R2 decision and launches its NSIS installer when one is offered.
///
/// `true` means an installer was launched and this process exits before returning. `false`
/// means the caller should continue to the existing Tauri updater path. Errors also fall back
/// in the UI, so an unavailable control plane cannot prevent the application from starting.
#[tauri::command]
pub(crate) async fn attempt_r2_update(trigger: String) -> Result<bool, String> {
    let Some(release_key) =
        option_env!("SOUNDING_UPDATE_RELEASE_PUBKEY").filter(|value| !value.trim().is_empty())
    else {
        return Ok(false);
    };
    let Some(client) = client() else {
        return Ok(false);
    };
    let Some((os, arch)) = update::platform() else {
        return Ok(false);
    };
    let trigger = match trigger.as_str() {
        "startup" => "startup",
        "scheduled" => "scheduled",
        _ => "manual",
    };
    let facts = CheckFacts {
        component: COMPONENT,
        runtime: "tauri",
        version: env!("CARGO_PKG_VERSION"),
        os,
        arch,
        trigger,
    };
    // A refusal is final: no other credential is tried after it (applications contract, section 1).
    let decision = client
        .decide(facts)
        .await
        .map_err(|error| format!("control plane: {error}"))?;
    let Some(artifact) = decision.artifact else {
        return Ok(false);
    };
    install_offered_artifact(client.host(), &artifact, release_key)
        .await
        .map_err(|error| error.to_string())?;
    Ok(true)
}

async fn install_offered_artifact(
    host: &str,
    artifact: &Artifact,
    release_key: &str,
) -> Result<(), SelfUpdateError> {
    if !update::selfupdate::artifact_url_is_allowed(host, &artifact.url) {
        return Err(SelfUpdateError::UrlNotAllowed);
    }
    if artifact.size == 0 || artifact.size > MAX_INSTALLER_BYTES {
        return Err(SelfUpdateError::TooLarge);
    }

    // Connect bound 20 s from the configuration, the whole download 300 s. Redirects are not followed (net N1); the
    // artifact URL is the update host's own path (update::selfupdate::artifact_url_is_allowed).
    let client = crate::net_config::client().map_err(SelfUpdateError::Download)?;
    let request = http::Request::get(artifact.url.as_str())
        .body(net::Body::empty())
        .map_err(|_| SelfUpdateError::UrlNotAllowed)?;
    let mut response = client
        .send(
            request,
            crate::net_config::total(crate::net_config::DOWNLOAD_TOTAL),
        )
        .await
        .map_err(SelfUpdateError::Download)?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(SelfUpdateError::Rejected { status });
    }
    if response
        .content_length()
        .is_some_and(|len| len > artifact.size)
    {
        return Err(SelfUpdateError::TooLarge);
    }

    let capacity = usize::try_from(artifact.size).map_err(|_| SelfUpdateError::TooLarge)?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(SelfUpdateError::Download)? {
        if bytes.len().saturating_add(chunk.len()) > capacity {
            return Err(SelfUpdateError::TooLarge);
        }
        bytes
            .try_reserve(chunk.len())
            .map_err(|error| SelfUpdateError::Io(std::io::Error::other(error)))?;
        bytes.extend_from_slice(&chunk);
    }
    update::selfupdate::verify_release_artifact(&bytes, artifact, release_key)
        .map_err(SelfUpdateError::Verify)?;

    let scratch = create_scratch_dir()?;
    let filename = safe_filename(
        artifact
            .filename
            .as_deref()
            .unwrap_or("sounding-update.exe"),
    );
    let installer = scratch.join(filename);
    std::fs::write(&installer, bytes).map_err(SelfUpdateError::Io)?;
    spawn_nsis_update(&installer).map_err(SelfUpdateError::Spawn)?;

    // The child NSIS installer needs this file after Sounding exits.
    std::mem::forget(scratch);
    std::process::exit(0);
}

fn create_scratch_dir() -> Result<PathBuf, SelfUpdateError> {
    let root = std::env::temp_dir();
    for attempt in 0..8u8 {
        let name = format!(
            "sounding-update-{}-{}-{attempt}",
            std::process::id(),
            update::unix_now()
        );
        let path = root.join(name);
        match std::fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(SelfUpdateError::Io(error)),
        }
    }
    Err(SelfUpdateError::Io(std::io::Error::new(
        std::io::ErrorKind::AlreadyExists,
        "could not allocate a unique updater scratch directory",
    )))
}

fn safe_filename(value: &str) -> PathBuf {
    Path::new(value)
        .file_name()
        .filter(|name| !name.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("sounding-update.exe"))
}

#[cfg(windows)]
fn spawn_nsis_update(installer: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let args: Vec<String> = std::env::args().skip(1).collect();
    std::process::Command::new(installer)
        .args(["/S", "/R", "/UPDATE", "/ARGS"])
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()?;
    Ok(())
}

#[cfg(not(windows))]
fn spawn_nsis_update(_installer: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "the R2 updater launches a Windows NSIS installer only",
    ))
}

#[derive(Debug, thiserror::Error)]
enum SelfUpdateError {
    #[error("update download failed: {0}")]
    Download(#[source] net::Error),
    #[error("update artifact was rejected with HTTP {status}")]
    Rejected { status: u16 },
    #[error("update artifact exceeds its declared or permitted size")]
    TooLarge,
    #[error("update artifact URL is outside the configured update host")]
    UrlNotAllowed,
    #[error("update artifact signature or digest was refused: {0}")]
    Verify(update::SelfUpdateError),
    #[error("update installer could not be written: {0}")]
    Io(#[source] std::io::Error),
    #[error("update installer could not be launched: {0}")]
    Spawn(#[source] std::io::Error),
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A placeholder for the control plane's response key; the client only stores it.
    const SIGNER: &str = "AAAA";

    #[test]
    fn the_update_client_is_built_only_with_the_persons_credentials_and_no_app_secret() {
        assert!(client_with(SIGNER, None).is_none());
        let client = client_with(SIGNER, Some(("k".to_owned(), "org".to_owned())))
            .expect("a client with the person's credentials");
        assert!(client.uses_bearer());
        // Nothing to fall back to: the client holds no other credential.
        assert!(client.without_bearer().is_none());
    }
}
