//! `sounding path`: whether a new terminal finds this program, and the folder's place in the person's PATH (the value
//! `Path` of `HKCU\Environment`). The installer runs `--add` after it installs and `--remove` before it uninstalls
//! (BUG-186). Only this program's own folder is ever added or taken out; the rest of the value is written back unit by
//! unit and with its own type.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result, bail};
use windows_registry::{CURRENT_USER, Key, LOCAL_MACHINE, Type};

const NAME: &str = "Path";
const PROGRAM: &str = "sounding.exe";
const USER_KEY: &str = "Environment";
const MACHINE_KEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";
/// `HRESULT_FROM_WIN32(ERROR_FILE_NOT_FOUND)`: the key or the value is not there.
const NOT_THERE: u32 = 0x8007_0002;
/// The longest value an environment variable can have, in UTF-16 units.
const LONGEST: usize = 32_767;

const SEPARATOR: u16 = b';' as u16;

/// What `sounding path` was asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Show,
    Add,
    Remove,
}

/// The PATH as the registry holds it: its UTF-16 units without the final null, and its type.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stored {
    units: Vec<u16>,
    ty: Type,
}

/// Runs the command and returns what it prints.
pub(crate) fn run(act: Act) -> Result<String> {
    let folder = folder_of(&std::env::current_exe().context("la ruta de este programa")?)?;
    if act != Act::Show {
        let key = CURRENT_USER
            .create(USER_KEY)
            .context("abriendo HKCU\\Environment")?;
        if change(&key, &folder, act)? {
            tell_open_programs();
        }
    }
    let (user, entries) = stored()?;
    let first = entries
        .iter()
        .map(|dir| Path::new(dir).join(PROGRAM))
        .find(|p| p.is_file());
    let there = user.is_some_and(|s| holds(&s.units, &folder));
    Ok(render(&folder, there, first.as_deref()))
}

/// The folders a new terminal searches, in order.
pub(crate) fn new_terminal_path() -> Result<Vec<String>> {
    Ok(stored()?.1)
}

/// The person's PATH as stored, and the folders of the whole PATH a new terminal gets.
fn stored() -> Result<(Option<Stored>, Vec<String>)> {
    let user = match CURRENT_USER.open(USER_KEY) {
        Ok(key) => read(&key)?,
        Err(e) if e.code().0.cast_unsigned() == NOT_THERE => None,
        Err(e) => return Err(e).context("abriendo HKCU\\Environment"),
    };
    // a new terminal's PATH is the machine's entries and then the person's
    let machine = LOCAL_MACHINE
        .open(MACHINE_KEY)
        .ok()
        .and_then(|key| read(&key).ok().flatten());
    let mut entries = Vec::new();
    for stored in [&machine, &user].into_iter().flatten() {
        entries.extend(folders(&stored.units));
    }
    Ok((user, entries))
}

fn render(folder: &str, there: bool, first: Option<&Path>) -> String {
    let state = if there {
        "está en el PATH"
    } else {
        "no está en el PATH del usuario (sounding path --add la añade)"
    };
    let found = match first {
        None => "una terminal nueva no encuentra sounding".to_owned(),
        Some(p) => {
            let other = p
                .parent()
                .is_none_or(|dir| !same(&dir.to_string_lossy(), folder));
            format!(
                "una terminal nueva encuentra {}{}",
                p.display(),
                if other { " (no es este programa)" } else { "" }
            )
        }
    };
    format!("{folder}: {state}\n{found}\n")
}

/// The folder this command speaks of: the one of the console program that is running, or the `bin` beside the window's
/// program when that is the one running.
pub(crate) fn folder_of(exe: &Path) -> Result<String> {
    let dir = exe.parent().context("este programa no tiene carpeta")?;
    let bin = dir.join("bin");
    let folder: PathBuf = if bin.join(PROGRAM).is_file() {
        bin
    } else {
        dir.to_path_buf()
    };
    if !folder.join(PROGRAM).is_file() {
        bail!(
            "{} no contiene {PROGRAM}: no es una instalación de Sounding",
            folder.display()
        );
    }
    let folder = folder
        .to_str()
        .context("la ruta de este programa no es texto Unicode")?;
    if folder.contains(';') {
        bail!("{folder} contiene ';' y no puede ser una entrada del PATH");
    }
    Ok(folder.to_owned())
}

