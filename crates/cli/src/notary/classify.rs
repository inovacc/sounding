//! What a tool call does, read from its name and arguments: enough to let reading and talking through without a plan
//! and to know which files a change touches. It is a cooperative gate, not a sandbox: a command it does not recognize
//! is never taken for a read, and nothing here is executed or stored.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::writes::{self, Shell};

/// What a call does.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// Reads, or talks to a session, to the person or to the notary: always let through.
    Free,
    /// Switches the notary, or writes its data.
    Control,
    /// Writes these files.
    Write(Vec<PathBuf>),
    /// Anything else: a command that changes something, or one whose effect is not known.
    Other,
    /// The same, when its text names files it changes for certain. It may do more than that.
    Touches(Vec<PathBuf>),
}

/// Tools that change nothing outside the conversation. `Agent` is here because each call its agent makes comes through
/// the same gate, under the same session.
const FREE_TOOLS: [&str; 35] = [
    "Read",
    "Glob",
    "Grep",
    "LSP",
    "NotebookRead",
    "WebFetch",
    "WebSearch",
    "ToolSearch",
    "Skill",
    "Agent",
    "Task",
    "TaskCreate",
    "TaskGet",
    "TaskList",
    "TaskOutput",
    "TaskStop",
    "TaskUpdate",
    "GetTask",
    "TodoWrite",
    "ListAgents",
    "SendMessage",
    "ScheduleWakeup",
    "Yield",
    "ReadNotifications",
    "AskUserQuestion",
    "EnterPlanMode",
    "ExitPlanMode",
    "PushNotification",
    "SendUserFile",
    "ReportFindings",
    "SubagentHandback",
    "CrossSessionMessage",
    "FetchInboxMessage",
    "ReadMcpResourceTool",
    "Workflow",
];

/// First words of a connector's tool that only reads.
const READING: [&str; 9] = [
    "get", "list", "read", "search", "query", "find", "describe", "status", "guide",
];

pub(super) fn act(tool: &str, input: &Value) -> Act {
    if FREE_TOOLS.contains(&tool) {
        return Act::Free;
    }
    match tool {
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => {
            let files: Vec<PathBuf> = ["file_path", "notebook_path"]
                .iter()
                .filter_map(|k| input[*k].as_str())
                .map(PathBuf::from)
                .collect();
            if files.is_empty() {
                Act::Other
            } else {
                Act::Write(files)
            }
        }
        "Bash" | "PowerShell" | "Monitor" => {
            let Some(command) = input["command"].as_str() else {
                return Act::Other;
            };
            let kind = if tool == "PowerShell" {
                Shell::Power
            } else {
                Shell::Posix
            };
            match shell(command) {
                Act::Other => {
                    let files = writes::targets(command, kind);
                    if files.is_empty() {
                        Act::Other
                    } else {
                        Act::Touches(files)
                    }
                }
                known => known,
            }
        }
        _ => {
            let verb = tool
                .strip_prefix("mcp__")
                .and_then(|t| t.rsplit("__").next())
                .and_then(|t| t.split('_').next());
            if verb.is_some_and(|v| READING.contains(&v)) {
                Act::Free
            } else {
                Act::Other
            }
        }
    }
}

/// A command line: free only when every part of it is a known reading form.
fn shell(command: &str) -> Act {
    if plan_from_heredoc(command) {
        return Act::Free;
    }
    let Some(parts) = segments(command) else {
        return if switches(command) {
            Act::Control
        } else {
            Act::Other
        };
    };
    if parts.iter().any(|p| switches_itself(p)) {
        return Act::Control;
    }
    if !parts.is_empty() && parts.iter().all(|p| reads(p)) {
        Act::Free
    } else {
        Act::Other
    }
}

/// Whether one command is `sounding … notary on` or `off`, not one that only mentions it.
fn switches_itself(words: &[String]) -> bool {
    let program = words.first().map(|w| w.to_ascii_lowercase());
    let program = program
        .as_deref()
        .and_then(|p| p.rsplit(['/', '\\']).next());
    matches!(program, Some("sounding" | "sounding.exe"))
        && words
            .windows(2)
            .any(|w| w[0] == "notary" && matches!(w[1].as_str(), "on" | "off"))
}

