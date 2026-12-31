//! The old forms of the command line, in one table: what each one is written as now, since when it is old and the day
//! before which it is not removed. The notice on stderr takes its dates from here, and so does the table of
//! `docs/COMMAND-TAXONOMY.md`. An old form does what it always did.

/// One old form that still works.
pub(crate) struct OldForm {
    /// How it was written, after `sounding`: a word in `<…>` stands for one of the person's own, `<texto…>` for one or
    /// more.
    pub(crate) old: &'static str,
    /// How it is written now, after `sounding`.
    pub(crate) new: &'static str,
    /// The day it became old, `YYYY-MM-DD`.
    pub(crate) since: &'static str,
    /// The day before which it is not removed, at least 30 days after `since`.
    pub(crate) removed_not_before: &'static str,
}

const fn slash(old: &'static str, new: &'static str) -> OldForm {
    OldForm {
        old,
        new,
        since: "2026-12-24",
        removed_not_before: "2027-01-24",
    }
}

/// A command of a group (`organize`, `repo`) as it was written at the root.
const fn root(old: &'static str, new: &'static str) -> OldForm {
    OldForm {
        old,
        new,
        since: "2026-12-31",
        removed_not_before: "2027-01-31",
    }
}

/// Every old form. The first that matches is the one named, so a literal word goes before a `<…>`.
pub(crate) const OLD_FORMS: &[OldForm] = &[
    slash("/repos", "repos"),
    slash("/repo index destination", "scan <destino> --depth 2"),
    slash("/repo refresh all", "repo rescan"),
    slash("/repo refresh <nombre>", "repo rescan --repo <nombre>"),
    slash("/repo status <nombre>", "repo status <ruta>"),
    slash("/repo history <nombre>", "repo log <ruta>"),
    slash("/repo files <nombre>", "repo files <ruta>"),
    slash(
        "/repo diff <nombre>",
        "repo diff <ruta> <commit más reciente>",
    ),
    slash("/repo search <texto…>", "search <texto>"),
    slash("/organize duplicates", "organize duplicates"),
    slash("/organize status", "organize states --json"),
    slash("/organize plan", "organize plan --dest <destino>"),
    slash("/worktrees <repo>", "worktrees --repo <repo>"),
    slash(
        "/worktree create <repo> <nombre>",
        "feature <nombre> --repo <repo>",
    ),
    slash("/worktree remove <nombre>", "worktrees remove <nombre>"),
    root("duplicates", "organize duplicates"),
    root("plan", "organize plan"),
    root("join", "organize join"),
    root("release", "organize release"),
    root("keep", "organize keep"),
    root("intake", "organize intake"),
    root("move", "organize move"),
    root("map", "organize map"),
    root("apply", "organize apply"),
    root("states", "organize states"),
    root("rescan", "repo rescan"),
    root("log", "repo log"),
    root("files", "repo files"),
    root("refs", "repo refs"),
    root("status", "repo status"),
    root("diff", "repo diff"),
    root("remove-worktree", "worktrees remove"),
];

impl OldForm {
    /// Whether `words`, what was typed after `sounding`, begins with this form. Words after it do not count: the program
    /// refuses the ones it does not take, and takes any after `/repo index destination`.
    fn matches(&self, words: &[String]) -> bool {
        let mut typed = words.iter();
        for want in self.old.split(' ') {
            let Some(word) = typed.next() else {
                return false;
            };
            if want.ends_with("…>") {
                return true;
            }
            if !want.starts_with('<') && want != word {
                return false;
            }
        }
        true
    }

    /// The line that goes to stderr when the form is used.
    pub(crate) fn notice(&self) -> String {
        format!(
            "aviso: «sounding {}» es una forma antigua desde {}; ahora es «sounding {}». Sigue funcionando y no se quita antes de {}",
            self.old, self.since, self.new, self.removed_not_before
        )
    }
}

/// The old form that `words` is, if it is one.
pub(crate) fn find(words: &[String]) -> Option<&'static OldForm> {
    OLD_FORMS.iter().find(|f| f.matches(words))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split(' ').map(str::to_owned).collect()
    }

    /// The day number of `YYYY-MM-DD`, counted from a fixed day; `None` when it is not a date of that shape.
    fn day(date: &str) -> Option<i64> {
        let parts: Vec<i64> = date.split('-').filter_map(|p| p.parse().ok()).collect();
        let [y, m, d] = parts[..] else { return None };
        if date.len() != 10 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
            return None;
        }
        // the year starts in March, so that the leap day is its last
        let (y, m) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
        Some(365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + d)
    }

    #[test]
    fn every_old_form_has_its_dates_at_least_thirty_days_apart() {
        assert_eq!(day("2027-01-24"), day("2026-12-24").map(|d| d + 31));
        assert_eq!(day("2028-03-01"), day("2028-02-28").map(|d| d + 2));
        assert_eq!(day("2026-13-01"), None);
        for f in OLD_FORMS {
            let since = day(f.since).unwrap_or_else(|| panic!("{}: since", f.old));
            let removed = day(f.removed_not_before).unwrap_or_else(|| panic!("{}: removed", f.old));
            assert!(removed - since >= 30, "{}: less than 30 days", f.old);
        }
    }

    #[test]
    fn the_document_holds_every_old_form_with_its_dates() {
        let doc = include_str!("../../../docs/COMMAND-TAXONOMY.md");
        for f in OLD_FORMS {
            let row = format!(
                "| `sounding {}` | `sounding {}` | {} | {} |",
                f.old, f.new, f.since, f.removed_not_before
            );
            assert!(doc.contains(&row), "not in the document: {row}");
        }
    }

    #[test]
    fn a_form_is_found_by_its_own_words() {
        let new = |line: &str| find(&words(line)).map(|f| f.new);
        assert_eq!(new("/repos"), Some("repos"));
        assert_eq!(new("/repo refresh all"), Some("repo rescan"));
        assert_eq!(
            new("/repo refresh foo"),
            Some("repo rescan --repo <nombre>")
        );
        assert_eq!(new("/repo search una frase larga"), Some("search <texto>"));
        assert_eq!(new("/worktrees foo"), Some("worktrees --repo <repo>"));
        assert_eq!(
            new("/repo index destination now"),
            Some("scan <destino> --depth 2")
        );
        for no in ["/repo search", "/repo status", "repos", "repo log", "/x"] {
            assert_eq!(new(no), None, "{no}");
        }
    }

    #[test]
    fn the_notice_names_the_new_form_and_the_date() {
        let line = find(&words("/repos")).expect("form").notice();
        assert!(line.contains("«sounding repos»"), "{line}");
        assert!(line.contains("2027-01-24"), "{line}");
    }
}
