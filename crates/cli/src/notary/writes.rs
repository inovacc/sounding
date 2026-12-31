//! The files a command line writes, removes or moves, when its text says them for certain: a redirection, or an operand
//! of a command that is known to write it. A name that depends on something this does not read (a substitution, a
//! variable set elsewhere, a loop) is left out, so a file named here is one the command really touches.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{iter, mem};

/// One word of a command: its text, and whether that text is what the shell will use.
#[derive(Clone, Default)]
struct Word {
    text: String,
    unsure: bool,
    /// It starts with an unquoted `~`.
    home: bool,
}

/// What reads the line: a POSIX shell, or PowerShell.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Shell {
    Posix,
    Power,
}

struct Reader {
    shell: Shell,
    /// The folder the line is in, from the one of the call; `None` once a `cd` could not be read.
    at: Option<PathBuf>,
    outer: Vec<Option<PathBuf>>,
    /// The variables the line sets; `None` for one whose value is not known.
    vars: HashMap<String, Option<String>>,
    words: Vec<Word>,
    word: Option<Word>,
    /// The next word is the file of a redirection (`true`), or is only read (`false`).
    redirected: Option<bool>,
    /// The end words of the here-documents whose text starts at the next line.
    heredocs: Vec<String>,
    found: Vec<PathBuf>,
}

/// The files `command` names and changes, absolute or from the folder the command starts in.
pub(super) fn targets(command: &str, shell: Shell) -> Vec<PathBuf> {
    let mut r = Reader {
        shell,
        at: Some(PathBuf::new()),
        outer: Vec::new(),
        vars: HashMap::new(),
        words: Vec::new(),
        word: None,
        redirected: None,
        heredocs: Vec::new(),
        found: Vec::new(),
    };
    // a line that cannot be read to its end keeps what was certain before that point
    let _ = r.read(command);
    r.found
}