/// The same for a line whose parts cannot be told apart: the words anywhere in it.
fn switches(command: &str) -> bool {
    let words: Vec<&str> = command
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    words
        .windows(3)
        .any(|w| matches!(w, ["sounding" | "exe", "notary", "on" | "off"]))
}

/// `sounding notary plan submit … <<'X'`, the plan, and `X` as the last line: nothing else runs.
fn plan_from_heredoc(command: &str) -> bool {
    let mut lines = command.trim().lines();
    let Some((head, tag)) = lines.next().and_then(|l| l.split_once("<<'")) else {
        return false;
    };
    let Some(tag) = tag.trim_end().strip_suffix('\'').filter(|t| !t.is_empty()) else {
        return false;
    };
    let rest: Vec<&str> = lines.collect();
    let one_end = rest.iter().filter(|l| l.trim_end() == tag).count() == 1;
    head.trim_start().starts_with("sounding notary plan ")
        && segments(head).is_some_and(|p| p.len() == 1)
        && one_end
        && rest.last().is_some_and(|l| l.trim_end() == tag)
}

/// The commands of a line, each as its words; `None` when the line uses anything whose effect this does not read
/// (substitution, blocks, redirection to a file, escaped quotes, a call in the background).
fn segments(command: &str) -> Option<Vec<Vec<String>>> {
    let mut text = command.replace("\\\r\n", " ").replace("\\\n", " ");
    for quiet in [
        "2>&1",
        "2>/dev/null",
        ">/dev/null",
        "2>$null",
        "> /dev/null",
        "2> /dev/null",
    ] {
        text = text.replace(quiet, " ");
    }
    let mut out = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if matches!(chars.peek(), Some('"' | '\'')) => return None,
            '\'' | '"' => {
                let w = word.get_or_insert_default();
                loop {
                    match chars.next()? {
                        q if q == c => break,
                        '\\' if chars.peek() == Some(&'"') => return None,
                        '`' if c == '"' => return None,
                        '$' if c == '"' && chars.peek() == Some(&'(') => return None,
                        other => w.push(other),
                    }
                }
            }
            '`' | '(' | ')' | '{' | '}' | '<' | '>' => return None,
            '#' if word.is_none() => return None,
            '&' if chars.next_if_eq(&'&').is_none() => return None,
            '&' | ';' | '|' | '\n' => {
                if c == '|' {
                    let _ = chars.next_if_eq(&'|');
                }
                words.extend(word.take());
                if !words.is_empty() {
                    out.push(std::mem::take(&mut words));
                }
            }
            c if c.is_whitespace() => words.extend(word.take()),
            c => word.get_or_insert_default().push(c),
        }
    }
    words.extend(word);
    if !words.is_empty() {
        out.push(words);
    }
    Some(out)
}

const PLAIN_READERS: [&str; 34] = [
    "ls",
    "dir",
    "cat",
    "type",
    "head",
    "tail",
    "wc",
    "pwd",
    "echo",
    "printf",
    "grep",
    "cut",
    "tr",
    "stat",
    "which",
    "where",
    "whoami",
    "cd",
    "true",
    "false",
    "sleep",
    "diff",
    "jq",
    "basename",
    "dirname",
    "realpath",
    "sha256sum",
    "get-childitem",
    "get-content",
    "select-string",
    "select-object",
    "measure-object",
    "test-path",
    "get-date",
];

