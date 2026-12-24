//! Organizar: which indexed repositories are the same project, and what each extra copy still holds
//! (`docs/ORGANIZE.md` R-1 to R-9; [`duplicates`], slice 1), where each project goes in the destination tree and what
//! the destination already holds ([`plan()`], slice 2), and the step that writes it ([`apply()`], slice 3, the one
//! place in Sounding that writes a repository: only under the destination, never a source; ADR-0002). The command
//! line, the window and the agents all call these and print or serialize what they return.

mod apply;
mod bypath;
mod group;
mod intake;
mod keep;
mod map;
mod place;
mod plan;
mod reach;
mod recover;
mod reftable;
mod release;
mod report;
mod slug;
mod states;

pub use apply::{
    ControlFlow, Event, Outcome, ProjectResult, ProjectStatus, apply, apply_part, scoped, shard_of,
    split,
};
pub use domain::origin::{OriginKey, normalize_origin};
pub use group::{History, Node, folder_is_gone, group, group_min, group_preferring};
pub use intake::{
    AREA, Carried, FILES, INTAKE, Intake, Taken, intake, intake_area, staged_path, work_area,
};
pub use keep::{ACTIVE_DAYS, Fate, Judged, Keep, keep, moving_out, reason_kind};
pub use map::{Area, DriveMap, Place, Placed, map};
pub use place::{git_tree_holding, holds_git_tree, refusal};
pub use plan::{
    Action, AddKind, BranchAdd, Class, CopyRef, Item, OWNER_WITHOUT_ORIGIN, Plan, PlanOptions,
    PlanProgress, join, plan, plan_into, plan_into_home, plan_into_home_progress, plan_progress,
    plan_under, plan_under_progress, plan_with, plan_with_progress,
};
pub use release::{Release, RepoRelease, RepoState, canonical, release, source_allowed};
pub use report::{Branch, Copy, Nested, PossibleFork, Project, Report, Unclassified, Verdict};
pub use slug::slug;
pub use states::{Entry, LIST_CAP, States, is_under, rows_under, states};

use std::path::PathBuf;

