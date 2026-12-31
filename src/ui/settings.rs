use super::*;
use std::os::windows::ffi::OsStrExt;
use windows_sys::{
    Win32::{System::Registry::*, UI::Shell::ShellExecuteW},
    w,
};

const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: *const u16 = w!("Voluminuss");

fn command() -> Option<Vec<u16>> {
    let exe = std::env::current_exe().ok()?;
    let line: Vec<_> = "\""
        .encode_utf16()
        .chain(exe.as_os_str().encode_wide())
        .chain("\" --tray\0".encode_utf16())
        .collect();
    (line.len() <= 261).then_some(line)
}
#[derive(Debug, PartialEq)]
pub(super) enum Startup {
    Enabled,
    Disabled,
    Other(String),
    Unavailable,
}
fn classify(expected: &[u16], actual: &[u16]) -> Startup {
    if expected == actual {
        return Startup::Enabled;
    }
    let Some(value) = actual
        .strip_suffix(&[0])
        .and_then(|v| String::from_utf16(v).ok())
    else {
        return Startup::Unavailable;
    };
    let Some(path) = value
        .strip_prefix('"')
        .and_then(|v| v.strip_suffix("\" --tray"))
    else {
        return Startup::Unavailable;
    };
    let file = std::path::Path::new(path);
    if !file.is_absolute() || path.contains('"') || path.chars().any(char::is_control) {
        return Startup::Unavailable;
    }
    let name = file
        .file_name()
        .and_then(|v| v.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if name == "voluminuss.exe"
        || (name.starts_with("voluminuss-") && name.ends_with("-x64-portable.exe"))
    {
        Startup::Other(path.to_owned())
    } else {
        Startup::Unavailable
    }
}
fn registered() -> Startup {
    let Some(expected) = command() else {
        return Startup::Unavailable;
    };
    let mut data = [0u16; 261];
    let mut bytes = std::mem::size_of_val(&data) as u32;
    // SAFETY: The buffer is writable for the supplied byte count. Only accept this executable's entry.
    unsafe {
        match RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        ) {
            ERROR_FILE_NOT_FOUND => Startup::Disabled,
            ERROR_SUCCESS => classify(&expected, &data[..bytes as usize / 2]),
            _ => Startup::Unavailable,
        }
    }
}
fn set_startup(current: &Startup) -> bool {
    if *current == Startup::Unavailable || registered() != *current {
        return false;
    }
    let Some(line) = command() else { return false };
    // SAFETY: Both keys are static. The quoted, terminated command lives through the synchronous write.
    unsafe {
        let result = if *current != Startup::Enabled {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ,
                line.as_ptr().cast(),
                (line.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME)
        };
        result == ERROR_SUCCESS
    }
}

