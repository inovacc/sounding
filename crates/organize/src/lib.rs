//! Organizar: which indexed repositories are the same project, and what each extra copy still holds
//! (`docs/ORGANIZE.md` R-1 to R-9; [`duplicates`], slice 1), where each project goes in the destination tree and what
//! the destination already holds ([`plan()`], slice 2), and the step that writes it ([`apply()`], slice 3, the one
//! place in Sounding that writes a repository: only under the destination, never a source; ADR-0002). The command
//! line, the window and the agents all call these and print or serialize what they return.

mod apply;
mod group;
mod plan;
mod recover;
mod reftable;
mod report;
mod slug;
mod states;

pub use apply::{ControlFlow, Event, Outcome, ProjectResult, ProjectStatus, apply};
pub use domain::origin::{OriginKey, normalize_origin};
pub use group::{History, Node, group, group_min};
pub use plan::{
    Action, AddKind, BranchAdd, Class, CopyRef, Item, OWNER_WITHOUT_ORIGIN, Plan, PlanOptions,
    plan, plan_with,
};
pub use report::{Branch, Copy, Nested, PossibleFork, Project, Report, Unclassified, Verdict};
pub use slug::slug;
pub use states::{Entry, LIST_CAP, States, states};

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
/// # Errors
/// Fails when the index cannot be read.
pub fn duplicates(index: &Index) -> Result<Report, OrganizeError> {
    let rows = index.repositories()?;
    let report = group(&rows, now_rfc3339(), |row| history_of(index, row))?;
    Ok(report)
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
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    rfc3339_utc(secs)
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
