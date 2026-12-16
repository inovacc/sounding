//! Workstreams: what `sounding feature` opens (a branch and its folder) with the time its creator estimates it
//! will take, kept in the index; once the estimate passes, Sounding claims it from the owner (operator, 2026-12-16).

use std::io::{BufRead, Write};

use anyhow::{Result, bail};
use index::{Index, Workstream};

const MINUTE: i64 = 60;
const HOUR: i64 = 3_600;
const DAY: i64 = 86_400;

/// Questions asked at most this many times for a refused estimate.
const MAX_ASKS: usize = 3;

/// `<n>m`, `<n>h` or `<n>d` (minutes, hours, days) as seconds.
///
/// # Errors
/// Fails, in Spanish, on an empty text, a missing number or unit, a negative or zero value, an unknown unit, or a
/// value that does not fit in seconds.
pub fn parse_duration(text: &str) -> Result<i64> {
    let t = text.trim();
    if t.is_empty() {
        bail!("la duración está vacía: escribe, por ejemplo, 90m, 2h o 1d");
    }
    if t.starts_with('-') {
        bail!("«{t}»: la duración no puede ser negativa");
    }
    let digits = t.chars().take_while(char::is_ascii_digit).count();
    let (number, unit) = t.split_at(digits);
    if number.is_empty() {
        bail!("«{t}»: falta el número (p. ej. 90m, 2h, 1d)");
    }
    let per = match unit {
        "m" => MINUTE,
        "h" => HOUR,
        "d" => DAY,
        "" => bail!("«{t}»: falta la unidad: m (minutos), h (horas) o d (días)"),
        _ => bail!("«{t}»: unidad «{unit}» desconocida: usa m (minutos), h (horas) o d (días)"),
    };
    let Ok(n) = number.parse::<i64>() else {
        bail!("«{t}»: el valor es demasiado grande");
    };
    if n == 0 {
        bail!("«{t}»: la duración no puede ser cero");
    }
    n.checked_mul(per)
        .ok_or_else(|| anyhow::anyhow!("«{t}»: el valor es demasiado grande"))
}

/// Seconds as days, hours and minutes (`1d 2h 5m`, zero parts left out); under a minute, `menos de 1m`.
#[must_use]
pub fn format_duration(secs: i64) -> String {
    let secs = secs.max(0);
    if secs < MINUTE {
        return "menos de 1m".to_owned();
    }
    let (d, h, m) = (secs / DAY, secs % DAY / HOUR, secs % HOUR / MINUTE);
    [(d, 'd'), (h, 'h'), (m, 'm')]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, u)| format!("{n}{u}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Who owns the workstream: `--owner`, else `SOUNDING_OWNER`, else `USERNAME`.
#[must_use]
pub fn resolve_owner(
    flag: Option<&str>,
    sounding_owner: Option<&str>,
    username: Option<&str>,
) -> String {
    [flag, sounding_owner, username]
        .into_iter()
        .flatten()
        .map(str::trim)
        .find(|s| !s.is_empty())
        .unwrap_or("desconocido")
        .to_owned()
}

/// [`resolve_owner`] over this process's environment.
#[must_use]
pub fn owner_from_env(flag: Option<&str>) -> String {
    let so = std::env::var("SOUNDING_OWNER").ok();
    let un = std::env::var("USERNAME").ok();
    resolve_owner(flag, so.as_deref(), un.as_deref())
}

/// The estimate in seconds for a workstream about to be opened: `given` when there is one; else, when `interactive`,
/// the question is asked on `out` and one line read from `input` (asked again on a refused value, up to three times);
/// else the creation is refused before anything is made.
///
/// # Errors
/// A refused `given`, no estimate where nobody can be asked, or three refused answers.
pub fn resolve_estimate(
    given: Option<&str>,
    interactive: bool,
    input: &mut dyn BufRead,
    out: &mut dyn Write,
) -> Result<i64> {
    if let Some(g) = given {
        return parse_duration(g);
    }
    if !interactive {
        bail!(
            "falta --estimate <duración> (p. ej. --estimate 2h): todo workstream se abre con su estimación"
        );
    }
    let mut last = String::new();
    for _ in 0..MAX_ASKS {
        write!(
            out,
            "¿Cuánto estimas que va a tardar? (p. ej. 90m, 2h, 1d): "
        )?;
        out.flush()?;
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            bail!("no llegó ninguna estimación: usa --estimate <duración> (p. ej. --estimate 2h)");
        }
        match parse_duration(&line) {
            Ok(secs) => return Ok(secs),
            Err(e) => {
                last = e.to_string();
                writeln!(out, "{last}")?;
            }
        }
    }
    bail!("{last} (tres intentos): usa --estimate <duración> (p. ej. --estimate 2h)")
}