pub struct Page {
    pub focus: Option<usize>,
    pub startup: Startup,
}
impl Page {
    pub fn open() -> Self {
        Self {
            focus: None,
            startup: registered(),
        }
    }
}
pub const ROWS: [(&str, i32); 9] = [
    ("language", 74),
    ("startup", 110),
    ("theme", 174),
    ("orientation", 210),
    ("levels", 246),
    ("step", 310),
    ("group", 346),
    ("repo", 404),
    ("updates", 440),
];
pub const BACK: usize = ROWS.len();
pub fn hit(p: &Panel, x: i32, y: i32) -> Option<usize> {
    if (x - p.width() + 28).abs() < 16 && (y - 19).abs() < 16 {
        return Some(BACK);
    }
    if !(14..p.width() - 14).contains(&x) {
        return None;
    }
    ROWS.iter().position(|(_, cy)| (y - cy).abs() < 17)
}
const OPTIONS: [Option<bool>; 3] = [None, Some(true), Some(false)];
const STEPS: [Option<u8>; 4] = [None, Some(2), Some(5), Some(10)];
fn choices(p: &Panel, row: usize) -> (&'static [&'static str], usize) {
    let index = |value| OPTIONS.iter().position(|v| *v == value).unwrap_or_default();
    match row {
        0 => (&["auto", "fr", "en"], index(p.prefs.french)),
        2 => (&["auto", "dark", "light"], index(p.prefs.dark)),
        3 => (&["across", "upright"], usize::from(p.vertical)),
        5 => (
            &["1", "2", "5", "10"],
            STEPS
                .iter()
                .position(|s| *s == p.prefs.step)
                .unwrap_or_default(),
        ),
        _ => (&[], 0),
    }
}
fn label(key: &'static str) -> &'static str {
    match key {
        "1" => "1 %",
        "2" => "2 %",
        "5" => "5 %",
        "10" => "10 %",
        _ => tr(key),
    }
}
pub fn value(p: &Panel, row: usize) -> &'static str {
    let (options, index) = choices(p, row);
    label(options[index])
}
fn choose(h: HWND, p: &Panel, row: usize) -> Option<usize> {
    let (options, current) = choices(p, row);
    // SAFETY: The popup copies all strings and returns a command before being destroyed.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for (i, key) in options.iter().enumerate() {
            AppendMenuW(
                menu,
                if i == current { MF_CHECKED } else { MF_STRING },
                i + 1,
                wide(label(key)).as_ptr(),
            );
        }
        let mut pt = POINT {
            x: p.px(p.width() - 22),
            y: p.px(ROWS[row].1 + 15),
        };
        ClientToScreen(h, &mut pt);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTALIGN,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        (cmd as usize).checked_sub(1).filter(|i| *i < options.len())
    }
}
pub fn activate(h: HWND, p: &mut Panel, row: usize) {
    let page = p.settings.as_mut().unwrap();
    page.focus = Some(row);
    p.notice = None;
    match row {
        BACK => return post(h, OPEN),
        1 => {
            if let Startup::Other(path) = &page.startup {
                let question = format!(
                    "{}\n\n{}\n\n{}",
                    tr("otherCopy"),
                    path,
                    tr("replaceStartup")
                );
                // SAFETY: The synchronous dialog borrows both strings until it returns.
                if unsafe {
                    MessageBoxW(
                        h,
                        wide(&question).as_ptr(),
                        w!("Voluminuss"),
                        MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION,
                    )
                } != IDYES
                {
                    return;
                }
            }
            if !set_startup(&page.startup) {
                p.notice = Some("startFail");
            }
            page.startup = registered();
            return;
        }
        4 => p.prefs.hide_levels = !p.prefs.hide_levels,
        6 => p.prefs.grouped = !p.prefs.grouped,
        8 => return p.release_menu(h),
        7 => {
            let url = w!("https://github.com/lainksss/Voluminuss");
            // SAFETY: Only fixed repository URLs are opened on explicit activation.
            if unsafe { ShellExecuteW(h, w!("open"), url, null(), null(), SW_SHOWNORMAL) } as isize
                <= 32
            {
                p.notice = Some("linkFail");
            }
            return;
        }
        _ => {
            let Some(i) = choose(h, p, row) else { return };
            match row {
                0 => {
                    p.prefs.french = OPTIONS[i];
                    LANGUAGE.set(p.prefs.french);
                }
                2 => {
                    p.prefs.dark = OPTIONS[i];
                    p.dark = p.prefs.dark.unwrap_or_else(paint::dark);
                }
                3 => p.vertical = i == 1,
                5 => p.prefs.step = STEPS[i],
                _ => return,
            }
        }
    }
    p.save();
}
pub fn key(h: HWND, p: &mut Panel, key: u16) {
    let page = p.settings.as_mut().unwrap();
    match key {
        VK_ESCAPE => post(h, OPEN),
        VK_SPACE | VK_RETURN => {
            if let Some(row) = page.focus {
                activate(h, p, row)
            }
        }
        VK_TAB | VK_UP | VK_DOWN => {
            // SAFETY: Query Shift on the dispatching thread.
            let reverse =
                key == VK_UP || (key == VK_TAB && unsafe { GetKeyState(VK_SHIFT as i32) } < 0);
            page.focus = Some(if reverse {
                (page.focus.unwrap_or(0) + BACK) % (BACK + 1)
            } else {
                (page.focus.unwrap_or(BACK) + 1) % (BACK + 1)
            });
            p.hover = None;
        }
        _ => (),
    }
}

#[test]
fn settings_hit_targets_and_compact_size_are_independent() {
    let mut p = Panel::default();
    p.prefs.size = Some((WIDTH, 274));
    p.settings = Some(Page {
        focus: None,
        startup: Startup::Disabled,
    });
    assert_eq!(p.footer() + 46, HEIGHT);
    for (i, &(_, y)) in ROWS.iter().enumerate() {
        assert_eq!(hit(&p, WIDTH - 35, y), Some(i));
        assert!(y + 17 <= HEIGHT);
    }
    assert_eq!(hit(&p, WIDTH - 28, 19), Some(BACK));
    key(null_mut(), &mut p, VK_UP);
    assert_eq!(p.settings.as_ref().unwrap().focus, Some(BACK));
    key(null_mut(), &mut p, VK_DOWN);
    assert_eq!(p.settings.as_ref().unwrap().focus, Some(0));
    p.settings = None;
    assert_eq!(p.footer() + 46, 274);
}
#[test]
fn sign_in_command_quotes_the_path_and_starts_in_the_tray() {
    let line = command().unwrap();
    assert_eq!(
        line,
        wide(&format!(
            "\"{}\" --tray",
            std::env::current_exe().unwrap().display()
        ))
    );
}
pub(super) fn installer_disabled_updates() -> bool {
    let mut disabled = 0u32;
    let mut bytes = 4;
    // SAFETY: The output buffer holds exactly one DWORD. Missing values enable automatic checks.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Voluminuss"),
            w!("NoAutoUpdates"),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut disabled as *mut u32).cast(),
            &mut bytes,
        ) == ERROR_SUCCESS
            && disabled == 1
    }
}
#[test]
fn startup_conflicts_require_a_known_command() {
    let own = wide(r#""C:\Apps\voluminuss.exe" --tray"#);
    assert_eq!(classify(&own, &own), Startup::Enabled);
    assert_eq!(
        classify(
            &own,
            &wide(r#""C:\Dev\target\release\voluminuss.exe" --tray"#)
        ),
        Startup::Other(r"C:\Dev\target\release\voluminuss.exe".into())
    );
    for invalid in [
        r#""C:\Apps\other.exe" --tray"#,
        r#""voluminuss.exe" --tray"#,
        r#""C:\Apps\voluminuss.exe" --tray extra"#,
    ] {
        assert_eq!(classify(&own, &wide(invalid)), Startup::Unavailable);
    }
}
