//! `sounding` in a terminal (installed as `sounding.exe` in `~/.local/bin`): the command line as a console program,
//! so the terminal waits for it and it can ask questions. Without arguments, and for `sounding mcp`, it hands over to
//! the window's binary, whose path the window records in `window.path` next to the index each time it starts; before
//! its first start, the one the installer put in the folder above this program's `bin`.

use std::process::{Command, ExitCode};

fn window_exe() -> Option<std::path::PathBuf> {
    let file = index::default_path().with_file_name("window.path");
    let noted = std::fs::read_to_string(file)
        .ok()
        .map(|text| std::path::PathBuf::from(text.trim()))
        .filter(|p| p.is_file());
    noted.or_else(|| installed_window(&std::env::current_exe().ok()?))
}

/// The window installed with this program: `<install>\sounding.exe` for `<install>\bin\sounding.exe`.
fn installed_window(own: &std::path::Path) -> Option<std::path::PathBuf> {
    let bin = own.parent().filter(|dir| dir.ends_with("bin"))?;
    let window = bin.parent()?.join("sounding.exe");
    window.is_file().then_some(window)
}

/// The command line needs more stack than the 1 MiB a Windows main thread gets: building and parsing the command tree
/// overflowed it in an unoptimized build once `feature --deliver` and `repo move` were added (2026-11-21). The work
/// runs on a thread with a stack of its own.
const STACK_BYTES: usize = 32 * 1024 * 1024;

fn main() -> ExitCode {
    // a copy of this program named gh.exe is that tool, not `sounding` (`cli::shims`)
    if let Some(code) = cli::shims::as_tool() {
        std::process::exit(code);
    }
    match std::thread::Builder::new()
        .name("sounding".into())
        .stack_size(STACK_BYTES)
        .spawn(real_main)
        .map(std::thread::JoinHandle::join)
    {
        Ok(Ok(code)) => code,
        Ok(Err(_)) => ExitCode::from(101),
        Err(e) => {
            eprintln!("no se pudo iniciar: {e}");
            ExitCode::from(1)
        }
    }
}

/// What bare `sounding` says when no window is known on this machine, before the list of commands.
const NO_WINDOW: &str = "la ventana de Sounding no está anotada en este equipo (window.path junto al índice); estos son los comandos:";

/// What `sounding mcp` says when no window is known on this machine.
const NO_WINDOW_FOR_MCP: &str = "sounding mcp lo sirve la ventana de Sounding y su ruta no está anotada (window.path junto al índice): abre la ventana una vez";

/// What one start of the program does.
#[derive(Debug, PartialEq, Eq)]
enum Start {
    /// Any other command line: the command line itself runs it.
    Command,
    /// Bare `sounding` with a window known: the window's binary is started and the terminal returns.
    Window(std::path::PathBuf),
    /// `sounding mcp` with a window known: the window's binary runs it and the terminal waits.
    Mcp(std::path::PathBuf),
    /// Bare `sounding` with no window known: this line and an empty one on stderr, then [`help_args`] is run, so
    /// the terminal gets the commands instead of a dead end.
    Help(&'static str),
    /// `sounding mcp` with no window known: this line on stderr and exit code 1.
    Refuse(&'static str),
}

/// Decides the start: `bare` is a command line with no argument, `mcp` one whose first argument is `mcp`, and
/// `window` the window's binary when this machine knows one ([`window_exe`]).
fn start(bare: bool, mcp: bool, window: Option<std::path::PathBuf>) -> Start {
    match (bare, mcp, window) {
        (true, _, Some(exe)) => Start::Window(exe),
        (true, _, None) => Start::Help(NO_WINDOW),
        (false, true, Some(exe)) => Start::Mcp(exe),
        (false, true, None) => Start::Refuse(NO_WINDOW_FOR_MCP),
        (false, false, _) => Start::Command,
    }
}

/// The command line that runs after [`Start::Help`]'s line: the program asked for its help.
fn help_args(program: &std::ffi::OsStr) -> Vec<std::ffi::OsString> {
    vec![program.to_owned(), "--help".into()]
}

fn real_main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    let bare = args.len() == 1;
    let mcp = args.get(1).is_some_and(|a| a == "mcp");
    // the window's path is read only for the two starts that hand over to it
    let window = if bare || mcp { window_exe() } else { None };
    match start(bare, mcp, window) {
        Start::Command => {
            let code = cli::run(args);
            ExitCode::from(u8::try_from(code).unwrap_or(1))
        }
        Start::Help(line) => {
            eprintln!("{line}\n");
            let code = cli::run(help_args(&args[0]));
            ExitCode::from(u8::try_from(code).unwrap_or(1))
        }
        Start::Refuse(line) => {
            eprintln!("{line}");
            ExitCode::from(1)
        }
        // the window: start it and return the terminal
        Start::Window(exe) => match Command::new(exe).args(&args[1..]).spawn() {
            Ok(_) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("no se pudo abrir la ventana: {e}");
                ExitCode::from(1)
            }
        },
        Start::Mcp(exe) => match Command::new(exe).args(&args[1..]).status() {
            Ok(st) => ExitCode::from(u8::try_from(st.code().unwrap_or(1)).unwrap_or(1)),
            Err(e) => {
                eprintln!("no se pudo lanzar sounding mcp: {e}");
                ExitCode::from(1)
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use std::ffi::{OsStr, OsString};
    use std::path::PathBuf;

    use super::*;

    /// Wave 4 item 4.10 (BUG-57): bare `sounding` on a machine with no window known answers with one line and then
    /// runs its own `--help`; it neither starts a window nor stops at a refusal.
    #[test]
    fn with_no_window_known_one_line_and_the_help() {
        let line = "la ventana de Sounding no está anotada en este equipo (window.path junto al índice); estos son los comandos:";
        assert_eq!(start(true, false, None), Start::Help(line));
        assert_eq!(line.lines().count(), 1);
        assert_eq!(
            help_args(OsStr::new("sounding")),
            vec![OsString::from("sounding"), OsString::from("--help")]
        );

        // the other starts are told apart from it
        let exe = PathBuf::from("window.exe");
        assert_eq!(
            start(true, false, Some(exe.clone())),
            Start::Window(exe.clone())
        );
        assert_eq!(start(false, true, Some(exe.clone())), Start::Mcp(exe));
        assert!(matches!(start(false, true, None), Start::Refuse(_)));
        assert_eq!(start(false, false, None), Start::Command);
    }

    /// BUG-186: right after an install the window has not noted its path yet, and it is one folder up.
    #[test]
    fn the_window_installed_beside_it_is_found() {
        let dir = std::env::temp_dir().join(format!("sounding-installed-{}", std::process::id()));
        let own = dir.join("bin").join("sounding.exe");
        std::fs::create_dir_all(dir.join("bin")).expect("folders");
        assert_eq!(installed_window(&own), None);
        let window = dir.join("sounding.exe");
        std::fs::write(&window, "").expect("window");
        assert_eq!(installed_window(&own), Some(window));
        // a program in any other folder has no window beside it
        assert_eq!(
            installed_window(&dir.join("other").join("sounding.exe")),
            None
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