/// Adds `folder` to the value `Path` of `key` or takes it out. Returns whether anything was written: nothing is when
/// the value already is as asked, and nothing is when it cannot be read.
fn change(key: &Key, folder: &str, act: Act) -> Result<bool> {
    let before = read(key)?;
    let units = before.as_ref().map_or(&[][..], |s| &s.units);
    let after = match act {
        Act::Show => None,
        Act::Add => with(units, folder),
        Act::Remove => without(units, folder),
    };
    let Some(after) = after else {
        return Ok(false);
    };
    if after.len() > LONGEST {
        bail!("el PATH del usuario pasaría de {LONGEST} caracteres: no se escribe nada");
    }
    if after.is_empty() {
        // the folder was the only entry: the value is taken out, as before the installer made it
        key.remove_value(NAME)
            .context("quitando el PATH del usuario")?;
        return Ok(true);
    }
    let ty = before.map_or(Type::ExpandString, |s| s.ty);
    let bytes: Vec<u8> = after
        .iter()
        .chain(&[0])
        .flat_map(|u| u.to_le_bytes())
        .collect();
    key.set_bytes(NAME, ty, &bytes)
        .context("escribiendo el PATH del usuario")?;
    Ok(true)
}

/// The value `Path` of `key`; `None` when there is none, an error when it is not text.
fn read(key: &Key) -> Result<Option<Stored>> {
    let value = match key.get_value(NAME) {
        Ok(value) => value,
        Err(e) if e.code().0.cast_unsigned() == NOT_THERE => return Ok(None),
        Err(e) => return Err(e).context("leyendo el PATH"),
    };
    let ty = value.ty();
    let bytes: &[u8] = &value;
    let (pairs, odd) = bytes.as_chunks::<2>();
    if !matches!(ty, Type::String | Type::ExpandString) || !odd.is_empty() {
        bail!("el PATH del registro no es un texto: no se toca");
    }
    let mut units: Vec<u16> = pairs.iter().map(|b| u16::from_le_bytes(*b)).collect();
    while units.last() == Some(&0) {
        units.pop();
    }
    if units.contains(&0) {
        bail!("el PATH del registro tiene un nulo en medio: no se toca");
    }
    Ok(Some(Stored { units, ty }))
}

/// The value with `folder` as its last entry, or `None` when it is there already. A final `;` stays final, so that
/// taking the entry out again gives back the same value.
fn with(units: &[u16], folder: &str) -> Option<Vec<u16>> {
    if holds(units, folder) {
        return None;
    }
    let mut out = units.to_vec();
    let closed = out.last() == Some(&SEPARATOR);
    if !out.is_empty() && !closed {
        out.push(SEPARATOR);
    }
    out.extend(folder.encode_utf16());
    if closed {
        out.push(SEPARATOR);
    }
    Some(out)
}

/// The value without the entries that are `folder`, or `None` when it has none.
fn without(units: &[u16], folder: &str) -> Option<Vec<u16>> {
    if !holds(units, folder) {
        return None;
    }
    let kept: Vec<&[u16]> = units
        .split(|u| *u == SEPARATOR)
        .filter(|entry| !same(&expanded(entry), folder))
        .collect();
    Some(kept.join(&SEPARATOR))
}

fn holds(units: &[u16], folder: &str) -> bool {
    folders(units).iter().any(|entry| same(entry, folder))
}

/// The entries of a PATH as folders: variables expanded, quotes taken off, empty entries left out.
fn folders(units: &[u16]) -> Vec<String> {
    units
        .split(|u| *u == SEPARATOR)
        .map(expanded)
        .filter(|entry| !entry.is_empty())
        .collect()
}