impl Reader {
    fn read(&mut self, command: &str) -> Option<()> {
        let posix = self.shell == Shell::Posix;
        let command = command.replace("\r\n", "\n");
        let mut chars = command.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '\\' if posix => match chars.next()? {
                    '\n' => {}
                    other => self.push(other),
                },
                '`' if posix => return None,
                '`' => match chars.next()? {
                    '\n' => {}
                    other => self.push(other),
                },
                '\'' => {
                    self.word.get_or_insert_default();
                    loop {
                        match chars.next()? {
                            '\'' => break,
                            other => self.push(other),
                        }
                    }
                }
                '"' => {
                    self.word.get_or_insert_default();
                    loop {
                        match chars.next()? {
                            '"' => break,
                            '`' if posix => return None,
                            '`' => self.push(chars.next()?),
                            '\\' if posix
                                && matches!(chars.peek(), Some('"' | '\\' | '$' | '`')) =>
                            {
                                self.push(chars.next()?);
                            }
                            '$' if chars.peek() == Some(&'(') => return None,
                            '$' => self.variable(&mut chars),
                            other => self.push(other),
                        }
                    }
                }
                '$' => self.variable(&mut chars),
                '#' if self.word.is_none() => while chars.next_if(|c| *c != '\n').is_some() {},
                '~' if self.word.is_none() => {
                    self.push('~');
                    self.word.get_or_insert_default().home = true;
                }
                '<' => {
                    self.end_word();
                    if chars.next_if_eq(&'<').is_none() {
                        self.redirected = Some(false);
                    } else if chars.next_if_eq(&'<').is_some() {
                        self.redirected = Some(false);
                    } else {
                        let _ = chars.next_if_eq(&'-');
                        while chars.next_if(|c| *c == ' ').is_some() {}
                        let tag: String =
                            iter::from_fn(|| chars.next_if(|c| !c.is_whitespace() && *c != ';'))
                                .filter(|c| !matches!(c, '\'' | '"' | '\\'))
                                .collect();
                        self.heredocs.push(tag);
                    }
                }
                '>' => {
                    // the `2` of `2>file` is not a word of the command
                    if self
                        .word
                        .as_ref()
                        .is_some_and(|w| w.text.chars().all(|c| c.is_ascii_digit()))
                    {
                        self.word = None;
                    }
                    self.end_word();
                    let _ = chars.next_if_eq(&'>');
                    let _ = chars.next_if_eq(&'|');
                    if chars.next_if_eq(&'&').is_some() {
                        while chars.next_if(|c| c.is_ascii_digit() || *c == '-').is_some() {}
                    } else {
                        self.redirected = Some(true);
                    }
                }
                '&' if chars.peek() == Some(&'>') => self.end_word(),
                '(' => {
                    // `((a > b))` compares
                    if chars.peek() == Some(&'(') {
                        return None;
                    }
                    self.end_command();
                    self.outer.push(self.at.clone());
                }
                ')' => {
                    self.end_command();
                    if let Some(at) = self.outer.pop() {
                        self.at = at;
                    }
                }
                '{' | '}' if posix && self.word.is_some() => {
                    self.push(c);
                    self.doubt();
                }
                '{' | '}' | '&' | ';' | '|' => self.end_command(),
                '\n' => {
                    self.end_command();
                    for tag in mem::take(&mut self.heredocs) {
                        loop {
                            let line: String =
                                iter::from_fn(|| chars.next_if(|c| *c != '\n')).collect();
                            let more = chars.next().is_some();
                            if line.trim() == tag {
                                break;
                            }
                            if !more {
                                return None;
                            }
                        }
                    }
                }
                '*' | '?' => {
                    self.push(c);
                    self.stop_at_folder();
                    // the rest of the name is the pattern's
                    while chars
                        .next_if(|c| !c.is_whitespace() && !";|&()<>\"'`".contains(*c))
                        .is_some()
                    {}
                }
                c if c.is_whitespace() => self.end_word(),
                c => self.push(c),
            }
        }
        self.end_command();
        Some(())
    }

    fn push(&mut self, c: char) {
        self.word.get_or_insert_default().text.push(c);
    }

    fn doubt(&mut self) {
        self.word.get_or_insert_default().unsure = true;
    }

    /// A pattern touches files of the folder before it: that folder stands for them.
    fn stop_at_folder(&mut self) {
        let w = self.word.get_or_insert_default();
        let end = w.text.rfind(['/', '\\']).map_or(0, |i| i + 1);
        w.text.truncate(end);
        if w.text.is_empty() {
            w.text.push('.');
        }
    }

    /// `$NAME` or `${NAME}`: its value when this line set it.
    fn variable(&mut self, chars: &mut iter::Peekable<std::str::Chars<'_>>) {
        let braces = chars.next_if_eq(&'{').is_some();
        let name: String =
            iter::from_fn(|| chars.next_if(|c| c.is_alphanumeric() || *c == '_')).collect();
        let whole = !braces || chars.next_if_eq(&'}').is_some();
        match self.vars.get(&name) {
            Some(Some(value)) if whole => {
                let value = value.clone();
                self.word.get_or_insert_default().text.push_str(&value);
            }
            _ => self.doubt(),
        }
    }

    fn end_word(&mut self) {
        let Some(word) = self.word.take() else {
            return;
        };
        match self.redirected.take() {
            Some(true) => self.touch(&word),
            Some(false) => {}
            None => self.words.push(word),
        }
    }

    /// Notes the file a word names, when it is certain.
    fn touch(&mut self, word: &Word) {
        if let Some(path) = self.path(word) {
            self.found.push(path);
        }
    }

    fn path(&self, word: &Word) -> Option<PathBuf> {
        let text = word.text.as_str();
        if word.unsure || text.is_empty() || text.eq_ignore_ascii_case("nul") {
            return None;
        }
        if word.home {
            let rest = text.strip_prefix('~')?;
            if !(rest.is_empty() || rest.starts_with(['/', '\\'])) {
                return None;
            }
            let home = PathBuf::from(std::env::var_os("USERPROFILE")?);
            return Some(home.join(rest.trim_start_matches(['/', '\\'])));
        }
        if self.shell == Shell::Posix && text.starts_with('/') {
            // Git Bash: `/c/x` is `C:\x`; where `/tmp` or `/dev` are is not known here
            let (drive, rest) = text[1..].split_once('/').unwrap_or((&text[1..], ""));
            let letter = drive.chars().next().filter(char::is_ascii_alphabetic)?;
            return (drive.len() == 1).then(|| PathBuf::from(format!("{letter}:\\{rest}")));
        }
        let path = Path::new(text);
        if path.is_absolute() {
            return Some(path.to_owned());
        }
        // `C:x` and `HKCU:\x` are not folders from here
        if text.contains(':') {
            return None;
        }
        Some(self.at.as_ref()?.join(path))
    }

    fn end_command(&mut self) {
        self.end_word();
        self.redirected = None;
        let mut words = mem::take(&mut self.words);
        let lead = words
            .iter()
            .take_while(|w| matches!(w.text.as_str(), "do" | "then" | "else" | "!" | "time"))
            .count();
        words.drain(..lead);
        let Some(first) = words.first() else {
            return;
        };
        if self.shell == Shell::Posix && words.iter().all(|w| assignment(&w.text).is_some()) {
            for w in &words {
                if let Some((name, value)) = assignment(&w.text) {
                    // set twice, it may hold either
                    let known = !w.unsure && !self.vars.contains_key(name);
                    self.vars
                        .insert(name.to_owned(), known.then(|| value.to_owned()));
                }
            }
            return;
        }
        if first.unsure {
            return;
        }
        let name = first.text.to_ascii_lowercase();
        let name = name.rsplit(['/', '\\']).next().unwrap_or(&name);
        let name = name.strip_suffix(".exe").unwrap_or(name).to_owned();
        let args = &words[1..];
        match name.as_str() {
            "cd" | "pushd" | "popd" | "set-location" | "push-location" | "pop-location" => {
                self.at = match args {
                    [to] if to.text != "-" => self.path(to),
                    _ => None,
                };
            }
            "for" | "read" | "export" | "local" | "declare" | "unset" => {
                for w in args {
                    let var = w.text.split('=').next().unwrap_or("");
                    self.vars.insert(var.to_owned(), None);
                }
            }
            _ => {
                for w in written(self.shell, &name, args) {
                    self.touch(&w);
                }
            }
        }
    }
}

