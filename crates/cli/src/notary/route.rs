//! What is off a session's route, from the facts alone. Nothing here refuses a call: each signal states a measured
//! fact, and `next` offers the way back. What a witness could not look at is never counted as a fault.

use super::facts::{Code, Facts, Run, RunKind, Signal, WaveNow, WaveState};
use super::quilate;

/// A longer silence between two moments is a pause, so only this much of it counts as work.
const GAP_CAP: i64 = 10 * 60;
const NO_TEST: i64 = 20 * 60;
const NO_TEST_INSIST: i64 = 40 * 60;
const FAILS: usize = 2;
const FAILS_INSIST: usize = 3;
/// Seconds of insistence per minute of a wave: one and a half times its length.
const WAVE_INSIST_PER_MINUTE: i64 = 90;
const BUSY: usize = 40;
const BUSY_INSIST: usize = 80;
const PULLS: usize = 2;
const PULLS_INSIST: usize = 4;
const ONLY_HERE: i64 = 60 * 60;
const ONLY_HERE_INSIST: i64 = 180 * 60;
const DOCS_COMMITS: usize = 5;
const DOCS_LAG: i64 = 2 * 60 * 60;

/// Seconds worked between `from` and `now`: the gaps between consecutive moments, each capped, less the time spent in
/// Quilate's queue inside what was counted. With no action after `from` there is no data, which is not a delay.
pub(super) fn worked(actions: &[i64], runs: &[Run], from: i64, now: i64) -> i64 {
    let mut moments: Vec<i64> = actions
        .iter()
        .copied()
        .filter(|&a| a > from && a <= now)
        .collect();
    if moments.is_empty() {
        return 0;
    }
    moments.sort_unstable();
    moments.push(now);
    let queued = queued(runs);
    let mut total: i64 = 0;
    let mut prev = from;
    for next in moments {
        let end = prev.saturating_add(next.saturating_sub(prev).clamp(0, GAP_CAP));
        let waiting = queued.iter().fold(0_i64, |sum, &(a, b)| {
            sum.saturating_add(b.min(end).saturating_sub(a.max(prev)).max(0))
        });
        total = total.saturating_add(end.saturating_sub(prev).saturating_sub(waiting).max(0));
        prev = next;
    }
    total
}

/// The times spent in the queue, merged so that two turns waiting at once are not taken off twice.
fn queued(runs: &[Run]) -> Vec<(i64, i64)> {
    let mut spans: Vec<(i64, i64)> = runs
        .iter()
        .filter(|r| r.waited > 0)
        .map(|r| {
            let end = r.started.unwrap_or(r.at);
            (end.saturating_sub(r.waited), end)
        })
        .collect();
    spans.sort_unstable();
    let mut merged: Vec<(i64, i64)> = Vec::with_capacity(spans.len());
    for (a, b) in spans {
        match merged.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => merged.push((a, b)),
        }
    }
    merged
}

/// Everything off the route, in the order of [`Code`], at most one signal per code. Without a plan there is no route to
/// leave: only a known weakness is said.
pub(super) fn signals(f: &Facts) -> Vec<Signal> {
    let mut out: Vec<Signal> = vulnerability(f).into_iter().collect();
    if f.plan.is_none() {
        return out;
    }
    let wave = f
        .waves
        .iter()
        .find(|w| w.state == WaveState::Active)
        .and_then(|w| w.started.map(|started| (w, started)));
    out.extend(
        [
            outside_scope(f),
            wave.and_then(|(_, started)| no_recent_test(f, started)),
            same_failure(&f.runs),
            wave.and_then(|(w, started)| wave_too_long(f, w, started)),
            wave.and_then(|(_, started)| busy_without_demo(f, started)),
            pulls_piling(f),
            work_only_here(f),
            docs_behind(f),
        ]
        .into_iter()
        .flatten(),
    );
    out
}

fn signal(code: Code, what: String, insist: bool) -> Option<Signal> {
    Some(Signal { code, what, insist })
}