use index::{Index, IndexError};

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum OrganizeError {
    #[error("the index could not be read")]
    Index(#[from] IndexError),
    #[error("a repository could not be opened")]
    Open(#[from] git::GitError),
    #[error("git failed")]
    Git(#[from] git2::Error),
    #[error("the file system failed")]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Refused(String),
}

/// The duplicates report for everything the index holds.
///
/// A branch the indexed history cannot judge (the canonical history was cut at the scan limit, or the branch is not
/// the copy's HEAD and its commits were never indexed) is counted with git: the commits its tip reaches that no
/// reference, stash or HEAD of the canonical copy reaches (BUG-95). Only those branches make it open a repository;
/// when git cannot read one, the copy stays `desconocido` and the reason carries git's words.
///
/// A row whose folder is gone ([`folder_is_gone`]) takes no part: it is never the canonical copy and never a copy,
/// and the report counts those rows in `gone_rows` (BUG-175). A row on a drive that is not there is kept.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn duplicates(index: &Index) -> Result<Report, OrganizeError> {
    let mut rows = index.repositories()?;
    let indexed = rows.len();
    rows.retain(|row| !folder_is_gone(std::path::Path::new(&row.root)));
    let gone_rows = indexed.saturating_sub(rows.len());
    let mut judge = reach::Judge::default();
    let mut report = group::group_judged(
        &rows,
        now_rfc3339(),
        2,
        &preferred_folders(index)?,
        |row| history_of(index, row),
        |canonical, copy, _branch, tip| Some(judge.own_commits(&canonical.root, &copy.root, tip)),
    )?;
    report.gone_rows = gone_rows;
    Ok(report)
}

/// The canonical copy among `rows`, which the caller has chosen as the copies of one project: the folder
/// [`duplicates`] would name, by the same preference (the person's folders of repositories first, then R-9), asked
/// about these rows only, so a folder of another project that the report would group with them is never the answer
/// (BUG-145). `None` when `rows` is empty or the rows do not group into a project.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn canonical_of(
    index: &Index,
    rows: &[index::RepositoryRow],
) -> Result<Option<String>, OrganizeError> {
    let report = group_preferring(rows, String::new(), 1, &preferred_folders(index)?, |row| {
        history_of(index, row)
    })?;
    Ok(report.projects.into_iter().next().map(|p| p.canonical))
}

/// The folders whose copy the duplicates report names canonical before any other, in order: the folder of the
/// repositories in use, then the folder of every repository, each only when set. The destination plan does not use
/// them: it builds a destination from the fullest copy, and naming a project after a preferred copy could change
/// where it goes or leave tags behind (Codex review of PR #34).
fn preferred_folders(index: &Index) -> Result<Vec<PathBuf>, IndexError> {
    let mut out = Vec::new();
    for key in [index::SETTING_WORKSPACE, index::SETTING_DESTINATION] {
        if let Some(folder) = index.setting(key)?.filter(|s| !s.trim().is_empty()) {
            out.push(PathBuf::from(folder.trim()));
        }
    }
    Ok(out)
}

/// What the index holds of one repository's history, for the comparison.
fn history_of(index: &Index, row: &index::RepositoryRow) -> Result<History, IndexError> {
    Ok(History {
        nodes: index
            .commit_graph(row.id)?
            .into_iter()
            .map(|c| Node {
                oid: c.oid,
                parents: c.parents,
                committer_time: c.committer_time,
            })
            .collect(),
        refs: index.refs(row.id)?,
        stash_oids: index.stashes(row.id)?.into_iter().map(|s| s.oid).collect(),
    })
}

pub(crate) fn now_rfc3339() -> String {
    rfc3339_utc(now_secs())
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// A run whose heartbeat is older than this, and that has no end, was stopped from outside (killed, crashed).
const RUN_SILENCE_SECS: i64 = 90;
/// How far back a finished run still shows.
const RUN_SHOWN_SECS: i64 = 6 * 3600;

/// One apply run (or part `I/N`) for the progress view.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct RunView {
    pub dest: String,
    pub part: String,
    pub total: i64,
    pub done: i64,
    pub failed: i64,
    pub project: Option<String>,
    pub step: Option<String>,
    pub started_at: String,
    pub updated_at: String,
    /// `running`, `finished`, or `stopped` (no end recorded and no heartbeat for over a minute and a half).
    pub state: &'static str,
}

/// Every apply running on this index, from whichever process, plus the ones that ended in the last hours.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Progress {
    pub runs: Vec<RunView>,
    /// Over the running ones: projects through, of how many, how many failed, and the percentage through.
    pub running: usize,
    pub done: i64,
    pub total: i64,
    pub failed: i64,
    pub percent: u32,
}

/// The progress of every apply on this index (`organize_runs`).
///
/// # Errors
/// Fails when the index cannot be read.
pub fn progress(index: &Index) -> Result<Progress, OrganizeError> {
    let now = now_secs();
    let alive_since = rfc3339_utc(now - RUN_SILENCE_SECS);
    let rows = index.runs(&rfc3339_utc(now - RUN_SHOWN_SECS), 64)?;
    let runs: Vec<RunView> = rows
        .into_iter()
        .map(|r| RunView {
            state: match &r.finished_at {
                Some(_) => "finished",
                None if r.updated_at >= alive_since => "running",
                None => "stopped",
            },
            dest: r.dest,
            part: r.part,
            total: r.total,
            done: r.done,
            failed: r.failed,
            project: r.project,
            step: r.step,
            started_at: r.started_at,
            updated_at: r.updated_at,
        })
        .collect();
    let live = || runs.iter().filter(|r| r.state == "running");
    let done = live().map(|r| r.done).sum::<i64>();
    let total = live().map(|r| r.total).sum::<i64>();
    let percent = if total > 0 {
        u32::try_from(done.saturating_mul(100) / total).unwrap_or(100)
    } else {
        0
    };
    Ok(Progress {
        running: live().count(),
        done,
        total,
        failed: live().map(|r| r.failed).sum(),
        percent,
        runs,
    })
}

/// `secs` since the Unix epoch as `YYYY-MM-DDTHH:MM:SSZ`.
fn rfc3339_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let in_day = secs.rem_euclid(86_400);
    // Civil date from a day count (Howard Hinnant's days_from_civil, inverted), days since 1970-01-01.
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

    #[test]
    fn the_clock_formats_known_instants() {
        assert_eq!(rfc3339_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(rfc3339_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(rfc3339_utc(-1), "1969-12-31T23:59:59Z");
    }
}