/// `NAME=value`, as its two parts.
fn assignment(word: &str) -> Option<(&str, &str)> {
    let (name, value) = word.split_once('=')?;
    let named = !name.is_empty()
        && !name.starts_with(|c: char| c.is_ascii_digit())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    named.then_some((name, value))
}

/// The operands a known command writes, removes or moves.
fn written(shell: Shell, name: &str, args: &[Word]) -> Vec<Word> {
    // in PowerShell these names are its own commands, with its own parameters
    let cmdlet = match (shell, name) {
        (Shell::Power, "rm" | "del" | "erase" | "rd" | "ri" | "rmdir") => "remove-item",
        (Shell::Power, "cp" | "copy" | "cpi") => "copy-item",
        (Shell::Power, "mv" | "move" | "mi") => "move-item",
        (Shell::Power, "ni" | "md" | "mkdir") => "new-item",
        (Shell::Power, "sc") => "set-content",
        (Shell::Power, "ac") => "add-content",
        (Shell::Power, "clc") => "clear-content",
        (_, other) => other,
    };
    match cmdlet {
        "remove-item" | "new-item" | "set-content" | "add-content" | "clear-content"
        | "out-file" | "tee-object" | "rename-item" => cmdlet_paths(args, 1, 0),
        "move-item" => cmdlet_paths(args, 2, 0),
        "copy-item" => cmdlet_paths(args, 2, 1),
        "rm" | "rmdir" | "unlink" | "tee" | "mv" => operands(args, &[]),
        "mkdir" => operands(args, &["-m"]),
        "touch" => operands(args, &["-d", "-r", "-t"]),
        "truncate" => operands(args, &["-s", "-r"]),
        "cp" | "install" | "ln" => {
            // `-t folder` names the destination first
            if let Some(to) = target_option(args) {
                return vec![to];
            }
            let all = operands(args, &["-m"]);
            if all.len() < 2 {
                return Vec::new();
            }
            all.into_iter().next_back().into_iter().collect()
        }
        "sed" | "perl" => in_place(args),
        _ => Vec::new(),
    }
}

