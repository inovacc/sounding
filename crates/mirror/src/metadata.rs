//! Writing `metadata.json` atomically, and the timestamp inside it.

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::Error;
use crate::model::Metadata;

/// Writes `document` as indented JSON to `path` through a temporary file in the same folder and a
/// rename, creating the folder if needed. A failed write leaves any earlier file untouched.
///
/// # Errors
/// [`Error::Metadata`] naming the step that failed.
pub fn write_metadata(path: &Path, document: &Metadata) -> Result<(), Error> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(directory)
        .map_err(|e| Error::metadata_io(path, "create metadata directory", &e))?;

    let mut json = serde_json::to_string_pretty(document).map_err(|e| Error::Metadata {
        path: path.to_string_lossy().into_owned(),
        message: format!("encode metadata: {e}"),
    })?;
    json.push('\n');

    let temporary = directory.join(format!(".metadata-{}.tmp", std::process::id()));
    fs::write(&temporary, json)
        .map_err(|e| Error::metadata_io(path, "write temporary metadata file", &e))?;
    if let Err(error) = fs::rename(&temporary, path) {
        // The rename error is the one worth reporting; a leftover temp file is harmless and the
        // next run overwrites it.
        let _ = fs::remove_file(&temporary);
        return Err(Error::metadata_io(path, "replace metadata file", &error));
    }
    Ok(())
}

/// The current UTC time as RFC 3339 with whole seconds, e.g. `2026-11-10T14:03:09Z`.
#[must_use]
pub fn now_rfc3339() -> String {
    // A clock set before 1970 reads as the epoch; the timestamp is informational.
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    format_rfc3339(seconds)
}

/// Formats Unix seconds as `YYYY-MM-DDTHH:MM:SSZ` (civil-from-days, proleptic Gregorian).
#[must_use]
pub fn format_rfc3339(unix_seconds: u64) -> String {
    let days = i64::try_from(unix_seconds / 86_400).unwrap_or(i64::MAX / 2);
    let in_day = unix_seconds % 86_400;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        in_day / 3_600,
        in_day % 3_600 / 60,
        in_day % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Outcome, Repository, SyncResult};
    use crate::test_support::TempDir;

    #[test]
    fn formats_known_instants() {
        assert_eq!(format_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_rfc3339(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(format_rfc3339(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(format_rfc3339(1_709_251_199), "2024-02-29T23:59:59Z");
    }

    #[test]
    fn now_looks_like_rfc3339() {
        let now = now_rfc3339();
        assert_eq!(now.len(), 20);
        assert!(now.ends_with('Z') && now.as_bytes()[10] == b'T');
    }

    fn document() -> Metadata {
        let repository = Repository {
            name: "api".into(),
            name_with_owner: "acme/api".into(),
            ..Repository::default()
        };
        Metadata {
            organization: "acme".into(),
            generated_at: "2026-11-10T00:00:00Z".into(),
            repositories: vec![SyncResult::new(repository, "p".into(), Outcome::Cloned)],
            truncated: false,
        }
    }

    #[test]
    fn writes_indented_json_and_creates_the_folder() {
        let dir = TempDir::new("metadata");
        let path = dir.path().join("acme").join("metadata.json");
        write_metadata(&path, &document()).expect("write");

        let text = fs::read_to_string(&path).expect("read back");
        assert!(text.contains("\n  \"organization\": \"acme\""));
        assert!(text.ends_with("}\n"));
        let back: Metadata = serde_json::from_str(&text).expect("parse");
        assert_eq!(back, document());
    }

    #[test]
    fn replaces_an_existing_file_and_leaves_no_temporary() {
        let dir = TempDir::new("metadata-replace");
        let path = dir.path().join("metadata.json");
        fs::write(&path, "old").expect("seed");
        write_metadata(&path, &document()).expect("write");

        assert!(fs::read_to_string(&path).expect("read").contains("acme"));
        let leftovers: Vec<_> = fs::read_dir(dir.path())
            .expect("list")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(leftovers.is_empty());
    }
}
