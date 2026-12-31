use super::*;
use windows_sys::{
    Win32::UI::Controls::{EM_SETLIMITTEXT, EM_SETSEL},
    w,
};

pub(super) struct Editor {
    handle: HWND,
    key: String,
    pub original: String,
}

pub fn output_key(id: &str) -> String {
    format!("output:{id}")
}

fn original(ch: &audio::Channel) -> &str {
    if ch.output_id.is_some() {
        &ch.label
    } else if ch.label == "System sounds" {
        tr("system")
    } else {
        ch.label.split(" (PID ").next().unwrap_or(&ch.label)
    }
}
pub fn label(p: &Panel, index: usize) -> &str {
    let ch = &p.channels[index];
    p.prefs
        .aliases
        .get(&p.session_keys[index])
        .map_or_else(|| original(ch), String::as_str)
}

pub fn start(h: HWND, p: &mut Panel, id: String, name: &str) {
    if p.editor.is_some() || p.dragging {
        return;
    }
    let current = p.prefs.aliases.get(&id).map_or(name, String::as_str);
    // SAFETY: The native edit is a child of the mixer on the same thread.
    // The control copies its initial text and borrows a system-owned font.
    unsafe {
        let edit = CreateWindowExW(
            WS_EX_CLIENTEDGE,
            w!("EDIT"),
            wide(current).as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            p.px(16),
            p.px(37),
            p.px(p.width() - 112),
            p.px(32),
            h,
            null_mut(),
            null_mut(),
            null(),
        );
        if edit.is_null() {
            p.notice = Some("editError");
            return;
        }
        SendMessageW(
            edit,
            WM_SETFONT,
            GetStockObject(DEFAULT_GUI_FONT) as usize,
            1,
        );
        SendMessageW(edit, EM_SETLIMITTEXT, 128, 0);
        SendMessageW(edit, EM_SETSEL, 0, -1);
        p.editor = Some(Editor {
            handle: edit,
            key: id,
            original: name.to_owned(),
        });
        SetFocus(edit);
    }
}
pub fn edit_channel(h: HWND, p: &mut Panel, index: usize) {
    if let Some(ch) = p.channels.get(index)
        && !ch.is_silent()
    {
        let id = p.session_keys[index].clone();
        let name = original(ch).to_owned();
        start(h, p, id, &name);
    }
}
impl Editor {
    fn read(&self) -> String {
        // SAFETY: The edit is owned by this UI thread and still live.
        unsafe {
            let mut buffer = vec![0u16; GetWindowTextLengthW(self.handle) as usize + 1];
            let n = GetWindowTextW(self.handle, buffer.as_mut_ptr(), buffer.len() as i32);
            String::from_utf16_lossy(&buffer[..n as usize])
        }
    }
}
pub fn finish(h: HWND, p: &mut Panel, accept: bool) {
    let Some(editor) = p.editor.take() else {
        return;
    };
    // SAFETY: Only this function destroys the child while the panel is live.
    unsafe {
        if accept {
            let name = editor.read();
            p.prefs.rename(
                editor.key,
                if name.trim() == editor.original {
                    ""
                } else {
                    &name
                },
            );
            p.save();
        }
        DestroyWindow(editor.handle);
        if GetForegroundWindow() == h {
            SetFocus(h);
        }
        InvalidateRect(h, null(), 0);
    }
}
pub fn handle_key(h: HWND, msg: &MSG) -> bool {
    if msg.message != WM_KEYDOWN || !matches!(msg.wParam as u16, VK_RETURN | VK_ESCAPE) {
        return false;
    }
    PANEL.with(|state| {
        let mut p = state.borrow_mut();
        if !p.editor.as_ref().is_some_and(|e| e.handle == msg.hwnd) {
            return false;
        }
        finish(h, &mut p, msg.wParam as u16 == VK_RETURN);
        true
    })
}
fn target(p: &Panel, x: i32, y: i32) -> Option<usize> {
    if (33..119).contains(&y) {
        return Some(0);
    }
    if !(160..p.footer()).contains(&y) {
        return None;
    }
    (1..=p.capacity())
        .find(|&slot| {
            let t = p.track(slot);
            if t.vertical {
                (x - t.x).abs() <= 45
            } else {
                (t.y - 35..t.y + 27).contains(&y)
            }
        })
        .map(|slot| p.index(slot))
}
pub fn context(h: HWND, p: &mut Panel, x: i32, y: i32) {
    let Some(index) = target(p, x, y).filter(|&i| i < p.channels.len()) else {
        shell::menu(h, p);
        return;
    };
    if p.channels[index].is_silent() {
        return;
    }
    let id = p.session_keys[index].clone();
    let siblings = if index > 0 && !p.prefs.grouped {
        p.prefs.sibling_names(&prefs::key(&p.channels[index]), &id)
    } else {
        Vec::new()
    };
    // SAFETY: The menu is private to this call. No borrowed text survives AppendMenuW.
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return;
        }
        AppendMenuW(menu, MF_STRING, 1, wide(tr("rename")).as_ptr());
        if p.prefs.aliases.contains_key(&id) {
            AppendMenuW(menu, MF_STRING, 2, wide(tr("resetName")).as_ptr());
        }
        for (i, (_, name)) in siblings.iter().enumerate() {
            let action = if p.prefs.aliases.contains_key(&id) {
                "swapAlias"
            } else {
                "useAlias"
            };
            let item = format!("{} « {} »", tr(action), name.replace('&', "&&"));
            AppendMenuW(menu, MF_STRING, i + 3, wide(&item).as_ptr());
        }
        let mut pt = POINT::default();
        GetCursorPos(&mut pt);
        let choice = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            h,
            null(),
        );
        DestroyMenu(menu);
        match choice {
            1 => edit_channel(h, p, index),
            2 => {
                p.prefs.aliases.remove(&id);
                p.save();
            }
            n if n >= 3 => {
                if let Some((other, _)) = siblings.get(n as usize - 3) {
                    p.prefs.swap_names(&id, other);
                    p.save();
                }
            }
            _ => (),
        }
    }
}

#[test]
fn targets_follow_scrolling_and_layout() {
    let mut p = Panel {
        offset: 3,
        ..Panel::default()
    };
    assert_eq!(target(&p, 30, 54), Some(0));
    assert_eq!(target(&p, 60, 182), Some(4));
    assert_eq!(target(&p, 60, 135), None);
    p.vertical = true;
    p.prefs.size = Some((640, 708));
    assert_eq!(target(&p, p.track(5).x, 190), Some(8));
}

#[test]
fn native_edit_reads_unicode_and_cancels_without_writing() {
    let mut p = Panel {
        scale: 96,
        ..Default::default()
    };
    // SAFETY: This test creates and destroys its own invisible host and child.
    unsafe {
        let h = CreateWindowExW(
            0,
            w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            WIDTH,
            HEIGHT,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!h.is_null());
        start(h, &mut p, output_key("a"), "USB");
        let ed = p.editor.as_ref().expect("native edit");
        assert_eq!(ed.read(), "USB");
        SetWindowTextW(ed.handle, w!("Écouteurs 🎧"));
        assert_eq!(ed.read(), "Écouteurs 🎧");
        finish(h, &mut p, false);
        assert!(p.editor.is_none() && p.prefs.aliases.is_empty());
        DestroyWindow(h);
    }
}