/// The folder of `-t folder`, `--target-directory folder` or `--target-directory=folder`.
fn target_option(args: &[Word]) -> Option<Word> {
    let long = "--target-directory";
    let at = args
        .iter()
        .position(|a| a.text == "-t" || a.text.starts_with(long))?;
    let joined = args[at]
        .text
        .strip_prefix(long)
        .and_then(|r| r.strip_prefix('='));
    match joined {
        Some(folder) => Some(Word {
            text: folder.to_owned(),
            ..args[at].clone()
        }),
        None => args.get(at + 1).cloned(),
    }
}

/// The words that are not options, nor the value of one of `valued`.
fn operands(args: &[Word], valued: &[&str]) -> Vec<Word> {
    let mut out = Vec::new();
    let mut args = args.iter();
    let mut only_names = false;
    while let Some(a) = args.next() {
        if only_names || !a.text.starts_with('-') {
            out.push(a.clone());
        } else if a.text == "--" {
            only_names = true;
        } else if valued.contains(&a.text.as_str()) {
            let _ = args.next();
        }
    }
    out
}

/// The files of `sed -i` and `perl -i`: what is left after the program, which is the value of `-e` or the first word.
fn in_place(args: &[Word]) -> Vec<Word> {
    let short = |a: &Word| a.text.starts_with('-') && !a.text.starts_with("--");
    let on = args.iter().any(|a| {
        a.text.starts_with("--in-place")
            || (short(a)
                && a.text
                    .chars()
                    .skip(1)
                    .take_while(char::is_ascii_alphanumeric)
                    .any(|c| c == 'i'))
    });
    if !on {
        return Vec::new();
    }
    let program: Vec<&str> = args
        .iter()
        .filter(|a| short(a) && a.text.ends_with(['e', 'f']))
        .map(|a| a.text.as_str())
        .collect();
    let files = operands(args, &program);
    files
        .into_iter()
        .skip(usize::from(program.is_empty()))
        .collect()
}

