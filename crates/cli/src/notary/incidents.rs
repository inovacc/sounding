//! The open vulnerabilities GitHub already lists (Dependabot alerts) for the repositories a session writes in. GitHub
//! is the witness: nothing a session says opens or closes one. It only reads.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use git2::Repository;
use project::worktree::base_resolved;
use serde_json::Value;

use super::facts::{Incident, RepoNow};

/// How long one `gh` call may take.
const LIMIT: Duration = Duration::from_secs(10);

/// The page size asked for: an answer this long may have more behind it.
const PAGE: usize = 100;

/// Seconds since 1970 of a date as GitHub writes it, `2026-12-31T16:04:55Z`.
fn unix(text: &str) -> Option<i64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let numbers = |part: &str, sep: char, widths: [usize; 3]| -> Option<[i64; 3]> {
        let mut fields = part.split(sep);
        let mut out = [0; 3];
        for (slot, width) in out.iter_mut().zip(widths) {
            let field = fields.next()?;
            if field.len() != width || !field.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *slot = field.parse().ok()?;
        }
        fields.next().is_none().then_some(out)
    };
    let [year, month, day] = numbers(date, '-', [4, 2, 2])?;
    let [hour, minute, second] = numbers(time, ':', [2, 2, 2])?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if day < 1 || day > days_in_month || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    // days from 1970-01-01, counting years that start in March so the leap day is the last one
    let y = if month <= 2 {
        year.checked_sub(1)?
    } else {
        year
    };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era
        .checked_mul(146_097)?
        .checked_add(doe)?
        .checked_sub(719_468)?;
    days.checked_mul(86_400)?
        .checked_add(hour * 3_600 + minute * 60 + second)
}

/// Lower comes first. A word GitHub has not used before counts as high: it must not sink to the bottom.
fn rank(severity: &str) -> u8 {
    match severity {
        "critical" => 0,
        "medium" => 2,
        "low" => 3,
        _ => 1,
    }
}

fn sort(incidents: &mut [Incident]) {
    incidents.sort_by(|a, b| {
        (rank(&a.severity), a.since, &a.repo, &a.id, &a.package).cmp(&(
            rank(&b.severity),
            b.since,
            &b.repo,
            &b.id,
            &b.package,
        ))
    });
}

/// One alert of the list; `None` when it is not open.
fn alert(repo: &str, v: &Value) -> Result<Option<Incident>, String> {
    let text = |path: &str| {
        v.pointer(path)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let need = |path: &str, what: &str| {
        text(path).ok_or_else(|| format!("{repo}: una alerta de Dependabot llega sin {what}"))
    };
    if need("/state", "estado")? != "open" {
        return Ok(None);
    }
    let id = need("/security_advisory/ghsa_id", "identificador de aviso")?;
    let package = need("/dependency/package/name", "paquete")?;
    let since = unix(need("/created_at", "fecha")?)
        .ok_or_else(|| format!("{repo}: la fecha de la alerta {id} no se puede leer"))?;
    Ok(Some(Incident {
        repo: repo.to_owned(),
        id: id.to_owned(),
        package: package.to_owned(),
        severity: text("/security_advisory/severity")
            .unwrap_or_default()
            .to_owned(),
        since,
        fixed_in: text("/security_vulnerability/first_patched_version/identifier")
            .map(str::to_owned),
    }))
}

/// Reads what `gh api repos/<repo>/dependabot/alerts` answered: the open ones, each advisory of a package once, worst
/// and oldest first.
pub(super) fn parse(repo: &str, answer: &Value) -> Result<Vec<Incident>, String> {
    let list = answer
        .as_array()
        .ok_or_else(|| format!("{repo}: GitHub no contestó con una lista de alertas"))?;
    let mut found: Vec<Incident> = Vec::new();
    for v in list {
        let Some(new) = alert(repo, v)? else {
            continue;
        };
        match found
            .iter_mut()
            .find(|i| i.id == new.id && i.package == new.package)
        {
            Some(old) => {
                old.since = old.since.min(new.since);
                // the same advisory seen from two manifests: keep the worse severity and any fix
                if rank(&new.severity) < rank(&old.severity) {
                    old.severity = new.severity;
                }
                old.fixed_in = old.fixed_in.take().or(new.fixed_in);
            }
            None => found.push(new),
        }
    }
    sort(&mut found);
    Ok(found)
}

/// Leaves out the ones `docs/ISSUES.md` names: limitations accepted on purpose.
pub(super) fn accepted(incidents: Vec<Incident>, issues: &str) -> Vec<Incident> {
    let named = |id: &str| {
        issues
            .split(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'))
            .any(|word| word.eq_ignore_ascii_case(id))
    };
    incidents.into_iter().filter(|i| !named(&i.id)).collect()
}

/// Reads a pipe to its end in a thread, so a long answer does not block the process that writes it.
fn drain(pipe: Option<impl Read + Send + 'static>) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe
            && pipe.read_to_end(&mut bytes).is_ok()
        {
            // nobody is listening when the process was ended for taking too long
            let _ = send.send(bytes);
        }
    });
    receive
}

