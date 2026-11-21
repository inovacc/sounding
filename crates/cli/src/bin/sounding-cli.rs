//! `sounding` in a terminal (installed as `sounding.exe` in `~/.local/bin`): the command line as a console program,
//! so the terminal waits for it and it can ask questions. Without arguments, and for `sounding mcp`, it hands over to
//! the window's binary, whose path the window records in `window.path` next to the index each time it starts.

use std::process::{Command, ExitCode};

fn window_exe() -> Option<std::path::PathBuf> {
    let file = index::default_path().with_file_name("window.path");
    let text = std::fs::read_to_string(file).ok()?;
    let p = std::path::PathBuf::from(text.trim());
    p.is_file().then_some(p)
}

/// The command line needs more stack than the 1 MiB a Windows main thread gets: building and parsing the command tree
/// overflowed it in an unoptimized build once `feature --deliver` and `repo move` were added (2026-11-21). The work
/// runs on a thread with a stack of its own.
const STACK_BYTES: usize = 32 * 1024 * 1024;

fn main() -> ExitCode {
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

fn real_main() -> ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().collect();
    if args.len() == 1 || args.get(1).is_some_and(|a| a == "mcp") {
        let Some(exe) = window_exe() else {
            if args.len() == 1 {
                // no window known on this machine: the terminal gets the commands instead of a dead end
                eprintln!(
                    "la ventana de Sounding no está anotada en este equipo (window.path junto al índice); estos son los comandos:\n"
                );
                let code = cli::run(vec![args[0].clone(), "--help".into()]);
                return ExitCode::from(u8::try_from(code).unwrap_or(1));
            }
            eprintln!(
                "sounding mcp lo sirve la ventana de Sounding y su ruta no está anotada (window.path junto al índice): abre la ventana una vez"
            );
            return ExitCode::from(1);
        };
        let mut cmd = Command::new(exe);
        cmd.args(&args[1..]);
        if args.len() == 1 {
            // the window: start it and return the terminal
            return match cmd.spawn() {
                Ok(_) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("no se pudo abrir la ventana: {e}");
                    ExitCode::from(1)
                }
            };
        }
        return match cmd.status() {
            Ok(st) => ExitCode::from(u8::try_from(st.code().unwrap_or(1)).unwrap_or(1)),
            Err(e) => {
                eprintln!("no se pudo lanzar sounding mcp: {e}");
                ExitCode::from(1)
            }
        };
    }
    let code = cli::run(args);
    ExitCode::from(u8::try_from(code).unwrap_or(1))
}