/// The files of a PowerShell command: the values of its path parameters and its first `places` loose words, without the
/// first `read` of them, which it only reads.
fn cmdlet_paths(args: &[Word], places: usize, read: usize) -> Vec<Word> {
    let mut named = Vec::new();
    let mut loose = Vec::new();
    let mut source_named = false;
    let mut args = args.iter().peekable();
    while let Some(a) = args.next() {
        let Some(param) = a.text.strip_prefix('-').map(str::to_ascii_lowercase) else {
            loose.push(a.clone());
            continue;
        };
        let switch = param.contains(':')
            || matches!(
                param.as_str(),
                "force"
                    | "recurse"
                    | "append"
                    | "nonewline"
                    | "noclobber"
                    | "verbose"
                    | "whatif"
                    | "passthru"
            );
        if switch {
            continue;
        }
        let value = args.next_if(|v| !v.text.starts_with('-'));
        match param.as_str() {
            "path" | "literalpath" | "filepath" => {
                source_named = true;
                if read == 0 {
                    named.extend(value.cloned());
                }
            }
            "destination" => named.extend(value.cloned()),
            _ => {}
        }
    }
    let used = usize::from(source_named);
    let places = places.saturating_sub(used);
    let read = read.saturating_sub(used);
    named.extend(loose.into_iter().take(places).skip(read));
    named
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(shell: Shell, c: &str) -> Vec<String> {
        targets(c, shell)
            .iter()
            .map(|p| p.display().to_string().replace('\\', "/"))
            .collect()
    }

    #[test]
    fn a_posix_line_names_what_it_writes() {
        for (c, want) in [
            ("echo x > /c/a/b.txt", vec!["c:/a/b.txt"]),
            ("echo x >> 'C:/a b/c.txt' 2>&1", vec!["C:/a b/c.txt"]),
            ("make &> out.log", vec!["out.log"]),
            ("make 2>err.log >/dev/null", vec!["err.log"]),
            ("ls 2>/dev/null; cat < in.txt", vec![]),
            ("cd /b/x && rm -rf one two", vec!["b:/x/one", "b:/x/two"]),
            ("cd /b/x || exit 1\nrm one", vec!["b:/x/one"]),
            ("(cd /b/x; rm one); rm two", vec!["b:/x/one", "two"]),
            ("cd \"$W\" && rm one", vec![]),
            ("rm -f /b/other/*.log", vec!["b:/other/"]),
            ("rm *", vec!["."]),
            ("O=\"C:/t\"; echo x > \"$O/a.log\"", vec!["C:/t/a.log"]),
            ("O=C:/t; O=C:/u; echo x > ${O}/a", vec![]),
            ("for f in a b; do rm \"$f\" keep; done", vec!["keep"]),
            ("cp a /c/d/e", vec!["c:/d/e"]),
            ("cp -t /c/d a b", vec!["c:/d"]),
            ("cp a b --target-directory=/c/d", vec!["c:/d"]),
            ("cp a -t", vec![]),
            ("mv a /c/d", vec!["a", "c:/d"]),
            ("mkdir -p -m 755 x", vec!["x"]),
            ("touch -d yesterday x", vec!["x"]),
            ("cat a | tee -a b", vec!["b"]),
            ("sed -i 's/a/b/' f g", vec!["f", "g"]),
            ("sed -n 1,3p f", vec![]),
            ("perl -i -pe 's/a/b/' f", vec!["f"]),
            ("perl -ne 'print' f", vec![]),
            ("cat > a <<'EOF'\nrm /c/x > /c/y\nEOF\nrm b", vec!["a", "b"]),
            ("cat <<< word > a", vec!["a"]),
            ("echo 'a > b' \"c > d\" # > e", vec![]),
            ("git commit -m \"$(cat x)\" > a", vec![]),
            ("if (( 3 > 2 )); then ls; fi", vec![]),
            ("rm /tmp/x", vec![]),
            ("echo x >", vec![]),
            ("rm 'open", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(files(Shell::Posix, c), want, "{c}");
        }
    }

    #[test]
    fn a_powershell_line_names_what_it_writes() {
        for (c, want) in [
            ("Set-Content -Path 'C:\\a\\b' -Value x", vec!["C:/a/b"]),
            ("'x' | Out-File C:\\a\\b -Encoding utf8", vec!["C:/a/b"]),
            ("Remove-Item -Recurse -Force B:\\x", vec!["B:/x"]),
            ("Copy-Item a C:\\d", vec!["C:/d"]),
            ("Copy-Item -Path a -Destination C:\\d", vec!["C:/d"]),
            ("Copy-Item -Path a C:\\d", vec!["C:/d"]),
            ("mv a b", vec!["a", "b"]),
            ("Set-Location C:\\d; del e", vec!["C:/d/e"]),
            ("echo x > $null", vec![]),
            ("Remove-Item HKCU:\\x", vec![]),
            ("Get-Content C:\\a", vec![]),
        ] {
            assert_eq!(files(Shell::Power, c), want, "{c}");
        }
    }

    #[test]
    fn a_tilde_is_the_home_only_unquoted() {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        let want: Vec<PathBuf> = home.into_iter().map(|h| h.join("x")).collect();
        assert_eq!(targets("rm ~/x", Shell::Posix), want);
        assert_eq!(targets("rm '~/x'", Shell::Posix), [PathBuf::from("~/x")]);
    }
}