/// Runs `command` for at most `limit` and gives what it printed, or why it did not.
fn within(command: &mut Command, limit: Duration) -> Result<Vec<u8>, String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("no se pudo arrancar: {e}"))?;
    let (out, err) = (drain(child.stdout.take()), drain(child.stderr.take()));
    let started = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if started.elapsed() < limit => {
                std::thread::sleep(Duration::from_millis(50));
            }
            ended => {
                // it is our own process; nothing to do if it ended in between
                let _ = child.kill();
                let _ = child.wait();
                return Err(match ended {
                    Err(e) => format!("no se pudo esperar: {e}"),
                    Ok(_) => format!("sin respuesta en {} s", limit.as_secs()),
                });
            }
        }
    };
    let grace = Duration::from_secs(2);
    if status.success() {
        return out
            .recv_timeout(grace)
            .map_err(|_| "no se pudo leer su respuesta".to_owned());
    }
    let said = err.recv_timeout(grace).unwrap_or_default();
    let said = String::from_utf8_lossy(&said);
    Err(said.lines().next().unwrap_or("falló").trim().to_owned())
}

fn ask_gh(name: &str) -> Result<Value, String> {
    let endpoint = format!("repos/{name}/dependabot/alerts?state=open&per_page={PAGE}");
    let mut gh = Command::new("gh");
    gh.args(["api", &endpoint]).env("GH_PROMPT_DISABLED", "1");
    let bytes = within(&mut gh, LIMIT)?;
    serde_json::from_slice(&bytes).map_err(|e| format!("la respuesta no es JSON: {e}"))
}

/// Why the alerts of `name` are not known, in words for a person.
fn unknown(name: &str, why: &str) -> String {
    let why = if why.contains("HTTP 403") || why.contains("HTTP 404") {
        "GitHub no deja ver sus alertas de Dependabot (apagadas, sin permiso o demasiadas llamadas)"
    } else {
        why
    };
    format!("No se sabe si {name} tiene vulnerabilidades: {why}")
}

/// `docs/ISSUES.md` as the base holds it, on its remote when known. Not the working folder: what a session writes there,
/// committed or not, accepts nothing until it reaches the base. Anything that cannot be read accepts nothing.
fn issues_of(root: &Path, base: &str) -> String {
    let read = || -> Result<String, git2::Error> {
        let repo = Repository::open(root)?;
        let mut name = base_resolved(&repo, base);
        if !name.starts_with("refs/") {
            name = format!("refs/heads/{name}");
        }
        let tree = repo.find_commit(repo.refname_to_id(&name)?)?.tree()?;
        let entry = tree.get_path(Path::new("docs/ISSUES.md"))?;
        let blob = repo.find_blob(entry.id())?;
        Ok(String::from_utf8_lossy(blob.content()).into_owned())
    };
    read().unwrap_or_default()
}

fn read_with(
    repos: &[RepoNow],
    ask: impl Fn(&str) -> Result<Value, String>,
) -> Result<Vec<Incident>, String> {
    let mut asked: Vec<&str> = Vec::new();
    let mut found = Vec::new();
    for repo in repos {
        let Some(name) = repo.name.as_deref() else {
            continue;
        };
        if asked.iter().any(|a| a.eq_ignore_ascii_case(name)) {
            continue;
        }
        asked.push(name);
        let answer = ask(name).map_err(|why| unknown(name, &why))?;
        let cut = answer.as_array().is_some_and(|list| list.len() >= PAGE);
        let open = accepted(parse(name, &answer)?, &issues_of(&repo.root, &repo.base));
        // a cut list may hide worse ones; with a critical or high one in hand the session is already told to act
        if cut && !open.iter().any(|i| rank(&i.severity) <= 1) {
            return Err(unknown(name, "la lista de alertas llega cortada en 100"));
        }
        found.extend(open);
    }
    sort(&mut found);
    Ok(found)
}

