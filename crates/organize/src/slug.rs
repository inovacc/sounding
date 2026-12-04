//! The name a copy's branches carry in the destination (R-14).

/// Longest slug, in characters.
const MAX_LEN: usize = 60;

/// The slug of the copy at `root`: its path relative to `scan_root` (or to its disk's root when `None`),
/// lowercase, separators and spaces as `-`, only `[a-z0-9._-]`, at most 60 characters. A longer path keeps its
/// last 51 characters behind an 8-digit hash of the whole slug, so the folder name stays visible and two
/// different long paths do not collide.
pub fn slug(root: &str, scan_root: Option<&str>) -> String {
    let mut out = String::new();
    for ch in relative(root, scan_root).chars() {
        let c = ch.to_ascii_lowercase();
        let mapped = match c {
            '\\' | '/' | ' ' | '\t' => '-',
            c if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '.' | '_' | '-') => c,
            _ => continue,
        };
        if mapped == '-' && out.ends_with('-') {
            continue;
        }
        out.push(mapped);
    }
    let slug = out.trim_matches(['-', '.']);
    let length = slug.chars().count();
    if length <= MAX_LEN {
        return slug.to_owned();
    }
    let tail: String = slug.chars().skip(length - TAIL_LEN).collect();
    format!(
        "{:08x}-{}",
        fnv1a(slug),
        tail.trim_start_matches(['-', '.'])
    )
}

/// Characters of the path's end a long slug keeps behind its hash.
const TAIL_LEN: usize = MAX_LEN - 9;

/// `root` below `scan_root`; below its disk's root when `scan_root` is `None` or does not contain it. The
/// comparison ignores case and the direction of the separators, as Windows does, and only a whole folder name
/// counts as a parent.
fn relative(root: &str, scan_root: Option<&str>) -> String {
    let root = root.replace('\\', "/");
    if let Some(scan) = scan_root {
        let scan = scan.replace('\\', "/");
        let scan = scan.trim_end_matches('/');
        let inside = root
            .get(..scan.len())
            .is_some_and(|p| p.eq_ignore_ascii_case(scan))
            && root.as_bytes().get(scan.len()) == Some(&b'/');
        if inside {
            return root[scan.len() + 1..].to_owned();
        }
    }
    match root.as_bytes() {
        [drive, b':', ..] if drive.is_ascii_alphabetic() => root[2..].to_owned(),
        _ => root,
    }
}

/// FNV-1a, 32 bits: stable across runs and platforms, unlike the standard library's hashers.
fn fnv1a(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5_u32, |hash, byte| {
        (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omni_on_the_acer_laptop() {
        assert_eq!(
            slug(r"B:\projects\laptop\projects\omni", None),
            "projects-laptop-projects-omni"
        );
    }

    #[test]
    fn relative_to_a_scan_root() {
        assert_eq!(
            slug(
                r"B:\projects\laptop\projects\omni",
                Some(r"B:\projects\laptop")
            ),
            "projects-omni"
        );
        assert_eq!(
            slug(
                r"B:\projects\laptop\projects\omni",
                Some(r"B:\projects\lap")
            ),
            "projects-laptop-projects-omni",
            "a scan root that is only a text prefix is not a parent"
        );
        assert_eq!(
            slug(r"B:\Work\OMNI", Some("b:/work")),
            "omni",
            "case and separators are ignored"
        );
    }

    #[test]
    fn spaces_and_odd_characters() {
        assert_eq!(
            slug(
                r"B:\projects\others\Shared Drive_2\laptop\projects\omni",
                None
            ),
            "projects-others-shared-drive_2-laptop-projects-omni"
        );
        assert_eq!(
            slug("B:\\a\\b (copy)\\\u{f1}and\u{fa}!", None),
            "a-b-copy-and"
        );
        assert_eq!(slug(r"B:\.hidden\x.", None), "hidden-x");
    }

    #[test]
    fn a_long_path_fits_in_sixty_characters_and_stays_distinct() {
        let long = |tail: &str| {
            format!(
                r"B:\projects\others\a-very-long-folder-name-that-keeps-going\and-going-and-going\even-more\{tail}\omni"
            )
        };
        assert!(
            long("x").len() >= 90,
            "the path must be longer than a slug may be"
        );
        let a = slug(&long("one"), None);
        let b = slug(&long("two"), None);
        assert!(a.chars().count() <= 60, "{a}");
        assert!(a.ends_with("omni"), "the folder name survives: {a}");
        assert_ne!(a, b);
        assert_eq!(a, slug(&long("one"), None), "deterministic");
        assert!(
            a.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c))
        );
    }
}