/// Year, month, day, hour and minute (UTC) of `unix` seconds since 1970, for non-negative values.
fn civil(unix: i64) -> (i64, i64, i64, i64, i64) {
    let (days, secs) = (unix.div_euclid(DAY), unix.rem_euclid(DAY));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d, secs / HOUR, secs % HOUR / MINUTE)
}

/// `YYYY-MM-DD HH:MM` in the machine's local time, daylight saving of that date included.
#[must_use]
#[allow(unsafe_code)]
pub fn local_stamp(unix: i64) -> String {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
    const LAST: i64 = 253_402_300_799; // 9999-12-31 23:59:59 UTC
    if !(0..=LAST).contains(&unix) {
        return "fecha fuera de rango".to_owned();
    }
    let (y, mo, d, h, mi) = civil(unix);
    let part = |n: i64| u16::try_from(n).unwrap_or(0);
    let utc = SYSTEMTIME {
        wYear: part(y),
        wMonth: part(mo),
        wDayOfWeek: 0,
        wDay: part(d),
        wHour: part(h),
        wMinute: part(mi),
        wSecond: 0,
        wMilliseconds: 0,
    };
    let mut local = utc;
    // SAFETY: both pointers refer to live SYSTEMTIME values; a null time zone means the current one.
    let ok = unsafe {
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &raw const utc, &raw mut local)
    };
    if ok == 0 {
        return format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02} UTC");
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        local.wYear, local.wMonth, local.wDay, local.wHour, local.wMinute
    )
}

/// One line per open workstream of `repo` that is past its due time at `now`.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn claims(idx: &Index, repo: &str, now: i64) -> Result<Vec<String>> {
    Ok(idx
        .open_workstreams(Some(repo))?
        .iter()
        .filter(|w| now > w.due)
        .map(|w| {
            format!(
                "reclamo: {}, {} lleva {}, estimado {}: vencido hace {}",
                w.owner,
                w.branch,
                format_duration(now.saturating_sub(w.opened)),
                format_duration(w.estimate_secs),
                format_duration(now.saturating_sub(w.due))
            )
        })
        .collect())
}