/// Whether one command, as its words, only reads.
fn reads(words: &[String]) -> bool {
    let Some((first, args)) = words.split_first() else {
        return true;
    };
    let name = first.to_ascii_lowercase();
    let name = name.strip_suffix(".exe").unwrap_or(&name);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let none = |bad: &[&str]| !args.iter().any(|a| bad.iter().any(|b| a.starts_with(b)));
    match name {
        n if PLAIN_READERS.contains(&n) => true,
        "rg" => none(&["--pre", "--hostname-bin"]),
        "date" => none(&["-s", "--set"]),
        "sort" => !args.iter().any(|a| {
            a.starts_with("--output")
                || a.starts_with("--compress")
                || (a.starts_with('-') && !a.starts_with("--") && a.contains('o'))
        }),
        "uniq" => args.iter().filter(|a| !a.starts_with('-')).count() <= 1,
        "find" => none(&["-exec", "-ok", "-delete", "-fprint", "-fls"]),
        // only `sed -n 10,20p file`: other scripts can write or run
        "sed" => {
            args.first() == Some(&"-n")
                && args.get(1).is_some_and(|s| {
                    s.strip_suffix('p').is_some_and(|r| {
                        !r.is_empty()
                            && r.chars()
                                .all(|c| c.is_ascii_digit() || c == ',' || c == '$')
                    })
                })
                && args.iter().skip(2).all(|a| !a.starts_with('-'))
        }
        "git" => git_reads(&args),
        "gh" => matches!(
            args.as_slice(),
            ["pr", "view" | "list" | "checks" | "diff" | "status", ..]
                | ["issue" | "run" | "release", "view" | "list", ..]
                | ["repo", "view" | "list", ..]
        ),
        "sounding" => {
            args.contains(&"--help")
                || matches!(
                    args.as_slice(),
                    ["ask" | "search" | "repos" | "status", ..]
                        | ["sessions", "list", ..]
                        | ["build", "list" | "report", ..]
                        | [
                            "notary",
                            "status" | "log" | "plan" | "next" | "wave" | "commands",
                            ..
                        ]
                )
        }
        "quilate" => matches!(args.as_slice(), ["build", "list" | "report", ..]),
        "task" => matches!(args.as_slice(), ["--list" | "--list-all"]),
        _ => false,
    }
}

fn git_reads(args: &[&str]) -> bool {
    let mut rest = args;
    loop {
        rest = match rest {
            ["-C", _, r @ ..] | ["--no-pager", r @ ..] => r,
            _ => break,
        };
    }
    let Some((sub, args)) = rest.split_first() else {
        return false;
    };
    if args.iter().any(|a| {
        [
            "--output",
            "--ext-diff",
            "--textconv",
            "-O",
            "--open-files",
            "--upload-pack",
            "--exec",
        ]
        .iter()
        .any(|b| a.starts_with(b))
    }) {
        return false;
    }
    match *sub {
        "status" | "log" | "diff" | "show" | "rev-parse" | "rev-list" | "ls-files" | "ls-tree"
        | "ls-remote" | "blame" | "grep" | "describe" | "merge-base" | "shortlog" | "cat-file" => {
            true
        }
        "branch" => args.iter().all(|a| {
            matches!(
                *a,
                "--list" | "-a" | "-r" | "-v" | "-vv" | "--all" | "--remotes" | "--show-current"
            )
        }),
        "remote" => matches!(args, [] | ["-v"] | ["get-url", ..]),
        "worktree" | "stash" => matches!(args, ["list", ..]),
        "config" => matches!(args, ["--get" | "--list" | "-l", ..]),
        _ => false,
    }
}

