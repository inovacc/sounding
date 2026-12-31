//! Which processes hold a folder (a working directory, an open file inside it), so that a refused removal names them
//! instead of saying "another process". Best effort: any failure returns what was gathered, possibly nothing.
#![allow(unsafe_code)]

use std::path::Path;

/// A process that holds a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Holder {
    pub pid: u32,
    /// The file name of the process image (`pwsh.exe`), or `proceso` when it could not be read.
    pub image: String,
}

/// The text a refusal shows for these holders: `pwsh.exe (27560), cmd.exe (4)`, or the generic wording when none is
/// known.
pub(crate) fn describe(holders: &[Holder]) -> String {
    if holders.is_empty() {
        return "otro proceso (un directorio de trabajo, un archivo abierto)".to_string();
    }
    holders
        .iter()
        .map(|h| format!("{} ({})", h.image, h.pid))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The processes that hold `folder`, other than Sounding itself.
#[cfg(windows)]
pub(crate) fn holders(folder: &Path) -> Vec<Holder> {
    let own = std::process::id();
    pids_using(folder)
        .into_iter()
        .filter(|pid| *pid != own)
        .map(|pid| Holder {
            pid,
            image: image_name(pid).unwrap_or_else(|| "proceso".to_string()),
        })
        .collect()
}

#[cfg(not(windows))]
pub(crate) fn holders(_folder: &Path) -> Vec<Holder> {
    Vec::new()
}

/// Process ids the system lists as using the folder (`FileProcessIdsUsingFileInformation`).
#[cfg(windows)]
fn pids_using(folder: &Path) -> Vec<u32> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Wdk::Storage::FileSystem::{
        FileProcessIdsUsingFileInformation, NtQueryInformationFile,
    };
    use windows_sys::Wdk::System::SystemServices::FILE_PROCESS_IDS_USING_FILE_INFORMATION;
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::IO_STATUS_BLOCK;

    const STATUS_INFO_LENGTH_MISMATCH: i32 = 0xC000_0004_u32 as i32;
    const START: usize = 4 * 1024;
    const CAP: usize = 1024 * 1024;

    let wide: Vec<u16> = folder
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    // SAFETY: `wide` is NUL-terminated and outlives the call; the security attributes and template handle are null,
    // which CreateFileW accepts. The returned handle is checked before use and closed below.
    let handle = unsafe {
        CreateFileW(
            wide.as_ptr(),
            FILE_READ_ATTRIBUTES,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE || handle.is_null() {
        return Vec::new();
    }

    let mut size = START;
    let mut pids = Vec::new();
    loop {
        // u64 elements keep the buffer aligned for the `usize` ids that follow the count
        let mut buf = vec![0u64; size.div_ceil(8)];
        let byte_len = buf.len() * 8;
        let Ok(length) = u32::try_from(byte_len) else {
            break;
        };
        // SAFETY: zeroed IO_STATUS_BLOCK is a valid initial value (plain integers and a pointer-sized union).
        let mut status_block: IO_STATUS_BLOCK = unsafe { std::mem::zeroed() };
        // SAFETY: `handle` is a valid open handle; `buf` is writable for `length` bytes and 8-aligned;
        // `status_block` is a valid out pointer; the class matches the buffer layout read below.
        let status = unsafe {
            NtQueryInformationFile(
                handle,
                &mut status_block,
                buf.as_mut_ptr().cast(),
                length,
                FileProcessIdsUsingFileInformation,
            )
        };
        if status == STATUS_INFO_LENGTH_MISMATCH {
            size = match size.checked_mul(2) {
                Some(n) if n <= CAP => n,
                _ => break,
            };
            continue;
        }
        if status < 0 {
            break;
        }
        let base = buf.as_ptr().cast::<u8>();
        let list_at = std::mem::offset_of!(FILE_PROCESS_IDS_USING_FILE_INFORMATION, ProcessIdList);
        // SAFETY: the buffer holds at least 4 bytes (START is 4 KiB), so the count at offset 0 is in bounds.
        let count = unsafe { std::ptr::read_unaligned(base.cast::<u32>()) } as usize;
        let id_size = std::mem::size_of::<usize>();
        let fits = count
            .checked_mul(id_size)
            .and_then(|n| n.checked_add(list_at))
            .is_some_and(|end| end <= byte_len);
        if fits {
            for i in 0..count {
                // SAFETY: `list_at + (i + 1) * id_size <= byte_len` was checked above, so the read stays inside
                // `buf`; the read is unaligned-safe.
                let id = unsafe {
                    std::ptr::read_unaligned(base.add(list_at + i * id_size).cast::<usize>())
                };
                if let Ok(pid) = u32::try_from(id) {
                    pids.push(pid);
                }
            }
        }
        break;
    }
    // SAFETY: `handle` is the valid handle opened above and is closed exactly once.
    unsafe { CloseHandle(handle) };
    pids.sort_unstable();
    pids.dedup();
    pids
}

/// The file name of the image of process `pid`, when the process can be opened and queried.
#[cfg(windows)]
fn image_name(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };

    // SAFETY: OpenProcess takes plain values; a null result means it failed and is checked.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if process.is_null() {
        return None;
    }
    let mut buf = vec![0u16; 32768];
    let mut len = u32::try_from(buf.len()).ok()?;
    // SAFETY: `process` is a valid handle; `buf` is writable for `len` u16 units and `len` is updated by the call to
    // the number of units written (without the NUL).
    let ok = unsafe { QueryFullProcessImageNameW(process, 0, buf.as_mut_ptr(), &mut len) };
    // SAFETY: `process` is the valid handle opened above and is closed exactly once.
    unsafe { CloseHandle(process) };
    if ok == 0 {
        return None;
    }
    let written = buf.get(..len as usize)?;
    let full = String::from_utf16_lossy(written);
    let name = full.rsplit(['\\', '/']).next().unwrap_or(&full);
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_process_with_its_working_directory_in_the_folder_is_named() {
        let dir = std::env::temp_dir().join(format!("sounding-holders-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut child = std::process::Command::new("cmd")
            .args(["/c", "ping -n 30 127.0.0.1 >nul"])
            .current_dir(&dir)
            .spawn()
            .unwrap();
        std::thread::sleep(std::time::Duration::from_millis(500));
        let found = holders(&dir);
        let _ = child.kill();
        let _ = child.wait();
        let hit = found.iter().find(|h| h.pid == child.id());
        assert!(hit.is_some(), "holders: {found:?}");
        assert!(!hit.unwrap().image.is_empty());

        let free =
            std::env::temp_dir().join(format!("sounding-holders-free-{}", std::process::id()));
        std::fs::create_dir_all(&free).unwrap();
        assert!(holders(&free).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&free);
    }

    #[test]
    fn describe_names_the_holders_or_falls_back() {
        assert_eq!(
            describe(&[]),
            "otro proceso (un directorio de trabajo, un archivo abierto)"
        );
        let one = Holder {
            pid: 1,
            image: "x.exe".to_string(),
        };
        assert_eq!(describe(&[one]), "x.exe (1)");
    }
}
