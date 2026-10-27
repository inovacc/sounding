//! The command line's output in the terminal that started it. The release binary is a Windows GUI
//! program, which Windows starts without a console, so `sounding repos` typed in a terminal would
//! print nothing; [`attach`] joins the parent's console first. Output already redirected (a pipe
//! to an agent, a file) is left as it is. Debug builds are console programs and need nothing.

/// Attaches the parent process's console when standard output goes nowhere.
#[cfg(all(windows, not(debug_assertions)))]
#[allow(unsafe_code)]
pub(crate) fn attach() {
    use std::os::windows::io::AsRawHandle;
    if !std::io::stdout().as_raw_handle().is_null() {
        return;
    }
    // SAFETY: AttachConsole takes a process id by value and touches no memory Rust owns;
    // ATTACH_PARENT_PROCESS is the documented constant. A failure (no parent console) leaves the
    // process as it was, and the command's output then goes nowhere, as before.
    unsafe {
        windows_sys::Win32::System::Console::AttachConsole(
            windows_sys::Win32::System::Console::ATTACH_PARENT_PROCESS,
        );
    }
}

/// Nothing to attach: a debug build already has its console.
#[cfg(not(all(windows, not(debug_assertions))))]
pub(crate) fn attach() {}
