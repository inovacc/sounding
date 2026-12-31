//! The open pull requests a session has to deal with, read from GitHub through `gh`. Read only.

use std::collections::HashSet;
use std::io::{ErrorKind, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::facts::{Pull, RepoNow};

/// How long one `gh` call may take: a session is waiting for the answer.
const LIMIT: Duration = Duration::from_secs(10);

/// The most characters of `gh`'s own error that are passed on.
const ERROR_CHARS: usize = 160;

/// The most rows asked for: an answer this long may have left some out.
const ROWS: usize = 100;

/// The open pull requests of the session in `repos`, oldest first: see [`of_session`].
pub(super) fn read(repos: &[RepoNow], since: i64) -> Result<Vec<Pull>, String> {
    read_with(repos, since, |name| {
        let mut gh = Command::new("gh");
        gh.args(["pr", "list", "--repo", name, "--state", "open"])
            .args(["--limit", &ROWS.to_string(), "--json"])
            .arg("number,headRefName,isDraft,createdAt,isCrossRepository");
        output_within(gh, LIMIT)
    })
}

/// [`read`] with the call to GitHub given: once for each distinct repository.
fn read_with(
    repos: &[RepoNow],
    since: i64,
    mut ask: impl FnMut(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<Pull>, String> {
    let mut asked = HashSet::new();
    let mut pulls = Vec::new();
    for name in repos.iter().filter_map(|r| r.name.as_deref()) {
        if !asked.insert(name.to_ascii_lowercase()) {
            continue;
        }
        let answer = serde_json::from_slice(&ask(name)?)
            .map_err(|_| "gh respondió algo que no es JSON".to_owned())?;
        pulls.extend(parse(name, &answer)?);
    }
    pulls.sort_by_key(|p| (p.created, p.number));
    Ok(of_session(pulls, repos, since))
}

/// What `command` printed, or why not. A process that passes `limit` is ended.
fn output_within(mut command: Command, limit: Duration) -> Result<Vec<u8>, String> {
    let until = Instant::now()
        .checked_add(limit)
        .ok_or_else(|| "el plazo para gh no es válido".to_owned())?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == ErrorKind::NotFound {
                "no se encontró gh en este equipo".to_owned()
            } else {
                short(&format!("no se pudo ejecutar gh: {e}"))
            }
        })?;
    // read while it runs: a full pipe would stop the process
    let out = drain(child.stdout.take());
    let err = drain(child.stderr.take());
    let late = || format!("gh no respondió en {} segundos", limit.as_secs());
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(50)),
            other => {
                // it may have ended on its own meanwhile, which is not a failure to report
                let _ = child.kill();
                let _ = child.wait();
                return Err(match other {
                    Err(e) => short(&format!("no se pudo esperar a gh: {e}")),
                    Ok(_) => late(),
                });
            }
        }
    };
    // a process gh left behind can hold the pipe open, so this wait has the same limit
    let rest = |from: mpsc::Receiver<Vec<u8>>| {
        from.recv_timeout(until.saturating_duration_since(Instant::now()))
            .map_err(|_| late())
    };
    if status.success() {
        return rest(out);
    }
    let said = rest(err)?;
    let said = String::from_utf8_lossy(&said);
    Err(said
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map_or_else(|| "gh falló sin decir por qué".to_owned(), short))
}

/// Reads `pipe` to its end in a thread of its own.
fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        // nothing is sent when the pipe cannot be read, and the caller sees the channel closed
        if let Some(mut pipe) = pipe
            && pipe.read_to_end(&mut bytes).is_ok()
        {
            let _ = send.send(bytes);
        }
    });
    receive
}

fn short(line: &str) -> String {
    line.chars().take(ERROR_CHARS).collect()
}

