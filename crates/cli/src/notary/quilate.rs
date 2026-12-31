//! What Quilate did for one session, read out of its history file: one turn a line, tab-separated, `ended`, `session`,
//! `target` and then `key=value` fields. A line that is not a turn or cannot be read is skipped, so that one odd line
//! never hides the rest. Of the command only the task's name is kept.

use super::facts::{Run, RunKind};

/// The turns of `session_name`, oldest first.
pub(super) fn runs(log: &str, session_name: &str) -> Vec<Run> {
    let mut found: Vec<Run> = log.lines().filter_map(|l| turn(l, session_name)).collect();
    found.sort_by_key(|r| r.at);
    found
}

/// How many of the latest runs of the same task and target ended in a failure, counting back from the newest run that
/// has an exit. A turn without a `task` command names no task, so it is never taken as the same as another one.
pub(super) fn same_failure(runs: &[Run]) -> usize {
    let ended = runs.iter().rev().filter(|r| r.exit.is_some());
    let Some(last) = ended.clone().next() else {
        return 0;
    };
    let most = if last.task.is_empty() { 1 } else { usize::MAX };
    ended
        .filter(|r| r.task == last.task && r.target == last.target)
        .take_while(|r| r.exit != Some(0))
        .take(most)
        .count()
}

fn turn(line: &str, session_name: &str) -> Option<Run> {
    let mut fields = line.split('\t');
    let at = unix_seconds(fields.next()?)?;
    if fields.next()? != session_name {
        return None;
    }
    let target = fields.next()?;
    // Other notes share the file; only a line that says how it ended is a turn.
    let ended = fields.next()?.strip_prefix("exit=")?;
    let (mut started, mut waited, mut minutes, mut task) = (None, None, None, String::new());
    for field in fields {
        match field.split_once('=') {
            Some(("started", v)) => started = unix_seconds(v),
            Some(("waited_s", v)) => waited = v.parse::<i64>().ok(),
            // A turn that left the queue says its wait in minutes.
            Some(("waited", v)) => minutes = v.parse::<i64>().ok(),
            Some(("cmd", v)) => task = task_name(v),
            _ => {}
        }
    }
    Some(Run {
        at,
        started,
        waited: waited
            .or_else(|| minutes.map(|m| m.saturating_mul(60)))
            .unwrap_or(0),
        target: target.to_owned(),
        kind: kind(&task),
        task,
        // `out-of-queue`, `?` and the like are not exit codes.
        exit: ended.parse().ok(),
    })
}

/// The task a `task` command names, or nothing for any other command. Of several, the first that is a test, else the
/// first that runs the product: `task build:cli check` checked something.
fn task_name(command: &str) -> String {
    let mut words = command.split_whitespace();
    let program = words.next().unwrap_or("");
    let program = program.rsplit(['\\', '/']).next().unwrap_or(program);
    if !program.eq_ignore_ascii_case("task") && !program.eq_ignore_ascii_case("task.exe") {
        return String::new();
    }
    let mut named: Vec<&str> = Vec::new();
    while let Some(word) = words.next() {
        if matches!(word, "--dir" | "-d" | "--taskfile" | "-t") {
            words.next();
        } else if word == "--" {
            break;
        } else if !word.starts_with('-') && !word.contains('=') {
            // Anything else is a piece of a path or of a quoted argument, which is not kept.
            let is_name = word
                .chars()
                .all(|c| c.is_alphanumeric() || matches!(c, ':' | '-' | '_' | '.'));
            if !is_name {
                break;
            }
            named.push(word);
        }
    }
    [RunKind::Test, RunKind::Product]
        .into_iter()
        .find_map(|k| named.iter().find(|n| kind(n) == k))
        .or(named.first())
        .map_or_else(String::new, |n| (*n).to_owned())
}

fn kind(task: &str) -> RunKind {
    // a format check runs nothing of the product
    if task.split(':').next() == Some("fmt") {
        return RunKind::Other;
    }
    let has = |names: &[&str]| task.split([':', '-']).any(|part| names.contains(&part));
    if has(&["test", "check", "e2e", "lint", "typecheck"]) {
        RunKind::Test
    } else if has(&["build", "package"]) {
        RunKind::Build
    } else if has(&["install", "run", "dev", "demo"]) {
        RunKind::Product
    } else {
        RunKind::Other
    }
}

