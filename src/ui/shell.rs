use super::*;
use std::mem::size_of;
use windows_sys::Win32::{Graphics::Dwm::*, System::LibraryLoader::GetModuleHandleW, UI::Shell::*};
use windows_sys::w;

pub fn taskbar_message() -> u32 {
    static MSG: std::sync::OnceLock<u32> = std::sync::OnceLock::new();
    // SAFETY: The registered string is static and nul-terminated.
    *MSG.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

pub fn notify(h: HWND, action: u32) -> bool {
    // SAFETY: The window class retains the icon through NIM_DELETE. The tooltip
    // fits in the zero-initialized fixed buffer.
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as _,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            uCallbackMessage: TRAY,
            hIcon: GetClassLongPtrW(h, GCLP_HICON) as _,
            ..Default::default()
        };
        for (dest, ch) in data.szTip.iter_mut().zip("Voluminuss".encode_utf16()) {
            *dest = ch;
        }
        Shell_NotifyIconW(action, &data) != 0
    }
}

fn icon() -> HICON {
    let mut pixels = [0u32; 32 * 32];
    for (i, pixel) in pixels.iter_mut().enumerate() {
        let x = i % 32;
        let y = i / 32;
        let height = [5, 10, 14, 8, 4][(x / 7).min(4)];
        if x % 7 < 4 && (16 - height..16 + height).contains(&y) {
            *pixel = 0xff46bcaa;
        }
    }
    // SAFETY: 32 rows of a 1-bit AND mask and 32-bit BGRA color data.
    unsafe {
        CreateIcon(
            null_mut(),
            32,
            32,
            1,
            32,
            [0u8; 128].as_ptr(),
            pixels.as_ptr().cast(),
        )
    }
}

fn constrain(area: &RECT, (x, y): (i32, i32), width: i32, height: i32) -> (i32, i32) {
    (
        x.clamp(area.left, (area.right - width).max(area.left)),
        y.clamp(area.top, (area.bottom - height).max(area.top)),
    )
}

pub fn remember_position(h: HWND, p: &mut Panel) {
    // SAFETY: Use the monitor containing most of the window, even if its
    // top-left corner was dragged across a monitor boundary.
    unsafe {
        let mut r = RECT::default();
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let monitor = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        if GetWindowRect(h, &mut r) != 0 && GetMonitorInfoW(monitor, &mut info) != 0 {
            p.prefs.position = Some(constrain(
                &info.rcWork,
                (r.left, r.top),
                r.right - r.left,
                r.bottom - r.top,
            ));
        }
    }
}

pub fn position(h: HWND, p: &mut Panel) {
    // SAFETY: Use desktop pixel coordinates and the nearest available work area.
    unsafe {
        let mut pt = POINT::default();
        if let Some((x, y)) = p.prefs.position {
            pt = POINT { x, y }
        } else {
            GetCursorPos(&mut pt);
        }
        let monitor = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return;
        }
        let area = info.rcWork;
        let mut dx = 96;
        let mut dy = 96;
        GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        p.scale = dx.max(96) as i32;
        if p.settings.is_none()
            && let Some((w, h)) = p.prefs.size
        {
            let limit = |span: i32| (span * 96 / p.scale - 24).max(0);
            p.prefs.size = Some((
                w.min(limit(area.right - area.left)).max(WIDTH),
                h.min(limit(area.bottom - area.top)).max(p.min_height()),
            ));
            p.reflow();
        }
        let width = p.px(p.width());
        let height = p.px(p.footer() + 46);
        let anchor = p.prefs.position.unwrap_or((
            area.right - width - p.px(12),
            area.bottom - height - p.px(12),
        ));
        let (x, y) = constrain(&area, anchor, width, height);
        SetWindowPos(h, HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE);
        let corner = DWMWCP_ROUND;
        DwmSetWindowAttribute(
            h,
            DWMWA_WINDOW_CORNER_PREFERENCE as _,
            (&corner as *const i32).cast(),
            4,
        );
    }
}