/// `sounding workstreams`: the open workstreams as text or JSON.
///
/// # Errors
/// Fails when the index cannot be read.
pub fn render(rows: &[Workstream], now: i64, json: bool) -> Result<String> {
    if json {
        let list: Vec<serde_json::Value> = rows
            .iter()
            .map(|w| {
                let overdue = now > w.due;
                serde_json::json!({
                    "id": w.id,
                    "repo": w.repo,
                    "branch": w.branch,
                    "owner": w.owner,
                    "opened": w.opened,
                    "estimate_secs": w.estimate_secs,
                    "due": w.due,
                    "elapsed_secs": now.saturating_sub(w.opened),
                    "overdue": overdue,
                    "overdue_secs": overdue.then(|| now.saturating_sub(w.due)),
                    "remaining_secs": (!overdue).then(|| w.due.saturating_sub(now)),
                })
            })
            .collect();
        return Ok(serde_json::to_string_pretty(&list)?);
    }
    if rows.is_empty() {
        return Ok("ningún workstream abierto".to_owned());
    }
    Ok(rows
        .iter()
        .map(|w| {
            let status = if now > w.due {
                format!(
                    "vencido hace {}",
                    format_duration(now.saturating_sub(w.due))
                )
            } else {
                format!("vence en {}", format_duration(w.due.saturating_sub(now)))
            };
            format!(
                "{}  {}  {}  estimado {}  transcurrido {}  {status}",
                w.repo,
                w.branch,
                w.owner,
                format_duration(w.estimate_secs),
                format_duration(now.saturating_sub(w.opened))
            )
        })
        .collect::<Vec<_>>()
        .join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn refused(text: &str) -> String {
        match parse_duration(text) {
            Ok(s) => panic!("«{text}» se aceptó como {s} s"),
            Err(e) => e.to_string(),
        }
    }

    #[test]
    fn units_are_minutes_hours_and_days() {
        assert_eq!(parse_duration("1m").expect("1m"), 60);
        assert_eq!(parse_duration("90m").expect("90m"), 5_400);
        assert_eq!(parse_duration("2h").expect("2h"), 7_200);
        assert_eq!(parse_duration("1d").expect("1d"), 86_400);
        assert_eq!(parse_duration("  3h ").expect("spaces"), 10_800);
    }

    #[test]
    fn zero_empty_and_lone_parts_are_refused() {
        for t in [
            "", "   ", "0", "0m", "0h", "0d", "00h", "h", "m", "d", "5", "12",
        ] {
            assert!(!refused(t).is_empty(), "«{t}»");
        }
        assert!(refused("0m").contains("cero"), "{}", refused("0m"));
        assert!(refused("").contains("vacía"), "{}", refused(""));
        assert!(refused("h").contains("número"), "{}", refused("h"));
        assert!(refused("5").contains("unidad"), "{}", refused("5"));
    }

    #[test]
    fn negative_and_unknown_units_and_odd_shapes_are_refused() {
        assert!(refused("-5m").contains("negativ"), "{}", refused("-5m"));
        assert!(refused("5s").contains("unidad"), "{}", refused("5s"));
        assert!(refused("5w").contains("unidad"), "{}", refused("5w"));
        for t in ["1.5h", "+5m", "5 h", "5mm", "1h30m", "h5"] {
            assert!(!refused(t).is_empty(), "«{t}»");
        }
    }

    #[test]
    fn the_largest_value_that_fits_and_one_more() {
        let max_days = i64::MAX / DAY;
        assert_eq!(
            parse_duration(&format!("{max_days}d")).expect("max days"),
            max_days * DAY
        );
        assert!(
            refused(&format!("{}d", max_days + 1)).contains("grande"),
            "one more day overflows"
        );
        let max_hours = i64::MAX / HOUR;
        assert_eq!(
            parse_duration(&format!("{max_hours}h")).expect("max hours"),
            max_hours * HOUR
        );
        assert!(refused(&format!("{}h", max_hours + 1)).contains("grande"));
        let max_minutes = i64::MAX / MINUTE;
        assert!(parse_duration(&format!("{max_minutes}m")).is_ok());
        assert!(refused(&format!("{}m", max_minutes + 1)).contains("grande"));
        assert!(refused("99999999999999999999999999d").contains("grande"));
    }

    #[test]
    fn durations_print_without_zero_parts() {
        assert_eq!(format_duration(0), "menos de 1m");
        assert_eq!(format_duration(59), "menos de 1m");
        assert_eq!(format_duration(60), "1m");
        assert_eq!(format_duration(3_600), "1h");
        assert_eq!(format_duration(7_200 + 300), "2h 5m");
        assert_eq!(format_duration(DAY + 2 * HOUR + 5 * MINUTE), "1d 2h 5m");
        assert_eq!(format_duration(-5), "menos de 1m");
    }

    #[test]
    fn the_owner_is_the_flag_then_sounding_owner_then_username() {
        assert_eq!(resolve_owner(Some("ana"), Some("b"), Some("c")), "ana");
        assert_eq!(resolve_owner(None, Some("b"), Some("c")), "b");
        assert_eq!(resolve_owner(None, None, Some("c")), "c");
        assert_eq!(resolve_owner(Some("  "), Some(""), Some("c")), "c");
        assert_eq!(resolve_owner(None, None, None), "desconocido");
    }

    fn ask(given: Option<&str>, interactive: bool, typed: &str) -> (Result<i64>, String) {
        let mut input = Cursor::new(typed.as_bytes().to_vec());
        let mut out = Vec::new();
        let r = resolve_estimate(given, interactive, &mut input, &mut out);
        (r, String::from_utf8(out).expect("utf8"))
    }

    #[test]
    fn a_given_estimate_is_used_without_asking() {
        let (r, said) = ask(Some("2h"), false, "");
        assert_eq!(r.expect("given"), 7_200);
        assert!(said.is_empty());
        let (r, _) = ask(Some("0h"), true, "1h\n");
        assert!(r.is_err(), "a refused flag is not replaced by a question");
    }

    #[test]
    fn without_a_terminal_a_missing_estimate_is_refused_before_anything() {
        let (r, said) = ask(None, false, "1h\n");
        let e = r.expect_err("refused").to_string();
        assert_eq!(
            e,
            "falta --estimate <duración> (p. ej. --estimate 2h): todo workstream se abre con su estimación"
        );
        assert!(said.is_empty(), "nothing is asked: {said}");
    }

    #[test]
    fn with_a_terminal_the_question_is_asked_and_a_refused_answer_asked_again() {
        let (r, said) = ask(None, true, "mucho\n90m\n");
        assert_eq!(r.expect("second answer"), 5_400);
        assert_eq!(
            said.matches("¿Cuánto estimas que va a tardar? (p. ej. 90m, 2h, 1d): ")
                .count(),
            2
        );
    }

    #[test]
    fn three_refused_answers_end_the_asking_and_a_closed_input_too() {
        let (r, said) = ask(None, true, "x\n0m\n-1h\n1h\n");
        assert!(r.is_err(), "the fourth line is never read");
        assert_eq!(said.matches("¿Cuánto estimas").count(), 3);
        let (r, _) = ask(None, true, "");
        assert!(r.is_err(), "end of input");
    }

    #[test]
    fn the_local_stamp_has_the_shape_of_a_date_and_a_minute() {
        let s = local_stamp(1_765_000_000);
        let b = s.as_bytes();
        assert_eq!(b.len(), 16, "{s}");
        assert!(
            b[4] == b'-' && b[7] == b'-' && b[10] == b' ' && b[13] == b':',
            "{s}"
        );
        assert!(s.starts_with("2025-12-0"), "{s}");
    }

    fn idx_with(rows: &[(&str, &str, &str, i64, i64)]) -> Index {
        let mut idx = Index::open_in_memory().expect("index");
        for (repo, branch, owner, opened, est) in rows {
            idx.open_workstream(repo, branch, owner, *opened, *est)
                .expect("open");
        }
        idx
    }

    #[test]
    fn a_workstream_two_hours_old_with_a_one_hour_estimate_is_claimed() {
        let now = 1_000_000;
        let idx = idx_with(&[("o/r", "feat/a", "ana", now - 2 * HOUR, HOUR)]);
        assert_eq!(
            claims(&idx, "o/r", now).expect("claims"),
            vec!["reclamo: ana, feat/a lleva 2h, estimado 1h: vencido hace 1h".to_owned()]
        );
    }

    #[test]
    fn a_workstream_inside_its_estimate_a_closed_one_and_another_repo_give_no_claim() {
        let now = 1_000_000;
        let mut idx = idx_with(&[
            ("o/r", "feat/a", "ana", now - 2 * HOUR, DAY),
            ("o/r", "feat/closed", "ana", now - 2 * HOUR, HOUR),
            ("o/x", "feat/b", "ana", now - 2 * HOUR, HOUR),
        ]);
        idx.close_workstreams("o/r", "feat/closed", now - 10, "done")
            .expect("close");
        assert!(claims(&idx, "o/r", now).expect("claims").is_empty());
        assert_eq!(claims(&idx, "o/x", now).expect("claims").len(), 1);
        // exactly at the due time is not yet past it
        let at_due = idx_with(&[("o/r", "feat/a", "ana", now - HOUR, HOUR)]);
        assert!(claims(&at_due, "o/r", now).expect("claims").is_empty());
        assert_eq!(claims(&at_due, "o/r", now + 1).expect("claims").len(), 1);
    }

    #[test]
    fn the_listing_says_when_it_is_overdue_and_when_it_is_due() {
        let now = 1_000_000;
        let idx = idx_with(&[
            ("o/r", "feat/late", "ana", now - 3 * HOUR, HOUR),
            ("o/r", "feat/ok", "beto", now - HOUR, 2 * HOUR),
        ]);
        let rows = idx.open_workstreams(None).expect("rows");
        let text = render(&rows, now, false).expect("text");
        assert!(text.contains("feat/late") && text.contains("ana"), "{text}");
        assert!(text.contains("vencido hace 2h"), "{text}");
        assert!(text.contains("vence en 1h"), "{text}");
        assert!(
            text.contains("estimado 1h") && text.contains("transcurrido 3h"),
            "{text}"
        );
        let json: serde_json::Value =
            serde_json::from_str(&render(&rows, now, true).expect("json")).expect("parse");
        assert_eq!(json[0]["branch"], "feat/late");
        assert_eq!(json[0]["overdue_secs"], 2 * HOUR);
        assert_eq!(json[1]["remaining_secs"], HOUR);
        assert_eq!(json[1]["owner"], "beto");
        assert_eq!(
            render(&[], now, false).expect("empty"),
            "ningún workstream abierto"
        );
        assert_eq!(render(&[], now, true).expect("empty json"), "[]");
    }
}