/// The open vulnerabilities of the repositories of `repos` that are on GitHub, one question for each. When one cannot
/// be read the whole answer is `Err`: not known is never reported as clean.
pub(super) fn read(repos: &[RepoNow]) -> Result<Vec<Incident>, String> {
    read_with(repos, ask_gh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    fn raw(id: &str, package: &str, severity: &str, created: &str) -> Value {
        json!({
            "state": "open",
            "created_at": created,
            "security_advisory": { "ghsa_id": id, "severity": severity },
            "dependency": { "package": { "name": package } },
            "security_vulnerability": { "first_patched_version": null },
        })
    }

    const NEW: &str = "2026-12-31T16:04:55Z";
    const OLD: &str = "2026-01-01T00:00:00Z";

    fn repo(root: PathBuf, name: Option<&str>) -> RepoNow {
        RepoNow {
            root,
            name: name.map(str::to_owned),
            branch: None,
            base: "main".to_owned(),
            ahead: 0,
            unpushed: 0,
            uncommitted: 0,
            last_commit: None,
            last_doc: None,
            only_here_since: None,
        }
    }

    fn ids(found: &[Incident]) -> Vec<&str> {
        found.iter().map(|i| i.id.as_str()).collect()
    }

    #[test]
    fn a_github_date_becomes_unix_seconds() {
        assert_eq!(unix("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(unix("2000-03-01T00:00:00Z"), Some(951_868_800));
        assert_eq!(unix("2024-02-29T23:59:59Z"), Some(1_709_251_199));
        assert_eq!(unix("2025-02-29T00:00:00Z"), None);
        assert_eq!(unix("2026-13-01T00:00:00Z"), None);
        assert_eq!(unix("2026-12-31T24:00:00Z"), None);
        assert_eq!(unix("2026-12-31 16:04:55"), None);
        assert_eq!(unix(""), None);
    }

    #[test]
    fn an_open_alert_is_read_with_its_fix() {
        let mut one = raw("GHSA-aaaa-bbbb-cccc", "tar", "high", "1970-01-02T00:00:00Z");
        one["security_vulnerability"]["first_patched_version"] = json!({"identifier": "0.4.46"});
        let found = parse("o/r", &json!([one])).expect("a list");
        assert_eq!(
            found,
            vec![Incident {
                repo: "o/r".to_owned(),
                id: "GHSA-aaaa-bbbb-cccc".to_owned(),
                package: "tar".to_owned(),
                severity: "high".to_owned(),
                since: 86_400,
                fixed_in: Some("0.4.46".to_owned()),
            }]
        );
    }

    #[test]
    fn worst_and_oldest_come_first_and_closed_ones_are_left_out() {
        let mut closed = raw("closed", "p", "critical", OLD);
        closed["state"] = json!("fixed");
        let answer = json!([
            raw("low", "p", "low", OLD),
            raw("medium", "p", "medium", OLD),
            raw("high-new", "p", "high", NEW),
            raw("odd", "p", "severe", "2026-06-01T00:00:00Z"),
            raw("high-old", "p", "high", OLD),
            raw("critical", "p", "critical", NEW),
            closed,
        ]);
        let found = parse("o/r", &answer).expect("a list");
        assert_eq!(
            ids(&found),
            ["critical", "high-old", "odd", "high-new", "medium", "low"]
        );
        assert_eq!(found[2].severity, "severe");
    }

    #[test]
    fn the_same_advisory_on_a_package_counts_once_from_its_first_day() {
        let answer = json!([
            raw("g", "tar", "high", NEW),
            raw("g", "tar", "high", OLD),
            raw("g", "zip", "high", NEW),
        ]);
        let found = parse("o/r", &answer).expect("a list");
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].package, "tar");
        assert_eq!(Some(found[0].since), unix(OLD));
    }

    #[test]
    fn what_cannot_be_read_is_an_error_and_an_empty_list_is_clean() {
        assert_eq!(parse("o/r", &json!([])), Ok(Vec::new()));
        assert!(parse("o/r", &json!({"message": "Not Found"})).is_err());
        for gone in ["state", "created_at", "security_advisory", "dependency"] {
            let mut one = raw("g", "p", "high", NEW);
            one.as_object_mut().expect("an object").remove(gone);
            assert!(parse("o/r", &json!([one])).is_err(), "without {gone}");
        }
        assert!(parse("o/r", &json!([raw("g", "p", "high", "yesterday")])).is_err());
    }

    #[test]
    fn only_a_whole_word_in_issues_accepts_an_alert() {
        let found =
            parse("o/r", &json!([raw("GHSA-aaaa-bbbb-cccc", "p", "low", OLD)])).expect("a list");
        for text in ["| GHSA-aaaa-bbbb-cccc |", "see (ghsa-aaaa-bbbb-cccc)."] {
            assert!(accepted(found.clone(), text).is_empty(), "{text}");
        }
        for text in ["", "GHSA-aaaa-bbbb-ccccd", "XGHSA-aaaa-bbbb-cccc"] {
            assert_eq!(accepted(found.clone(), text), found, "{text}");
        }
    }

    /// A repository whose `main` holds `docs/ISSUES.md` with `text`.
    fn base_with(tag: &str, text: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("after 1970")
            .as_nanos();
        let root = std::env::temp_dir().join(format!("notary-incidents-{tag}-{nanos}"));
        std::fs::create_dir_all(root.join("docs")).expect("a folder");
        let mut options = git2::RepositoryInitOptions::new();
        options.initial_head("main");
        let repo = Repository::init_opts(&root, &options).expect("init");
        std::fs::write(root.join("docs").join("ISSUES.md"), text).expect("a file");
        let mut index = repo.index().expect("index");
        index.add_path(Path::new("docs/ISSUES.md")).expect("added");
        let tree = repo
            .find_tree(index.write_tree().expect("tree"))
            .expect("found");
        let by = git2::Signature::now("t", "t@example.invalid").expect("signature");
        repo.commit(Some("HEAD"), &by, &by, "base", &tree, &[])
            .expect("commit");
        root
    }

    #[test]
    fn only_what_the_base_holds_accepts() {
        let root = base_with("base", "accepted: committed");
        std::fs::write(root.join("docs").join("ISSUES.md"), "uncommitted").expect("a file");
        assert_eq!(issues_of(&root, "main"), "accepted: committed");
        assert_eq!(issues_of(&root, "no-such-branch"), "");
        let answer = json!([
            raw("committed", "p", "low", OLD),
            raw("uncommitted", "p", "low", OLD),
        ]);
        let found = read_with(&[repo(root.clone(), Some("o/r"))], |_| Ok(answer.clone()));
        std::fs::remove_dir_all(&root).expect("removed");
        assert_eq!(ids(&found.expect("read")), ["uncommitted"]);
    }

    #[test]
    fn a_cut_list_is_unknown_unless_it_already_shows_a_bad_one() {
        let repos = [repo(PathBuf::new(), Some("o/r"))];
        let of = |count: usize, severity: &str| {
            let list: Vec<Value> = (0..count)
                .map(|n| raw(&format!("g{n}"), "p", severity, OLD))
                .collect();
            read_with(&repos, |_| Ok(Value::Array(list.clone())))
        };
        assert_eq!(of(PAGE - 1, "low").expect("whole").len(), PAGE - 1);
        assert!(of(PAGE, "medium").expect_err("cut").contains("cortada"));
        assert_eq!(of(PAGE, "high").expect("shown").len(), PAGE);
        assert_eq!(of(PAGE, "critical").expect("shown").len(), PAGE);
    }

    #[test]
    fn each_repository_is_asked_once_and_its_issues_accept() {
        let root = base_with("kept", "accepted: kept");
        let calls = std::cell::Cell::new(0);
        let ask = |name: &str| {
            calls.set(calls.get() + 1);
            Ok(match name {
                "o/a" => json!([raw("kept", "p", "critical", OLD), raw("a", "p", "low", OLD)]),
                _ => json!([raw("kept", "p", "high", OLD)]),
            })
        };
        let repos = [
            repo(root.clone(), Some("o/a")),
            repo(root.join("tree"), Some("o/a")),
            repo(root.join("none"), Some("o/b")),
            repo(root.clone(), None),
        ];
        let found = read_with(&repos, ask);
        std::fs::remove_dir_all(&root).expect("removed");
        // o/b has no ISSUES.md, so the same id stays open there
        assert_eq!(ids(&found.expect("read")), ["kept", "a"]);
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn a_repository_that_cannot_be_read_is_never_clean() {
        let repos = [repo(PathBuf::new(), Some("o/r"))];
        for code in ["HTTP 403", "HTTP 404"] {
            let why = read_with(&repos, |_| Err(format!("gh: no ({code})"))).expect_err(code);
            assert!(why.contains("o/r") && why.contains("Dependabot"), "{why}");
        }
        let why = read_with(&repos, |_| Err("sin red".to_owned())).expect_err("no network");
        assert!(why.contains("o/r") && why.contains("sin red"), "{why}");
        assert_eq!(read_with(&[], |_| Err("asked".to_owned())), Ok(Vec::new()));
    }

    #[cfg(windows)]
    #[test]
    fn a_process_that_takes_too_long_is_ended() {
        let started = Instant::now();
        let mut slow = Command::new("ping");
        slow.args(["-n", "30", "127.0.0.1"]);
        let why = within(&mut slow, Duration::from_millis(200)).expect_err("too slow");
        assert!(why.contains("sin respuesta"), "{why}");
        assert!(started.elapsed() < Duration::from_secs(10));
    }
}