pub fn menu(h: HWND, p: &mut Panel) {
    // SAFETY: The menu is owned here. TrackPopupMenu returns the selected id
    // synchronously and never retains the temporary labels.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        for (id, key) in [
            (1, "open"),
            (7, "preferences"),
            (2, "refresh"),
            (3, if p.vertical { "horizontal" } else { "vertical" }),
            (5, "fr"),
            (6, "en"),
            (4, "quit"),
        ] {
            if id == 4 {
                AppendMenuW(menu, MF_SEPARATOR, 0, null());
            }
            AppendMenuW(menu, MF_STRING, id, wide(tr(key)).as_ptr());
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        SetForegroundWindow(h);
        let cmd = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        match cmd {
            1 => post(h, OPEN),
            7 => post(h, SETTINGS),
            2 if p.watch.is_some() => p.refresh(h),
            2 => post(h, OPEN),
            3 => {
                p.layout();
                if IsWindowVisible(h) == 0 {
                    post(h, OPEN)
                }
            }
            4 => post(h, EXIT),
            5 | 6 => {
                p.prefs.french = Some(cmd == 5);
                LANGUAGE.set(p.prefs.french);
                p.save();
            }
            _ => (),
        }
    }
}

pub fn run() -> windows::core::Result<()> {
    // SAFETY: The class, message loop and all UI state belong to this thread.
    // The window and tray share an owned icon until message processing ends.
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = w!("Voluminuss.Mixer");
        let silent = std::env::args_os().nth(1).is_some_and(|s| s == "--tray");
        let existing = FindWindowW(class, null());
        if !existing.is_null() {
            if !silent {
                post(existing, OPEN);
            }
            return Ok(());
        }
        let image = icon();
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: GetModuleHandleW(null()),
            hIcon: image,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(windows::core::Error::from_thread());
        }
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class,
            w!("Voluminuss"),
            WS_POPUP | WS_THICKFRAME | WS_CLIPCHILDREN,
            0,
            0,
            WIDTH,
            HEIGHT,
            null_mut(),
            null_mut(),
            wc.hInstance,
            null(),
        );
        if h.is_null() {
            MessageBoxW(
                null_mut(),
                wide(tr("fail")).as_ptr(),
                w!("Voluminuss"),
                MB_ICONERROR,
            );
            return Err(windows::core::Error::from_thread());
        }
        PANEL.with(|state| {
            let mut p = state.borrow_mut();
            p.prefs = prefs::Preferences::load();
            LANGUAGE.set(p.prefs.french);
            p.vertical = p.prefs.vertical;
            p.tray = notify(h, NIM_ADD);
            if !silent || !p.tray {
                post(h, OPEN);
            }
        });
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if rename::handle_key(h, &msg) {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        PANEL.with(|p| *p.borrow_mut() = Panel::default());

        UnregisterClassW(class, wc.hInstance);
        DestroyIcon(image);
    }
    Ok(())
}

pub fn settings() {
    // SAFETY: Both strings are static. Only the Windows sound settings URI is opened.
    unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            w!("ms-settings:sound"),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}
pub fn outputs(h: HWND, p: &mut Panel) {
    p.notice = None;
    let Ok(items) = audio::output::list() else {
        p.notice = Some("switch");
        return;
    };
    // SAFETY: The selected id indexes an immutable snapshot, validated again by Core Audio.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        let aliases = CreatePopupMenu();
        for (i, (label, key, active)) in items.iter().enumerate() {
            let display = p
                .prefs
                .aliases
                .get(&rename::output_key(key))
                .unwrap_or(label);
            if !aliases.is_null() {
                let item = if display == label {
                    label.clone()
                } else {
                    format!("{display} ({label})")
                };
                AppendMenuW(
                    aliases,
                    MF_STRING,
                    items.len() + i + 1,
                    wide(&item.replace('&', "&&")).as_ptr(),
                );
            }
            AppendMenuW(
                menu,
                if *active { MF_CHECKED } else { MF_STRING },
                i + 1,
                wide(&display.replace('&', "&&")).as_ptr(),
            );
        }
        if !aliases.is_null() {
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            if AppendMenuW(
                menu,
                MF_POPUP,
                aliases as usize,
                wide(tr("renameOutput")).as_ptr(),
            ) == 0
            {
                DestroyMenu(aliases);
            }
        }
        let mut pt = POINT {
            x: p.px(16),
            y: p.px(75),
        };
        ClientToScreen(h, &mut pt);
        let id = TrackPopupMenu(menu, TPM_RETURNCMD, pt.x, pt.y, 0, h, null());
        DestroyMenu(menu);
        if id as usize > items.len() {
            if let Some((label, key, _)) = items.get(id as usize - items.len() - 1) {
                rename::start(h, p, rename::output_key(key), label);
            }
            return;
        }
        if id > 0
            && let Some((_, key, false)) = items.get(id as usize - 1)
        {
            if audio::output::select(key).is_err() {
                p.notice = Some("switch");
            }
            p.refresh(h);
        }
    }
}

