//! Identity of a project from the `origin` URL of one of its copies (Organizar R-1).
//! Pure text work: nothing here reads a repository or the network.

use serde::Serialize;

/// The normalized form of an `origin` URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OriginKey {
    /// Host, lowercase; `github.com` for GitHub, a port is kept (`127.0.0.1:3000`).
    pub host: String,
    /// The owner segment of the URL, lowercase (the first path segment).
    pub org: String,
    /// The repository name as the URL spells it, without a final `.git` (the last path segment).
    pub repo: String,
    /// Identity of the project: the same for every URL form of the same repository.
    /// `github:<org>/<repo>` for GitHub, `<host>:<org>/<repo>` for any other host, all lowercase.
    pub key: String,
}

/// `url` without the user and password of an `http(s)://user:password@host/...` URL. That part can be an access
/// token, so it is not kept in the index or copied into another repository's configuration. The `git` of
/// `ssh://git@host/` or `git@host:` is a login name, not a secret, and stays.
pub fn without_credentials(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return url.to_owned();
    }
    let (authority, tail) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    match authority.rsplit_once('@') {
        Some((_, host)) => format!("{scheme}://{host}{tail}"),
        None => url.to_owned(),
    }
}

/// Normalizes `url`, or `None` when it has no host and owner (a local path, an empty string).
///
/// `https://host/owner/repo`, `ssh://git@host/owner/repo`, `git@host:owner/repo` and `http://` forms of the same
/// repository give one key; a trailing `/` or `.git` and credentials in the URL are dropped, and the host and the
/// owner are lowercase. The host is part of the key (`github` for `github.com`), so two hosts never merge.
pub fn normalize_origin(url: &str) -> Option<OriginKey> {
    let url = url.trim();
    let (authority, path, scp_like) = if let Some((scheme, rest)) = url.split_once("://") {
        if scheme.is_empty() {
            return None;
        }
        let (authority, path) = rest.split_once('/')?;
        (authority, path, false)
    } else {
        let (authority, path) = url.split_once(':')?;
        (authority, path, true)
    };
    if authority.contains(['/', '\\']) || path.contains('\\') {
        return None;
    }
    // Anything before the last `@` is credentials: never kept.
    let host = authority.rsplit('@').next()?.trim().to_ascii_lowercase();
    // `C:
    // A drive path (`C:/repos/omni`) looks like `host:path`, but a host has more than one letter.
    if host.is_empty() || (scp_like && host.len() == 1) {
        return None;
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let [org, .., repo] = segments.as_slice() else {
        return None;
    };
    let host_part = if host == "github.com" {
        "github"
    } else {
        &host
    };
    let key = format!("{host_part}:{}", segments.join("/").to_lowercase());
    Some(OriginKey {
        org: org.to_lowercase(),
        repo: (*repo).to_owned(),
        host,
        key,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(url: &str) -> String {
        normalize_origin(url)
            .unwrap_or_else(|| panic!("{url} must normalize"))
            .key
    }

    #[test]
    fn the_six_forms_of_r1_give_one_key() {
        let forms = [
            "https://github.com/inovacc/omni",
            "https://github.com/inovacc/omni.git",
            "https://github.com/inovacc/omni/",
            "https://GitHub.com/Inovacc/omni.git",
            "git@github.com:inovacc/omni.git",
            "ssh://git@github.com/inovacc/omni.git",
        ];
        for f in forms {
            assert_eq!(key(f), "github:inovacc/omni", "{f}");
        }
        let k = normalize_origin("git@github.com:Inovacc/Omni.git").expect("scp form");
        assert_eq!(k.host, "github.com");
        assert_eq!(k.org, "inovacc", "owner is lowercase");
        assert_eq!(k.repo, "Omni", "the repository keeps its spelling");
        assert_eq!(
            k.key, "github:inovacc/omni",
            "the key ignores the case of the name"
        );
    }

    #[test]
    fn credentials_in_the_url_never_reach_the_key() {
        let password = "pass-word-123";
        let k = normalize_origin(&format!(
            "https://dyamm:{password}@github.com/inovacc/omni.git"
        ))
        .expect("userinfo form");
        assert_eq!(k.key, "github:inovacc/omni");
        assert!(!format!("{k:?}").contains(password));
    }

    #[test]
    fn credentials_are_dropped_from_an_http_url_and_a_login_name_is_kept() {
        let password = "pass-word-123";
        for (url, expected) in [
            (
                format!("https://dyamm:{password}@github.com/inovacc/omni.git"),
                "https://github.com/inovacc/omni.git",
            ),
            (
                "http://tokenonly@127.0.0.1:3000/o/r.git".to_owned(),
                "http://127.0.0.1:3000/o/r.git",
            ),
            ("https://u:p@host".to_owned(), "https://host"),
            (
                "ssh://git@github.com/inovacc/omni.git".to_owned(),
                "ssh://git@github.com/inovacc/omni.git",
            ),
            (
                "git@github.com:inovacc/omni.git".to_owned(),
                "git@github.com:inovacc/omni.git",
            ),
            (
                "https://github.com/inovacc/omni.git".to_owned(),
                "https://github.com/inovacc/omni.git",
            ),
            (r"C:\repos\omni".to_owned(), r"C:\repos\omni"),
        ] {
            assert_eq!(without_credentials(&url), expected, "{url}");
        }
    }

    #[test]
    fn another_host_keeps_the_host_in_the_key_and_the_owner_as_org() {
        let k = normalize_origin("https://codeberg.org/Someone/tool.git").expect("codeberg");
        assert_eq!(
            (k.host.as_str(), k.org.as_str(), k.repo.as_str()),
            ("codeberg.org", "someone", "tool")
        );
        assert_eq!(k.key, "codeberg.org:someone/tool");
        let k = normalize_origin("http://127.0.0.1:3000/dyammarcano/weaver.git").expect("gitea");
        assert_eq!(
            (k.host.as_str(), k.org.as_str(), k.repo.as_str()),
            ("127.0.0.1:3000", "dyammarcano", "weaver")
        );
        assert_eq!(k.key, "127.0.0.1:3000:dyammarcano/weaver");
        assert_ne!(
            key("git@codeberg.org:a/x.git"),
            key("git@github.com:a/x.git"),
            "two hosts never merge"
        );
        assert_eq!(
            key("git@codeberg.org:a/x.git"),
            key("https://codeberg.org/a/x")
        );
    }

    #[test]
    fn a_nested_group_keeps_its_whole_path_in_the_key() {
        let k = normalize_origin("https://gitlab.com/group/sub/tool.git").expect("subgroup");
        assert_eq!((k.org.as_str(), k.repo.as_str()), ("group", "tool"));
        assert_eq!(k.key, "gitlab.com:group/sub/tool");
    }

    #[test]
    fn what_has_no_host_and_owner_has_no_key() {
        for url in [
            "",
            "   ",
            r"C:\repos\omni",
            "C:/repos/omni",
            "/srv/git/omni.git",
            "../omni",
            "file:///srv/git/omni.git",
            "https://github.com/onlyowner",
            "git@github.com:",
        ] {
            assert_eq!(normalize_origin(url), None, "{url:?}");
        }
    }
}