/// `path` from `cwd`, without `.` or `..`, with the links of the part that exists followed: where a write really lands.
pub(super) fn landing(path: &Path, cwd: &Path) -> PathBuf {
    let mut flat = PathBuf::new();
    for c in cwd.join(path).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                flat.pop();
            }
            c => flat.push(c),
        }
    }
    for base in flat.ancestors() {
        if let Ok(real) = std::fs::canonicalize(base) {
            let real = real.display().to_string();
            let real = real
                .strip_prefix(r"\\?\UNC\")
                .map(|r| format!(r"\\{r}"))
                .or_else(|| real.strip_prefix(r"\\?\").map(str::to_owned))
                .unwrap_or(real);
            let tail = flat.strip_prefix(base).unwrap_or(Path::new(""));
            return if tail.as_os_str().is_empty() {
                real.into()
            } else {
                Path::new(&real).join(tail)
            };
        }
    }
    flat
}

/// Whether `path` is `root` or inside it, by whole folder names and without case (both as [`landing`] gives them).
pub(super) fn inside(path: &Path, root: &Path) -> bool {
    let low = |p: &Path| PathBuf::from(p.display().to_string().to_lowercase());
    low(path).starts_with(low(root))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sh(c: &str) -> Act {
        act("Bash", &json!({ "command": c }))
    }

    #[test]
    fn reading_and_talking_are_free() {
        for t in ["Read", "Grep", "SendMessage", "ScheduleWakeup", "Agent"] {
            assert_eq!(act(t, &json!({})), Act::Free, "{t}");
        }
        assert_eq!(act("mcp__docs__search_docs", &json!({})), Act::Free);
        assert_eq!(act("mcp__docs__delete_page", &json!({})), Act::Other);
        assert_eq!(act("SomethingNew", &json!({})), Act::Other);
        for c in [
            "ls -la src",
            "cd /b/x && git -C . status -sb 2>&1 | head -3",
            "git log --oneline -5; git branch --show-current",
            "sed -n 10,20p a.rs",
            "rg \"fn main\" crates",
            "Get-Content 'B:\\x\\a b.txt'",
            "gh pr view 3 --json title",
            "sounding notary status",
            "sounding notary plan submit --session s --file C:/t/p.yaml",
        ] {
            assert_eq!(sh(c), Act::Free, "{c}");
        }
    }

    #[test]
    fn what_changes_or_is_not_known_is_never_a_read() {
        for c in [
            "",
            "rm -rf x",
            "ls && rm x",
            "echo hi > a.txt",
            "echo \\\" ; rm x ; echo \\\"",
            "echo hi # \"\nrm x\n\"",
            "echo $(rm x)",
            "echo \"$(rm x)\"",
            "echo \"`rm x`\"",
            "ls & rm x",
            "cat a | tee b",
            "find . -delete",
            "find . -execdir touch x {} +",
            "find . -okdir touch x {} +",
            "sed -i s/a/b/ f",
            "sed -n 1p f -i",
            "sort -ro out in",
            "git branch -D x",
            "git diff --output=x",
            "git -c core.pager=x log",
            "git push",
            "gh pr merge 3",
            "python -c 'x'",
            "./ls",
            "A=b ls",
            "echo 'open",
        ] {
            assert!(matches!(sh(c), Act::Other | Act::Touches(_)), "{c}");
        }
    }

    #[test]
    fn a_plan_comes_in_by_heredoc_and_nothing_else_does() {
        let ok = "sounding notary plan submit --session s <<'PLAN'\nvalue: \"a; rm b\"\nPLAN";
        assert_eq!(sh(ok), Act::Free);
        assert_eq!(sh(&format!("{ok}\nrm x")), Act::Touches(vec!["x".into()]));
        assert_eq!(
            sh("sounding notary plan submit <<'P'\na\nP\nrm x\nP"),
            Act::Touches(vec!["x".into()])
        );
        assert_eq!(
            sh("sounding notary plan submit; rm x <<'P'\na\nP"),
            Act::Touches(vec!["x".into()])
        );
        assert_eq!(
            sh("sounding notary plan submit <<P\n$(rm x)\nP"),
            Act::Other
        );
    }

    #[test]
    fn the_switch_is_control_however_it_is_written() {
        for c in [
            "sounding notary off",
            "ls && sounding.exe  notary   off legein",
            "(sounding notary on x)",
            "sounding --db x notary off",
        ] {
            assert_eq!(sh(c), Act::Control, "{c}");
        }
    }

    #[test]
    fn a_write_names_its_file_and_lands_where_it_really_goes() {
        assert_eq!(
            act("Edit", &json!({ "file_path": r"C:\a\b.rs" })),
            Act::Write(vec![PathBuf::from(r"C:\a\b.rs")])
        );
        assert_eq!(act("Edit", &json!({})), Act::Other);
        let dir = std::env::temp_dir().join(format!("notary-landing-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("repo")).expect("dir");
        let root = landing(&dir.join("repo"), &dir);
        assert!(inside(&landing(Path::new("repo/new/file.rs"), &dir), &root));
        assert!(!inside(
            &landing(Path::new("repo/../other.rs"), &dir),
            &root
        ));
        assert!(!inside(
            &landing(Path::new("repo-two/file.rs"), &dir),
            &root
        ));
        assert!(inside(
            &PathBuf::from(root.display().to_string().to_uppercase()),
            &root
        ));
        std::fs::remove_dir_all(&dir).expect("clean");
    }
}