fn vulnerability(f: &Facts) -> Option<Signal> {
    let grave: Vec<_> = f
        .incidents
        .as_ref()
        .ok()?
        .iter()
        .filter(|i| i.severity == "critical" || i.severity == "high")
        .collect();
    let critical = grave.iter().find(|i| i.severity == "critical");
    let worst = critical.or_else(|| grave.first())?;
    let level = if critical.is_some() {
        "crítica"
    } else {
        "alta"
    };
    signal(
        Code::Vulnerability,
        format!(
            "Vulnerabilidades graves abiertas: {}; la peor es de gravedad {level}, en el paquete {}.",
            grave.len(),
            worst.package
        ),
        critical.is_some(),
    )
}

fn outside_scope(f: &Facts) -> Option<Signal> {
    let accepted = f.plan.as_ref()?.accepted;
    let refused = f.refused_outside.filter(|&at| at > accepted)?;
    // it went on inside its folders: it does not need the other one
    if f.actions.iter().any(|&a| a > refused) {
        return None;
    }
    let minutes = f.now.saturating_sub(refused).max(0) / 60;
    signal(
        Code::OutsideScope,
        format!(
            "Hace {minutes} minutos se te negó escribir fuera de las carpetas del plan vigente."
        ),
        false,
    )
}

fn no_recent_test(f: &Facts, started: i64) -> Option<Signal> {
    // a turn that left the queue without running tested nothing
    let since = f
        .runs
        .iter()
        .filter(|r| r.kind == RunKind::Test && r.exit.is_some())
        .map(|r| r.at)
        .fold(started, i64::max);
    let spent = worked(&f.actions, &f.runs, since, f.now);
    if spent < NO_TEST {
        return None;
    }
    signal(
        Code::NoRecentTest,
        format!(
            "Llevas {} minutos de trabajo sin una prueba en Quilate.",
            spent / 60
        ),
        spent >= NO_TEST_INSIST,
    )
}

fn same_failure(runs: &[Run]) -> Option<Signal> {
    let last = runs.iter().rev().find(|r| r.exit.is_some())?;
    let times = quilate::same_failure(runs);
    if times < FAILS {
        return None;
    }
    signal(
        Code::SameFailure,
        format!(
            "La tarea {} ha fallado {times} veces seguidas en Quilate.",
            last.task
        ),
        times >= FAILS_INSIST,
    )
}

fn wave_too_long(f: &Facts, wave: &WaveNow, started: i64) -> Option<Signal> {
    let planned = wave.plan.minutes;
    let spent = worked(&f.actions, &f.runs, started, f.now);
    if planned <= 0 || spent < planned.saturating_mul(60) {
        return None;
    }
    signal(
        Code::WaveTooLong,
        format!(
            "La ola {} lleva {} minutos de trabajo y el plan le daba {planned}.",
            wave.number,
            spent / 60
        ),
        spent >= planned.saturating_mul(WAVE_INSIST_PER_MINUTE),
    )
}

fn busy_without_demo(f: &Facts, started: i64) -> Option<Signal> {
    let shown = f
        .runs
        .iter()
        .any(|r| r.kind == RunKind::Product && r.exit.is_some() && r.at >= started);
    let acted = f.actions.iter().filter(|&&a| a >= started).count();
    if shown || acted < BUSY {
        return None;
    }
    signal(
        Code::BusyWithoutDemo,
        format!("Van {acted} acciones en esta ola sin ejecutar ni instalar el producto."),
        acted >= BUSY_INSIST,
    )
}

fn pulls_piling(f: &Facts) -> Option<Signal> {
    let open = f.pulls.as_ref().ok()?.len();
    if open < PULLS {
        return None;
    }
    signal(
        Code::PullsPiling,
        format!("Hay {open} pull requests abiertos sin integrar en los repositorios de tu plan."),
        open >= PULLS_INSIST,
    )
}