/// One entry with its `%NAME%` replaced by this process's value; a name that is not set stays as it is written.
fn expanded(entry: &[u16]) -> String {
    let text = String::from_utf16_lossy(entry);
    let mut rest = text.trim().trim_matches('"');
    let mut out = String::new();
    while let Some((before, after)) = rest.split_once('%') {
        out.push_str(before);
        match after.split_once('%') {
            Some((name, tail)) if !name.is_empty() && std::env::var_os(name).is_some() => {
                out.push_str(&std::env::var_os(name).unwrap_or_default().to_string_lossy());
                rest = tail;
            }
            _ => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Whether two folders are the same entry: without case and without a last slash.
fn same(a: &str, b: &str) -> bool {
    let plain = |s: &str| {
        s.trim_end_matches(['\\', '/'])
            .replace('/', "\\")
            .to_lowercase()
    };
    plain(a) == plain(b)
}

/// Tells the open programs that the environment changed, so that a terminal opened from the desktop reads it again.
/// A window that does not answer is passed over.
#[allow(unsafe_code)]
fn tell_open_programs() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    let what: Vec<u16> = "Environment\0".encode_utf16().collect();
    // SAFETY: `what` is a null-terminated UTF-16 string that outlives the call, which only returns once every window
    // has answered or been passed over; the result pointer may be null.
    unsafe {
        SendMessageTimeoutW(
            HWND_BROADCAST,
            WM_SETTINGCHANGE,
            0,
            what.as_ptr() as isize,
            SMTO_ABORTIFHUNG,
            1000,
            std::ptr::null_mut(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = r"C:\Users\ana\AppData\Local\Sounding\bin";

    /// A key of its own under `HKCU\Software`, removed at the end; the person's PATH is never opened.
    struct Scratch {
        key: Key,
        path: String,
    }

    impl Scratch {
        fn new(name: &str) -> Self {
            let path = format!(r"Software\SoundingTests\path-{name}-{}", std::process::id());
            let key = CURRENT_USER.create(&path).expect("scratch key");
            Self { key, path }
        }

        fn text(&self) -> String {
            let stored = read(&self.key).expect("read").expect("value");
            String::from_utf16(&stored.units).expect("text")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = CURRENT_USER.remove_tree(&self.path);
        }
    }

    #[test]
    fn added_once_when_asked_twice() {
        let s = Scratch::new("twice");
        s.key.set_string(NAME, r"C:\a;C:\b").expect("set");
        assert!(change(&s.key, FOLDER, Act::Add).expect("add"));
        assert!(!change(&s.key, FOLDER, Act::Add).expect("again"));
        // the same folder written otherwise is the same entry
        assert!(!change(&s.key, &format!("{}\\", FOLDER.to_uppercase()), Act::Add).expect("case"));
        assert_eq!(s.text(), format!(r"C:\a;C:\b;{FOLDER}"));
        assert_eq!(s.key.get_type(NAME).expect("type"), Type::String);
    }

    #[test]
    fn variables_and_the_type_are_kept_and_the_value_comes_back() {
        let s = Scratch::new("expand");
        // Windows' own default value ends with a separator
        let before = r"%USERPROFILE%\AppData\Local\Microsoft\WindowsApps;";
        s.key.set_expand_string(NAME, before).expect("set");
        let bytes = s.key.get_value(NAME).expect("before");
        change(&s.key, FOLDER, Act::Add).expect("add");
        assert_eq!(s.text(), format!("{before}{FOLDER};"));
        assert_eq!(s.key.get_type(NAME).expect("type"), Type::ExpandString);
        change(&s.key, FOLDER, Act::Remove).expect("remove");
        assert_eq!(s.key.get_value(NAME).expect("after"), bytes);
    }

    #[test]
    fn an_absent_value_is_made_and_taken_out_again() {
        let s = Scratch::new("absent");
        assert!(!change(&s.key, FOLDER, Act::Remove).expect("nothing to remove"));
        assert!(change(&s.key, FOLDER, Act::Add).expect("add"));
        assert_eq!(s.text(), FOLDER);
        assert_eq!(s.key.get_type(NAME).expect("type"), Type::ExpandString);
        assert!(change(&s.key, FOLDER, Act::Remove).expect("remove"));
        assert_eq!(read(&s.key).expect("read"), None);
    }

    #[test]
    fn a_value_over_2048_characters_is_kept_whole() {
        let s = Scratch::new("long");
        let before = (0..200)
            .map(|n| format!(r"C:\tools\number-{n}"))
            .collect::<Vec<_>>()
            .join(";");
        assert!(before.len() > 2048);
        s.key.set_string(NAME, &before).expect("set");
        change(&s.key, FOLDER, Act::Add).expect("add");
        assert_eq!(s.text(), format!("{before};{FOLDER}"));
    }

    #[test]
    fn a_value_that_would_pass_the_limit_is_not_written() {
        let s = Scratch::new("limit");
        // one unit is the separator: this one lands exactly on the limit, the next one passes it
        let fits = "x".repeat(LONGEST - FOLDER.len() - 1);
        s.key.set_string(NAME, &fits).expect("set");
        assert!(change(&s.key, FOLDER, Act::Add).expect("on the limit"));
        let over = "x".repeat(LONGEST - FOLDER.len());
        s.key.set_string(NAME, &over).expect("set");
        assert!(change(&s.key, FOLDER, Act::Add).is_err());
        assert_eq!(s.text(), over);
    }

    #[test]
    fn an_entry_in_the_middle_is_the_only_one_taken_out() {
        let s = Scratch::new("middle");
        s.key
            .set_string(
                NAME,
                format!(r#"C:\a;{FOLDER}\;;"C:\b c";C:\Sounding\bin2"#),
            )
            .expect("set");
        assert!(change(&s.key, FOLDER, Act::Remove).expect("remove"));
        assert_eq!(s.text(), r#"C:\a;;"C:\b c";C:\Sounding\bin2"#);
        assert!(!change(&s.key, FOLDER, Act::Remove).expect("again"));
    }

    #[test]
    fn a_value_that_is_not_text_is_left_alone() {
        let s = Scratch::new("bytes");
        for (ty, bytes) in [
            (Type::Bytes, &[1_u8, 2, 3][..]),
            // an odd number of bytes
            (Type::String, &[b'C', 0, 0, 0, 0][..]),
            (Type::String, &[b'C', 0, 0, 0, b'D', 0, 0, 0][..]),
        ] {
            s.key.set_bytes(NAME, ty, bytes).expect("set");
            let before = s.key.get_value(NAME).expect("before");
            assert!(change(&s.key, FOLDER, Act::Add).is_err());
            assert!(change(&s.key, FOLDER, Act::Remove).is_err());
            assert_eq!(s.key.get_value(NAME).expect("after"), before);
        }
    }

    #[test]
    fn the_folder_is_the_console_programs() {
        let dir = std::env::temp_dir().join(format!("sounding-path-{}", std::process::id()));
        let bin = dir.join("bin");
        std::fs::create_dir_all(&bin).expect("folders");
        // a build folder holds no sounding.exe: it never goes on the PATH
        assert!(folder_of(&dir.join("sounding-cli.exe")).is_err());
        std::fs::write(bin.join(PROGRAM), "").expect("console program");
        std::fs::write(dir.join(PROGRAM), "").expect("window");
        let expected = bin.to_string_lossy().into_owned();
        assert_eq!(folder_of(&bin.join(PROGRAM)).expect("console"), expected);
        assert_eq!(folder_of(&dir.join(PROGRAM)).expect("window"), expected);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_says_which_program_a_new_terminal_finds() {
        let own = render(FOLDER, true, Some(&Path::new(FOLDER).join(PROGRAM)));
        assert_eq!(
            own,
            format!(
                "{FOLDER}: está en el PATH\nuna terminal nueva encuentra {FOLDER}\\{PROGRAM}\n"
            )
        );
        let other = render(FOLDER, true, Some(Path::new(r"C:\x\sounding.exe")));
        assert!(other.ends_with("C:\\x\\sounding.exe (no es este programa)\n"));
        let none = render(FOLDER, false, None);
        assert!(none.contains("no está en el PATH"));
        assert!(none.ends_with("una terminal nueva no encuentra sounding\n"));
    }
}