pub fn resize(h: HWND, p: &mut Panel) {
    if p.sizing {
        return;
    }
    // SAFETY: Keep the tray anchor until the user picks a position.
    unsafe {
        let mut r = RECT::default();
        let height = p.px(p.footer() + 46);
        if IsWindowVisible(h) != 0 && GetWindowRect(h, &mut r) != 0 && r.bottom - r.top != height {
            if p.prefs.position.is_some() {
                position(h, p);
                return;
            }
            SetWindowPos(
                h,
                null_mut(),
                r.left,
                r.bottom - height,
                r.right - r.left,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
}

pub fn hit_test(h: HWND, packed: isize) -> isize {
    // SAFETY: WM_NCHITTEST carries signed screen coordinates. Keep the
    // custom client area while delegating the resize loop to Windows.
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(h, &mut r);
        let x = packed as i16 as i32;
        let y = (packed >> 16) as i16 as i32;
        let dpi = GetDpiForWindow(h).max(96) as i32;
        edge(
            x - r.left,
            y - r.top,
            r.right - r.left,
            r.bottom - r.top,
            dpi,
        ) as isize
    }
}
fn edge(x: i32, y: i32, w: i32, h: i32, dpi: i32) -> u32 {
    let g = (dpi * 6 + 48) / 96;
    match (x < g, x >= w - g, y < g, y >= h - g) {
        (true, _, true, _) => HTTOPLEFT,
        (_, true, true, _) => HTTOPRIGHT,
        (true, _, _, true) => HTBOTTOMLEFT,
        (_, true, _, true) => HTBOTTOMRIGHT,
        (true, _, _, _) => HTLEFT,
        (_, true, _, _) => HTRIGHT,
        (_, _, true, _) => HTTOP,
        (_, _, _, true) => HTBOTTOM,
        _ if y * 96 < 32 * dpi && (w - x) * 96 >= 80 * dpi => HTCAPTION,
        _ => HTCLIENT,
    }
}
#[test]
fn header_moves_without_intercepting_grips_buttons_or_sliders() {
    assert_eq!(edge(90, 17, 388, 460, 96), HTCAPTION);
    assert_eq!(edge(250, 40, 776, 920, 192), HTCAPTION);
    assert_eq!(edge(652, 34, 776, 920, 192), HTCLIENT);
    assert_eq!(edge(360, 17, 388, 460, 96), HTCLIENT);
    assert_eq!(edge(1, 1, 388, 460, 96), HTTOPLEFT);
    assert_eq!(edge(387, 459, 388, 460, 96), HTBOTTOMRIGHT);
    assert_eq!(edge(326, 17, 388, 460, 96), HTCLIENT);
    assert_eq!(edge(58, 95, 388, 460, 96), HTCLIENT);
}

#[test]
fn saved_position_stays_inside_the_available_desktop() {
    let area = RECT {
        left: -1920,
        top: 0,
        right: 0,
        bottom: 1040,
    };
    assert_eq!(constrain(&area, (-1700, 12), 388, 460), (-1700, 12));
    assert_eq!(constrain(&area, (1800, 990), 388, 460), (-388, 580));
    assert_eq!(constrain(&area, (-3000, -800), 388, 460), (-1920, 0));
}