/// The repository whose work has been only on this machine the longest.
fn work_only_here(f: &Facts) -> Option<Signal> {
    let (age, repo) = f
        .repos
        .iter()
        .filter(|r| r.unpushed > 0 || r.uncommitted > 0)
        .filter_map(|r| Some((f.now.saturating_sub(r.only_here_since?), r)))
        .max_by_key(|&(age, _)| age)?;
    if age < ONLY_HERE {
        return None;
    }
    // the folder's name only: a whole path says who the person is
    let folder = repo.root.file_name()?.to_string_lossy();
    signal(
        Code::WorkOnlyHere,
        format!(
            "En {folder} hay trabajo que solo está en esta máquina desde hace {} minutos (commits sin subir: {}, \
             archivos sin commit: {}).",
            age / 60,
            repo.unpushed,
            repo.uncommitted
        ),
        age >= ONLY_HERE_INSIST,
    )
}

fn docs_behind(f: &Facts) -> Option<Signal> {
    let repo = f.repos.iter().find(|r| {
        r.ahead >= DOCS_COMMITS
            && match (r.last_doc, r.last_commit) {
                (None, _) => true,
                (Some(doc), Some(commit)) => commit.saturating_sub(doc) >= DOCS_LAG,
                (Some(_), None) => false,
            }
    })?;
    let folder = repo.root.file_name()?.to_string_lossy();
    let what = match (repo.last_doc, repo.last_commit) {
        (Some(doc), Some(commit)) => format!(
            "En {folder} el último commit que tocó un documento es {} horas anterior al último commit.",
            commit.saturating_sub(doc) / 3600
        ),
        _ => format!(
            "En {folder} hay {} commits sobre la base y ninguno toca un documento.",
            repo.ahead
        ),
    };
    signal(Code::DocsBehind, what, false)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::facts::{Incident, PlanNow, Pull, RepoNow, WavePlan};
    use super::*;

    const START: i64 = 1_000_000;

    fn at(minutes: i64) -> i64 {
        START + minutes * 60
    }

    /// A session with a plan and one active wave of 90 minutes, started at `START`, and nothing off.
    fn facts(now: i64) -> Facts {
        Facts {
            now,
            session: "s".into(),
            name: "n".into(),
            governed: true,
            asks: true,
            plan: Some(PlanNow {
                revision: 1,
                accepted: START,
                value: "v".into(),
                demo: "d".into(),
                scope: Vec::new(),
            }),
            waves: vec![WaveNow {
                number: 1,
                plan: WavePlan {
                    name: "a".into(),
                    deliverable: "b".into(),
                    proof: "c".into(),
                    minutes: 90,
                },
                state: WaveState::Active,
                started: Some(START),
                delivered: None,
            }],
            runs: Vec::new(),
            repos: Vec::new(),
            pulls: Ok(Vec::new()),
            incidents: Ok(Vec::new()),
            refused_outside: None,
            documents: false,
            actions: Vec::new(),
        }
    }

    /// One action every five minutes, so that all the time up to `minutes` counts.
    fn steady(minutes: i64) -> Facts {
        let mut f = facts(at(minutes));
        f.actions = (1..=minutes / 5).map(|i| at(i * 5)).collect();
        f
    }

    fn run(minute: i64, task: &str, kind: RunKind, exit: Option<i64>) -> Run {
        Run {
            at: at(minute),
            started: Some(at(minute)),
            waited: 0,
            target: "t".into(),
            task: task.into(),
            kind,
            exit,
        }
    }

    fn repo() -> RepoNow {
        RepoNow {
            root: PathBuf::from("trabajo").join("facturas"),
            name: None,
            branch: None,
            base: "main".into(),
            ahead: 0,
            unpushed: 0,
            uncommitted: 0,
            last_commit: None,
            last_doc: None,
            only_here_since: None,
        }
    }

    fn incident(severity: &str) -> Incident {
        Incident {
            repo: "o/r".into(),
            id: "GHSA-x".into(),
            package: "paquete".into(),
            severity: severity.into(),
            since: START,
            fixed_in: None,
        }
    }

    fn found(f: &Facts, code: Code) -> Option<bool> {
        signals(f).iter().find(|s| s.code == code).map(|s| s.insist)
    }

    #[test]
    fn worked_caps_pauses_and_needs_an_action() {
        assert_eq!(worked(&[], &[], START, at(60)), 0);
        assert_eq!(worked(&[at(-1)], &[], START, at(60)), 0);
        // 5 minutes, then a 40 minute pause counted as 10, then 3
        assert_eq!(worked(&[at(5), at(45)], &[], START, at(48)), 18 * 60);
    }

    #[test]
    fn worked_takes_off_the_queue_once() {
        let actions = [at(5), at(10), at(15), at(20)];
        let mut first = run(14, "test", RunKind::Test, Some(0));
        first.waited = 6 * 60;
        let second = first.clone();
        assert_eq!(worked(&actions, &[first, second], START, at(20)), 14 * 60);
        // a turn that never started waited until `at`, and can take no more than was counted
        let mut left = run(30, "test", RunKind::Test, None);
        left.started = None;
        left.waited = 30 * 60;
        assert_eq!(worked(&[at(30)], &[left], START, at(30)), 0);
    }

    #[test]
    fn nothing_off_and_nothing_known_say_nothing() {
        let mut f = facts(at(5));
        assert_eq!(signals(&f), Vec::new());
        f.pulls = Err("sin red".into());
        f.incidents = Err("sin red".into());
        assert_eq!(signals(&f), Vec::new());
    }

    #[test]
    fn without_a_plan_only_the_vulnerability_is_said() {
        let mut f = steady(120);
        f.plan = None;
        f.incidents = Ok(vec![incident("medium"), incident("high")]);
        assert_eq!(found(&f, Code::Vulnerability), Some(false));
        assert_eq!(signals(&f).len(), 1);
        f.incidents = Ok(vec![incident("high"), incident("critical")]);
        assert_eq!(found(&f, Code::Vulnerability), Some(true));
        f.incidents = Ok(vec![incident("medium"), incident("low")]);
        assert_eq!(signals(&f), Vec::new());
    }

    #[test]
    fn refusal_outside_counts_only_after_the_plan() {
        let mut f = facts(at(5));
        f.refused_outside = Some(START);
        assert_eq!(found(&f, Code::OutsideScope), None);
        f.refused_outside = Some(START + 1);
        assert_eq!(found(&f, Code::OutsideScope), Some(false));
        f.actions = vec![START + 1];
        assert_eq!(found(&f, Code::OutsideScope), Some(false));
        f.actions.push(START + 2);
        assert_eq!(found(&f, Code::OutsideScope), None);
    }

    #[test]
    fn no_recent_test_thresholds_and_reset() {
        let code = Code::NoRecentTest;
        assert_eq!(found(&steady(19), code), None);
        assert_eq!(found(&steady(20), code), Some(false));
        assert_eq!(found(&steady(39), code), Some(false));
        assert_eq!(found(&steady(40), code), Some(true));
        let mut f = steady(40);
        f.runs = vec![run(30, "test", RunKind::Test, Some(1))];
        assert_eq!(found(&f, code), None);
        f.runs = vec![run(30, "test", RunKind::Test, None)];
        assert_eq!(found(&f, code), Some(true));
        f.waves[0].state = WaveState::Pending;
        assert_eq!(found(&f, code), None);
    }

    #[test]
    fn same_failure_counts_one_task_until_it_passes() {
        let fail = |m, task| run(m, task, RunKind::Test, Some(1));
        let mut f = facts(at(5));
        f.runs = vec![fail(1, "test")];
        assert_eq!(found(&f, Code::SameFailure), None);
        f.runs = vec![fail(1, "test"), fail(2, "lint"), fail(3, "test")];
        assert_eq!(found(&f, Code::SameFailure), Some(false));
        f.runs.push(run(4, "test", RunKind::Test, None));
        f.runs.push(fail(5, "test"));
        assert_eq!(found(&f, Code::SameFailure), Some(true));
        f.runs.push(run(6, "test", RunKind::Test, Some(0)));
        assert_eq!(found(&f, Code::SameFailure), None);
    }

    #[test]
    fn wave_too_long_thresholds() {
        let code = Code::WaveTooLong;
        assert_eq!(found(&steady(89), code), None);
        assert_eq!(found(&steady(90), code), Some(false));
        assert_eq!(found(&steady(134), code), Some(false));
        assert_eq!(found(&steady(135), code), Some(true));
    }

    #[test]
    fn busy_without_demo_thresholds_and_product_run() {
        let code = Code::BusyWithoutDemo;
        let mut f = facts(at(5));
        f.actions = vec![at(1); 39];
        assert_eq!(found(&f, code), None);
        f.actions.push(at(1));
        assert_eq!(found(&f, code), Some(false));
        f.actions = vec![at(1); 80];
        assert_eq!(found(&f, code), Some(true));
        f.runs = vec![run(2, "run", RunKind::Product, Some(0))];
        assert_eq!(found(&f, code), None);
    }

    #[test]
    fn pulls_piling_thresholds() {
        let pull = Pull {
            repo: "o/r".into(),
            number: 1,
            head: "h".into(),
            draft: true,
            created: START,
        };
        let mut f = facts(at(5));
        for (open, expected) in [
            (1, None),
            (2, Some(false)),
            (3, Some(false)),
            (4, Some(true)),
        ] {
            f.pulls = Ok(vec![pull.clone(); open]);
            assert_eq!(found(&f, Code::PullsPiling), expected, "{open}");
        }
    }

    #[test]
    fn work_only_here_ages_from_its_oldest_part() {
        let code = Code::WorkOnlyHere;
        let mut f = facts(at(59));
        let mut r = repo();
        r.uncommitted = 1;
        r.only_here_since = Some(START);
        f.repos = vec![r];
        assert_eq!(found(&f, code), None);
        f.now = at(60);
        assert_eq!(found(&f, code), Some(false));
        f.now = at(180);
        assert_eq!(found(&f, code), Some(true));
        let what = signals(&f)
            .into_iter()
            .find(|s| s.code == code)
            .map(|s| s.what)
            .unwrap_or_default();
        assert!(
            what.contains("facturas") && !what.contains("trabajo/") && !what.contains("trabajo\\")
        );
        // an old commit already pushed says nothing of a file changed now
        f.repos[0].last_commit = Some(START);
        f.repos[0].only_here_since = Some(at(150));
        assert_eq!(found(&f, code), None);
        f.repos[0].uncommitted = 0;
        f.repos[0].only_here_since = Some(START);
        assert_eq!(found(&f, code), None);
    }

    #[test]
    fn docs_behind_needs_commits_and_an_old_or_missing_document() {
        let code = Code::DocsBehind;
        let mut f = facts(at(5));
        let mut r = repo();
        r.ahead = 4;
        r.last_commit = Some(at(300));
        f.repos = vec![r];
        assert_eq!(found(&f, code), None);
        f.repos[0].ahead = 5;
        assert_eq!(found(&f, code), Some(false));
        f.repos[0].last_doc = Some(at(181));
        assert_eq!(found(&f, code), None);
        f.repos[0].last_doc = Some(at(180));
        assert_eq!(found(&f, code), Some(false));
    }

    #[test]
    fn signals_come_in_the_order_of_their_codes() {
        let mut f = steady(140);
        f.incidents = Ok(vec![incident("high")]);
        f.refused_outside = Some(at(140));
        let codes: Vec<Code> = signals(&f).iter().map(|s| s.code).collect();
        assert_eq!(
            codes,
            [
                Code::Vulnerability,
                Code::OutsideScope,
                Code::NoRecentTest,
                Code::WaveTooLong
            ]
        );
    }
}
