//! What the notary knows of one session, as its parts hand it to each other: the witnesses fill it, the route reads it
//! and says what is off, and `next` turns both into the actions that are valid now. Times are Unix seconds. A witness
//! that could not look says why (`Err`): not known is never read as fine, nor as a fault of the session.

use std::path::PathBuf;

/// One wave as the plan states it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WavePlan {
    pub(super) name: String,
    pub(super) deliverable: String,
    pub(super) proof: String,
    pub(super) minutes: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum WaveState {
    Pending,
    Active,
    /// Shown, with what was observed written down. Only the operator says whether it is accepted.
    Delivered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WaveNow {
    /// From 1, in the order of the plan.
    pub(super) number: i64,
    pub(super) plan: WavePlan,
    pub(super) state: WaveState,
    pub(super) started: Option<i64>,
    pub(super) delivered: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RunKind {
    /// A test or a check.
    Test,
    Build,
    /// The product run or installed.
    Product,
    Other,
}

/// One turn of Quilate: it ran this for this session. It does not say on which commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Run {
    pub(super) at: i64,
    pub(super) started: Option<i64>,
    /// Seconds in the queue before it.
    pub(super) waited: i64,
    pub(super) target: String,
    /// The task's name only, never the command.
    pub(super) task: String,
    pub(super) kind: RunKind,
    /// `None` when it left the queue without running.
    pub(super) exit: Option<i64>,
}

/// A repository the plan writes in, read from its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RepoNow {
    pub(super) root: PathBuf,
    /// `owner/name`, when its remote is on GitHub.
    pub(super) name: Option<String>,
    pub(super) branch: Option<String>,
    pub(super) base: String,
    /// Commits of the branch the base lacks.
    pub(super) ahead: usize,
    /// Commits its remote lacks.
    pub(super) unpushed: usize,
    /// Files without a commit that changed since the session's first plan: one from before is not its work.
    pub(super) uncommitted: usize,
    pub(super) last_commit: Option<i64>,
    /// The last commit of the branch that touched a Markdown file.
    pub(super) last_doc: Option<i64>,
    /// The oldest commit no remote holds, or the oldest change of a file of `uncommitted`.
    pub(super) only_here_since: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pull {
    /// `owner/name`.
    pub(super) repo: String,
    pub(super) number: i64,
    pub(super) head: String,
    pub(super) draft: bool,
    pub(super) created: i64,
}

/// A known weakness of a dependency that is still open, as GitHub lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Incident {
    pub(super) repo: String,
    /// Its public number, `GHSA-…`.
    pub(super) id: String,
    pub(super) package: String,
    /// `critical`, `high`, `medium` or `low`.
    pub(super) severity: String,
    pub(super) since: i64,
    /// The first version without it, when there is one.
    pub(super) fixed_in: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PlanNow {
    pub(super) revision: i64,
    pub(super) accepted: i64,
    pub(super) value: String,
    pub(super) demo: String,
    pub(super) scope: Vec<PathBuf>,
}

/// Everything known of one session at `now`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Facts {
    pub(super) now: i64,
    pub(super) session: String,
    pub(super) name: String,
    pub(super) governed: bool,
    /// Whether its calls reach the notary.
    pub(super) asks: bool,
    pub(super) plan: Option<PlanNow>,
    pub(super) waves: Vec<WaveNow>,
    /// Oldest first.
    pub(super) runs: Vec<Run>,
    pub(super) repos: Vec<RepoNow>,
    pub(super) pulls: Result<Vec<Pull>, String>,
    pub(super) incidents: Result<Vec<Incident>, String>,
    /// The last time it was refused for writing outside its plan.
    pub(super) refused_outside: Option<i64>,
    /// All the work of the active wave is documents already on a remote.
    pub(super) documents: bool,
    /// When it acted (calls that change something), oldest first, since the plan was accepted or, when
    /// it began before, since the active wave started.
    pub(super) actions: Vec<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) enum Code {
    Vulnerability,
    OutsideScope,
    NoRecentTest,
    SameFailure,
    WaveTooLong,
    BusyWithoutDemo,
    PullsPiling,
    WorkOnlyHere,
    DocsBehind,
}

/// Something off the route. It never refuses a call: it is said, and `next` offers the way back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Signal {
    pub(super) code: Code,
    /// One Spanish sentence with the measured fact in it.
    pub(super) what: String,
    /// Past its second threshold.
    pub(super) insist: bool,
}

/// What a session may do next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Step {
    /// Its calls do not reach the notary, or it is not governed.
    Connect,
    HandInPlan,
    RevisePlan,
    FixVulnerability,
    ChangeApproach,
    TestNow,
    ShowDelivery,
    SaveWork,
    IntegrateWork,
    UpdateDocs,
    StartWave,
    GoOnWithWave,
    CloseOrPlanNext,
}

/// One valid action, most urgent first. `level` is the priority: Lumi may only reorder inside one level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Choice {
    /// Stable for the same facts: `a1`, `a2`…
    pub(super) id: String,
    pub(super) step: Step,
    pub(super) level: u8,
    /// Why, in one Spanish sentence with the fact behind it.
    pub(super) reason: String,
    /// What to do, in one or two Spanish sentences.
    pub(super) instruction: String,
    /// A command of the `/project:` family that does it, when the catalogue has one.
    pub(super) command: Option<String>,
}