/// `YYYY-MM-DDTHH:MM:SS`, an optional fraction, then `Z` or `±HH:MM`, as Unix seconds.
fn unix_seconds(text: &str) -> Option<i64> {
    let number = |from: usize, to: usize| -> Option<i64> {
        let digits = text.get(from..to)?;
        if digits.bytes().all(|b| b.is_ascii_digit()) {
            digits.parse().ok()
        } else {
            None
        }
    };
    let is = |at: usize, mark: u8| text.as_bytes().get(at) == Some(&mark);
    if !(is(4, b'-') && is(7, b'-') && is(10, b'T') && is(13, b':') && is(16, b':')) {
        return None;
    }
    let (year, month, day) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (hour, minute, second) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=month_days).contains(&day) || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let mut zone = text.get(19..)?;
    if let Some(fraction) = zone.strip_prefix('.') {
        zone = fraction.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    let offset = if zone == "Z" {
        0
    } else {
        let sign = match zone.as_bytes().first()? {
            b'+' => 1,
            b'-' => -1,
            _ => return None,
        };
        let from = text.len().checked_sub(5)?;
        if zone.len() != 6 || !is(from + 2, b':') {
            return None;
        }
        sign * (number(from, from + 2)? * 3600 + number(from + 3, from + 5)? * 60)
    };
    // Days since 1970-01-01, with the year taken to start in March so that the leap day ends it.
    let y = if month <= 2 { year - 1 } else { year };
    let of_era = y.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let days =
        y.div_euclid(400) * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468;
    Some(days * 86_400 + hour * 3600 + minute * 60 + second - offset)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn of session `demo` that ran `command` on `target` and ended at `10:<minute>`.
    fn line(minute: u8, target: &str, exit: &str, command: &str) -> String {
        format!(
            "2026-12-31T10:{minute:02}:00+00:00\tdemo\t{target}\texit={exit}\tstarted=2026-12-31T09:00:00+00:00\tcmd={command}\r\n"
        )
    }

    fn failures(turns: &[(&str, &str, &str)]) -> usize {
        let log: String = (0_u8..)
            .zip(turns)
            .map(|(i, (target, exit, command))| line(i, target, exit, command))
            .collect();
        same_failure(&runs(&log, "demo"))
    }

    #[test]
    fn a_turn_that_ran_is_read_whole_and_keeps_only_the_task() {
        let log = "2026-12-31T16:04:55+00:00\tdemo\tshop/install\texit=0\tstarted=2026-12-31T15:58:08+00:00\t\
                   available=11.1\tmax=3\tsource=memory\twaited_s=424\tcmd=task install:cli JOBS={jobs}\r\n";
        assert_eq!(
            runs(log, "demo"),
            vec![Run {
                at: 1_798_733_095,
                started: Some(1_798_732_688),
                waited: 424,
                target: "shop/install".to_owned(),
                task: "install:cli".to_owned(),
                kind: RunKind::Product,
                exit: Some(0),
            }]
        );
    }

    #[test]
    fn a_turn_that_left_the_queue_has_no_exit_and_its_wait_is_in_minutes() {
        let log = "2026-12-31T16:24:16+00:00\tdemo\tshop/one\texit=out-of-queue\twaited=30\tplace=2026-12-31T15:54:00+00:00\n";
        let found = runs(log, "demo");
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].exit, found[0].waited, found[0].started),
            (None, 1800, None)
        );
        assert_eq!(
            (found[0].task.as_str(), found[0].kind),
            ("", RunKind::Other)
        );
    }

    #[test]
    fn what_is_not_a_turn_of_this_session_is_skipped() {
        let log = [
            "",
            "garbage",
            "2026-12-31T10:00:00+00:00\tother\tshop/one\texit=0",
            "2026-12-31T10:00:00+00:00\tdemo\tshop/one\tlight-compiler=link\tpid=7",
            "yesterday\tdemo\tshop/one\texit=0",
            "2026-12-31T10:00:00+00:00\tdemo\tshop/one",
        ]
        .join("\n");
        assert_eq!(runs(&log, "demo"), Vec::new());
        assert_eq!(runs("", "demo"), Vec::new());
    }

    #[test]
    fn turns_come_out_oldest_first_and_odd_exits_are_read() {
        let log = line(5, "shop/one", "-1073740791", "task test")
            + &line(1, "shop/one", "?", "task test");
        let exits: Vec<Option<i64>> = runs(&log, "demo").iter().map(|r| r.exit).collect();
        assert_eq!(exits, vec![None, Some(-1_073_740_791)]);
    }

    #[test]
    fn the_task_name_is_found_past_the_program_and_its_flags() {
        assert_eq!(task_name("task test:pkg -- -p x"), "test:pkg");
        assert_eq!(task_name(r"C:\tools\Task.exe --dir cli build"), "build");
        assert_eq!(task_name("task -t other.yml --force JOBS=2 lint"), "lint");
        assert_eq!(task_name("task build:cli check JOBS=2"), "check");
        assert_eq!(task_name("task build:cli install:cli"), "install:cli");
        assert_eq!(task_name("task fmt build -- test"), "fmt");
        assert_eq!(task_name("cargo test"), "");
        assert_eq!(task_name("task"), "");
        assert_eq!(task_name(r"task sub\file"), "");
        assert_eq!(task_name("task -- test"), "");
    }

    #[test]
    fn the_kind_comes_from_whole_parts_of_the_name() {
        for name in ["test", "test:e2e", "lint:rust", "ui:typecheck", "e2e"] {
            assert_eq!(kind(name), RunKind::Test, "{name}");
        }
        for name in ["build:release", "package", "build:dev"] {
            assert_eq!(kind(name), RunKind::Build, "{name}");
        }
        for name in ["install:cli", "run", "run-dev", "demo"] {
            assert_eq!(kind(name), RunKind::Product, "{name}");
        }
        for name in [
            "",
            "fmt",
            "fmt:check",
            "latest",
            "contest",
            "runner",
            "rebuild",
        ] {
            assert_eq!(kind(name), RunKind::Other, "{name}");
        }
    }

    #[test]
    fn failures_in_a_row_are_counted_for_the_same_task_and_target() {
        let t = "task test";
        assert_eq!(failures(&[]), 0);
        assert_eq!(failures(&[("a/x", "1", t)]), 1);
        assert_eq!(failures(&[("a/x", "1", t), ("a/x", "0", t)]), 0);
        assert_eq!(
            failures(&[
                ("a/x", "1", t),
                ("a/x", "0", t),
                ("a/x", "101", t),
                ("a/x", "1", t)
            ]),
            2
        );
        // another task, another target or a turn that never ran do not break the row
        assert_eq!(
            failures(&[
                ("a/x", "1", t),
                ("a/x", "0", "task fmt"),
                ("b/y", "0", t),
                ("a/x", "1", t),
                ("a/x", "out-of-queue", t),
            ]),
            2
        );
    }

    #[test]
    fn unnamed_commands_are_never_the_same_one() {
        assert_eq!(
            failures(&[("a/x", "1", "cargo test"), ("a/x", "1", "cargo test")]),
            1
        );
    }

    #[test]
    fn dates_are_turned_into_unix_seconds_with_their_offset() {
        assert_eq!(unix_seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix_seconds("1970-01-01T00:00:00.250+00:00"), Some(0));
        assert_eq!(unix_seconds("1969-12-31T21:00:00-03:00"), Some(0));
        assert_eq!(unix_seconds("1970-01-01T05:30:00+05:30"), Some(0));
        assert_eq!(unix_seconds("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(unix_seconds("2028-02-29T00:00:00Z"), Some(1_835_395_200));
    }

    #[test]
    fn a_date_that_cannot_be_read_gives_nothing() {
        for text in [
            "",
            "2026-12-31",
            "2026-12-31T10:00:00",
            "2027-02-29T00:00:00Z",
            "2026-13-01T00:00:00Z",
            "2026-12-00T00:00:00Z",
            "2026-12-31T24:00:00Z",
            "2026-12-31T10:00:00+0000",
            "2026-12-31T10:00:00 00:00",
            "2026-12-31T10:+0:00Z",
        ] {
            assert_eq!(unix_seconds(text), None, "{text}");
        }
    }
}
