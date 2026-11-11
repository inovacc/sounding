//! Running git. The token reaches git through a credential helper reading an environment
//! variable, so it never appears in a process's argument list.

use std::path::Path;
use std::process::{Command, Stdio};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use crate::auth::Token;

const TOKEN_ENV: &str = "SOUNDING_MIRROR_GITHUB_TOKEN";

/// The helper answers `get` requests with the token from the environment and nothing else.
const CREDENTIAL_HELPER: &str = r#"!f() { if [ "$1" = get ]; then echo username=x-access-token; echo "password=$SOUNDING_MIRROR_GITHUB_TOKEN"; fi; }; f"#;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// A command that did not succeed.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct RunError {
    message: String,
    output: String,
}

impl RunError {
    /// `message` is the short reason (`exit status 128`); `output` is what the command printed.
    #[must_use]
    pub fn new(message: String, output: String) -> Self {
        Self { message, output }
    }

    /// The command's combined output, which classifies a failure as transient or not.
    #[must_use]
    pub fn output(&self) -> &str {
        &self.output
    }
}

/// Runs external commands.
pub trait Runner {
    /// Runs `program` with `args` in `dir` (or the current directory) and returns its combined
    /// output.
    ///
    /// # Errors
    /// [`RunError`] when the command cannot start or exits unsuccessfully; the output printed
    /// before failing is kept on the error.
    fn run(&self, dir: Option<&Path>, program: &str, args: &[&str]) -> Result<String, RunError>;
}

/// Runs real processes. With a token, every `git` call authenticates through it.
#[derive(Debug, Default)]
pub struct OsRunner {
    github_token: Option<Token>,
}

impl OsRunner {
    /// A runner that authenticates git with `github_token` when given.
    #[must_use]
    pub fn new(github_token: Option<Token>) -> Self {
        Self { github_token }
    }
}

pub(crate) struct PreparedCommand {
    pub(crate) args: Vec<String>,
    pub(crate) env: Vec<(&'static str, String)>,
}

/// For `git` with a token: clears inherited credential helpers, installs ours, and hands the
/// token over in the environment. Anything else passes through untouched.
pub(crate) fn prepare_command(
    program: &str,
    args: &[&str],
    token: Option<&Token>,
) -> PreparedCommand {
    let plain = || args.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
    // git's messages are matched as text (transient failures, "Already up to date."), so they must not be translated.
    // GIT_OPTIONAL_LOCKS=0 stops read-only commands (`status`) from rewriting the index of a repository that is only being analysed.
    let locale = || {
        if program == "git" {
            vec![
                ("LC_ALL", "C".to_owned()),
                ("GIT_OPTIONAL_LOCKS", "0".to_owned()),
            ]
        } else {
            Vec::new()
        }
    };
    let Some(token) = token.filter(|_| program == "git") else {
        return PreparedCommand {
            args: plain(),
            env: locale(),
        };
    };
    let mut prepared = vec![
        "-c".to_owned(),
        "credential.helper=".to_owned(),
        "-c".to_owned(),
        format!("credential.helper={CREDENTIAL_HELPER}"),
    ];
    prepared.extend(plain());
    let mut env = locale();
    env.push((TOKEN_ENV, token.expose().to_owned()));
    env.push(("GIT_TERMINAL_PROMPT", "0".to_owned()));
    PreparedCommand {
        args: prepared,
        env,
    }
}

impl Runner for OsRunner {
    fn run(&self, dir: Option<&Path>, program: &str, args: &[&str]) -> Result<String, RunError> {
        let prepared = prepare_command(program, args, self.github_token.as_ref());
        let mut command = Command::new(program);
        command.args(&prepared.args).stdin(Stdio::null());
        if let Some(dir) = dir {
            command.current_dir(dir);
        }
        for (name, value) in &prepared.env {
            command.env(name, value);
        }
        #[cfg(windows)]
        command.creation_flags(CREATE_NO_WINDOW);

        let output = command
            .output()
            .map_err(|error| RunError::new(format!("start {program}: {error}"), String::new()))?;
        let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
        combined.push_str(&String::from_utf8_lossy(&output.stderr));
        if output.status.success() {
            return Ok(combined);
        }
        let message = match output.status.code() {
            Some(code) => format!("exit status {code}"),
            None => "terminated without an exit status".to_owned(),
        };
        Err(RunError::new(message, combined))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn git_credential_is_passed_outside_the_arguments() {
        let token = Token::new("secret-token");
        let prepared = prepare_command(
            "git",
            &["clone", "https://github.com/acme/private.git", "target"],
            Some(&token),
        );
        let joined = prepared.args.join(" ");
        assert!(
            !joined.contains("secret-token"),
            "token must not appear in arguments"
        );
        assert!(joined.contains("credential.helper="));
        assert!(joined.contains(TOKEN_ENV));
        assert_eq!(prepared.args[..2], ["-c", "credential.helper="]);
        assert!(prepared.args.ends_with(&[
            "clone".to_owned(),
            "https://github.com/acme/private.git".to_owned(),
            "target".to_owned()
        ]));
        assert!(
            prepared
                .env
                .contains(&(TOKEN_ENV, "secret-token".to_owned()))
        );
        assert!(
            prepared
                .env
                .contains(&("GIT_TERMINAL_PROMPT", "0".to_owned()))
        );
        assert!(
            prepared
                .env
                .contains(&("GIT_OPTIONAL_LOCKS", "0".to_owned()))
        );
    }

    #[test]
    fn other_programs_and_missing_tokens_pass_through() {
        let token = Token::new("t");
        let other = prepare_command("gh", &["auth", "status"], Some(&token));
        assert_eq!(other.args, ["auth", "status"]);
        assert!(other.env.is_empty());

        let anonymous = prepare_command("git", &["status"], None);
        assert_eq!(anonymous.args, ["status"]);
        // No token and no helper: only the untranslated locale and the no-index-refresh switch.
        assert_eq!(
            anonymous.env,
            [
                ("LC_ALL", "C".to_owned()),
                ("GIT_OPTIONAL_LOCKS", "0".to_owned())
            ]
        );
    }

    #[test]
    fn runner_debug_does_not_show_the_token() {
        let runner = OsRunner::new(Some(Token::new("secret-token")));
        assert!(!format!("{runner:?}").contains("secret-token"));
    }

    #[test]
    fn run_error_exposes_output_but_displays_only_the_reason() {
        let error = RunError::new("exit status 128".into(), "fatal: nope".into());
        assert_eq!(error.to_string(), "exit status 128");
        assert_eq!(error.output(), "fatal: nope");
    }
}