/// The rows of what `gh pr list` answered for `repo`, oldest first. Those from another repository are left out: a
/// fork's branch can have the name of the session's.
pub(super) fn parse(repo: &str, answer: &Value) -> Result<Vec<Pull>, String> {
    let rows = answer
        .as_array()
        .ok_or_else(|| "gh no respondió con una lista de pull requests".to_owned())?;
    if rows.len() == ROWS {
        return Err(format!(
            "la lista de pull requests de {repo} está cortada en {ROWS}: no se sabe cuántos hay"
        ));
    }
    let mut pulls = rows
        .iter()
        .filter_map(|row| match row["isCrossRepository"].as_bool() {
            Some(true) => None,
            Some(false) => Some(Ok(row)),
            None => Some(Err(format!(
                "gh no dijo de qué repositorio viene el pull request {}",
                row["number"]
            ))),
        })
        .map(|row: Result<&Value, String>| {
            let row = row?;
            let number = row["number"]
                .as_i64()
                .ok_or_else(|| "gh dio un pull request sin número".to_owned())?;
            let lacks = |what: &str| format!("gh no dijo {what} del pull request {number}");
            Ok(Pull {
                repo: repo.to_owned(),
                number,
                head: row["headRefName"]
                    .as_str()
                    .ok_or_else(|| lacks("la rama"))?
                    .to_owned(),
                draft: row["isDraft"]
                    .as_bool()
                    .ok_or_else(|| lacks("si es borrador"))?,
                created: row["createdAt"]
                    .as_str()
                    .and_then(unix_of)
                    .ok_or_else(|| lacks("la fecha"))?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    pulls.sort_by_key(|p| (p.created, p.number));
    Ok(pulls)
}

/// Unix seconds of `2026-12-31T16:04:55Z`, the one form GitHub writes.
fn unix_of(stamp: &str) -> Option<i64> {
    let b = stamp.as_bytes();
    let marks = [
        (4, b'-'),
        (7, b'-'),
        (10, b'T'),
        (13, b':'),
        (16, b':'),
        (19, b'Z'),
    ];
    if b.len() != 20 || marks.iter().any(|&(i, c)| b.get(i) != Some(&c)) {
        return None;
    }
    let number = |from: usize, to: usize| {
        b.get(from..to)?.iter().try_fold(0_i64, |n, c| {
            c.is_ascii_digit()
                .then(|| n.saturating_mul(10).saturating_add(i64::from(c - b'0')))
        })
    };
    let (y, m, d) = (number(0, 4)?, number(5, 7)?, number(8, 10)?);
    let (h, mi, s) = (number(11, 13)?, number(14, 16)?, number(17, 19)?);
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let last = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if !(1..=last).contains(&d) || h > 23 || mi > 59 || s > 59 {
        return None;
    }
    // days from the civil date (Howard Hinnant): the year starts in March, so the leap day is its last
    let y = if m <= 2 { y.saturating_sub(1) } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era
        .saturating_mul(146_097)
        .saturating_add(doe)
        .saturating_sub(719_468);
    Some(
        days.saturating_mul(86_400)
            .saturating_add(h * 3600 + mi * 60 + s),
    )
}

/// Those of `pulls` that are in a repository of `repos` and whose branch is the one checked out there or that were opened
/// from `since` on. GitHub does not say which session opened one: another session in the same repository counts too.
fn of_session(pulls: Vec<Pull>, repos: &[RepoNow], since: i64) -> Vec<Pull> {
    pulls
        .into_iter()
        .filter(|p| {
            repos.iter().any(|r| {
                r.name
                    .as_deref()
                    .is_some_and(|n| n.eq_ignore_ascii_case(&p.repo))
                    && (p.created >= since || r.branch.as_deref() == Some(p.head.as_str()))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::json;

    use super::*;

    fn here(name: Option<&str>, branch: Option<&str>) -> RepoNow {
        RepoNow {
            root: PathBuf::new(),
            name: name.map(str::to_owned),
            branch: branch.map(str::to_owned),
            base: "main".to_owned(),
            ahead: 0,
            unpushed: 0,
            uncommitted: 0,
            last_commit: None,
            last_doc: None,
            only_here_since: None,
        }
    }

    fn row(number: i64, head: &str, created: &str) -> Value {
        json!({
            "number": number, "headRefName": head, "isDraft": false, "createdAt": created,
            "isCrossRepository": false,
        })
    }

    fn numbers(pulls: &[Pull]) -> Vec<i64> {
        pulls.iter().map(|p| p.number).collect()
    }

    #[test]
    fn rows_become_pulls_oldest_first() {
        let answer = json!([
            row(9, "feat/b", "2026-12-31T16:04:55Z"),
            {"number": 4, "headRefName": "feat/a", "isDraft": true, "createdAt": "1970-01-02T00:00:01Z",
             "isCrossRepository": false},
        ]);
        let pulls = parse("acme/app", &answer).expect("parsed");
        assert_eq!(numbers(&pulls), [4, 9]);
        assert_eq!(
            pulls.first(),
            Some(&Pull {
                repo: "acme/app".to_owned(),
                number: 4,
                head: "feat/a".to_owned(),
                draft: true,
                created: 86_401,
            })
        );
        assert_eq!(parse("acme/app", &json!([])), Ok(Vec::new()));
    }

    #[test]
    fn an_answer_that_is_not_a_list_or_a_row_that_lacks_something_is_refused() {
        assert!(parse("acme/app", &json!({"message": "Not Found"})).is_err());
        let err = parse("acme/app", &json!([{"isCrossRepository": false}])).expect_err("no number");
        assert!(err.contains("número"), "{err}");
        for field in ["headRefName", "isDraft", "createdAt", "isCrossRepository"] {
            let mut one = row(7, "x", "2026-01-01T00:00:00Z");
            one.as_object_mut().expect("object").remove(field);
            assert!(parse("acme/app", &json!([one])).is_err(), "{field}");
        }
        let mut odd = row(7, "x", "2026-01-01T00:00:00Z");
        odd["isCrossRepository"] = json!("no");
        assert!(parse("acme/app", &json!([odd])).is_err());
    }

    #[test]
    fn a_github_date_is_read_as_unix_seconds() {
        assert_eq!(unix_of("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix_of("2000-02-29T12:00:00Z"), Some(951_825_600));
        assert_eq!(unix_of("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(unix_of("2026-01-01T23:59:59Z"), Some(1_767_311_999));
        for bad in [
            "",
            "2026-12-31",
            "2026-12-31T16:04:55+00:00",
            "2026-13-01T00:00:00Z",
            "2026-02-29T00:00:00Z",
            "2100-02-29T00:00:00Z",
            "2026-04-31T00:00:00Z",
            "2026-01-00T00:00:00Z",
            "2026-01-01T24:00:00Z",
            "2026-01-01T00:60:00Z",
            "2026-01-01T00:00:60Z",
            "2026-0a-01T00:00:00Z",
        ] {
            assert_eq!(unix_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_fork_row_with_the_same_branch_name_is_not_the_sessions() {
        let mut fork = row(2, "main", "2026-01-02T00:00:00Z");
        fork["isCrossRepository"] = json!(true);
        let answer = json!([fork, row(1, "main", "2026-01-01T00:00:00Z")]);
        let pulls = parse("acme/app", &answer).expect("parsed");
        assert_eq!(numbers(&pulls), [1]);
    }

    #[test]
    fn a_list_of_a_hundred_rows_is_cut_and_refused() {
        let rows = |n| {
            Value::Array(
                (0..n)
                    .map(|i| row(i, "x", "2026-01-01T00:00:00Z"))
                    .collect(),
            )
        };
        assert_eq!(parse("acme/app", &rows(99)).map(|p| p.len()), Ok(99));
        let err = parse("acme/app", &rows(100)).expect_err("cut");
        assert!(err.contains("cortada"), "{err}");
    }

    #[test]
    fn only_the_branches_worked_on_stay_and_the_name_ignores_case() {
        let answer = json!([
            row(1, "feat/a", "2026-01-01T00:00:00Z"),
            row(2, "feat/other", "2026-01-02T00:00:00Z"),
            row(3, "Feat/A", "2026-01-03T00:00:00Z"),
        ]);
        let pulls = parse("Acme/App", &answer).expect("parsed");
        let mine = [here(Some("acme/app"), Some("feat/a"))];
        let kept = of_session(pulls.clone(), &mine, i64::MAX);
        assert_eq!(numbers(&kept), [1]);
        let from_second = 1_767_312_000; // 2026-01-02T00:00:00Z
        let kept = of_session(pulls.clone(), &mine, from_second);
        assert_eq!(numbers(&kept), [1, 2, 3]);
        let kept = of_session(pulls.clone(), &mine, from_second + 1);
        assert_eq!(numbers(&kept), [1, 3]);
        assert!(
            of_session(
                pulls.clone(),
                &[here(Some("acme/web"), Some("feat/a"))],
                i64::MAX
            )
            .is_empty()
        );
        assert!(of_session(pulls, &[here(Some("acme/app"), None)], i64::MAX).is_empty());
    }

    #[test]
    fn each_repository_is_asked_once_and_one_without_a_name_not_at_all() {
        let mut calls = Vec::new();
        let repos = [
            here(Some("acme/app"), Some("feat/a")),
            here(Some("ACME/app"), Some("feat/b")),
            here(Some("acme/web"), Some("feat/c")),
            here(None, Some("feat/a")),
        ];
        let pulls = read_with(&repos, i64::MAX, |name| {
            calls.push(name.to_owned());
            let answer = if name == "acme/web" {
                json!([row(5, "feat/c", "2026-01-01T00:00:00Z")])
            } else {
                json!([
                    row(8, "feat/b", "2026-01-03T00:00:00Z"),
                    row(6, "feat/a", "2026-01-02T00:00:00Z"),
                ])
            };
            Ok(answer.to_string().into_bytes())
        })
        .expect("read");
        assert_eq!(calls, ["acme/app", "acme/web"]);
        assert_eq!(numbers(&pulls), [5, 6, 8]);
        let none = read_with(&[here(None, Some("x"))], i64::MAX, |_| {
            Err("asked".to_owned())
        });
        assert_eq!(none, Ok(Vec::new()));
    }

    #[test]
    fn the_first_failure_is_the_answer() {
        let repos = [here(Some("acme/app"), None), here(Some("acme/web"), None)];
        let mut calls = 0;
        let said = read_with(&repos, i64::MAX, |_| {
            calls += 1;
            Err("HTTP 404".to_owned())
        });
        assert_eq!((said, calls), (Err("HTTP 404".to_owned()), 1));
        assert!(read_with(&repos, i64::MAX, |_| Ok(b"<html>".to_vec())).is_err());
    }

    #[test]
    fn a_missing_program_and_a_failing_one_are_told_apart() {
        let gone = output_within(Command::new("sounding-no-such-program"), LIMIT);
        assert_eq!(gone, Err("no se encontró gh en este equipo".to_owned()));
        let mut fails = Command::new("cmd");
        fails.args(["/c", "echo boom 1>&2 & exit 1"]);
        assert_eq!(output_within(fails, LIMIT), Err("boom".to_owned()));
        let mut works = Command::new("cmd");
        works.args(["/c", "echo []"]);
        let out = output_within(works, LIMIT).expect("output");
        assert_eq!(String::from_utf8_lossy(&out).trim(), "[]");
        assert_eq!(short(&"ñ".repeat(161)).chars().count(), 160);
    }

    #[test]
    fn a_program_that_passes_the_limit_is_ended() {
        // a loop inside cmd itself: ending cmd ends it, with no child left behind
        let mut forever = Command::new("cmd");
        forever.args(["/c", "for /l %i in (1,0,2) do @rem"]);
        let started = Instant::now();
        let said = output_within(forever, Duration::from_secs(1));
        assert_eq!(said, Err("gh no respondió en 1 segundos".to_owned()));
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
