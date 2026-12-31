mod paint;
mod prefs;
mod releases;
mod rename;
const RELEASE: u32 = WM_APP + 6;
mod settings;
mod shell;
const SETTINGS: u32 = WM_APP + 5;
use crate::{
    audio,
    command::{Change, Percent},
    events::{self, Watch},
};
pub use shell::run;
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const WIDTH: i32 = 388;
const HEIGHT: i32 = 460;
const OPEN: u32 = WM_APP + 1;
const TRAY: u32 = WM_APP + 2;
const DISMISS: u32 = WM_APP + 3;
const EXIT: u32 = WM_APP + 4;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
thread_local! {
    static LANGUAGE:std::cell::Cell<Option<bool>>=const{std::cell::Cell::new(None)};
    // SAFETY: Resolve the default once per UI thread without retaining pointers.
    static SYSTEM_FRENCH:bool=unsafe{windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 1023 == 12};
}
fn tr(key: &str) -> &'static str {
    let text = if LANGUAGE.get().unwrap_or_else(|| SYSTEM_FRENCH.with(|&v| v)) {
        include_str!("../../locales/fr.txt")
    } else {
        include_str!("../../locales/en.txt")
    };
    text.lines()
        .filter_map(|s| s.split_once('='))
        .find(|(k, _)| *k == key)
        .map_or("", |(_, v)| v)
}

#[derive(Default)]
struct Panel {
    releases: releases::Checks,
    settings: Option<settings::Page>,
    siblings: Vec<(usize, audio::Channel)>,
    editor: Option<rename::Editor>,
    watch: Option<Watch>,
    channels: Vec<audio::Channel>,
    session_keys: Vec<String>,
    levels: Vec<Option<(u8, bool)>>,
    offset: usize,
    focus: usize,
    vertical: bool,
    prefs: prefs::Preferences,
    hidden: bool,
    silent: bool,
    count: usize,
    icons: Vec<std::cell::OnceCell<paint::Icon>>,
    dark: bool,
    notice: Option<&'static str>,
    dragging: bool,
    pending: bool,
    error: bool,
    tray: bool,
    scale: i32,
    sizing: bool,
    hover: Option<(i32, i32)>,
}
thread_local! {static PANEL:RefCell<Panel>=RefCell::new(Panel::default());}

#[derive(Clone, Copy)]
struct Track {
    x: i32,
    y: i32,
    len: i32,
    vertical: bool,
}
impl Track {
    fn value(self, x: i32, y: i32) -> i32 {
        let d = if self.vertical {
            self.y + self.len - y
        } else {
            x - self.x
        };
        (d.clamp(0, self.len) * 100 + self.len / 2) / self.len
    }
    fn contains(self, x: i32, y: i32) -> bool {
        if self.vertical {
            (x - self.x).abs() <= 18 && (self.y - 7..=self.y + self.len + 7).contains(&y)
        } else {
            (y - self.y).abs() <= 15 && (self.x - 7..=self.x + self.len + 7).contains(&x)
        }
    }
}
impl Panel {
    fn width(&self) -> i32 {
        self.prefs.size.map_or(WIDTH, |s| s.0)
    }
    fn min_height(&self) -> i32 {
        if self.settings.is_some() {
            return HEIGHT;
        }
        if self.vertical { 398 } else { 274 }
    }
    fn toggle_size(&mut self, h: HWND) {
        self.prefs.size = if self.prefs.size.is_some() {
            None
        } else {
            Some((640, 708))
        };
        self.reflow();
        self.save();
        shell::position(h, self);
    }
    fn reflow(&mut self) {
        self.offset = self.offset.min(self.max_offset());
        if self.focus > 0 {
            self.offset = self
                .offset
                .min(self.focus - 1)
                .max(self.focus.saturating_sub(self.capacity()));
        }
    }
    fn footer(&self) -> i32 {
        if self.settings.is_some() {
            return self.prefs.size.map_or(HEIGHT, |s| s.1.max(HEIGHT)) - 46;
        }
        if let Some((_, height)) = self.prefs.size {
            return height.max(self.min_height()) - 46;
        }
        if self.vertical && self.channels.len() > 1 {
            414
        } else {
            166 + 62 * self.channels.len().saturating_sub(1).clamp(1, 4) as i32
        }
    }
    fn capacity(&self) -> usize {
        if self.vertical {
            ((self.width() - 28) / 90) as usize
        } else {
            ((self.footer() - 166) / 62).max(1) as usize
        }
    }
    fn max_offset(&self) -> usize {
        self.channels.len().saturating_sub(1 + self.capacity())
    }
    fn px(&self, n: i32) -> i32 {
        (n * self.scale + 48) / 96
    }
    fn track(&self, slot: usize) -> Track {
        if slot == 0 {
            Track {
                x: 58,
                y: 95,
                len: self.width() - 130,
                vertical: false,
            }
        } else if self.vertical {
            Track {
                x: 14 + (self.width() - 28) * (2 * slot as i32 - 1) / (2 * self.capacity() as i32),
                y: 215,
                len: (self.footer() - 292).max(60),
                vertical: true,
            }
        } else {
            Track {
                x: 58,
                y: 201 + 62 * (slot as i32 - 1),
                len: self.width() - 175,
                vertical: false,
            }
        }
    }
    fn index(&self, slot: usize) -> usize {
        if slot == 0 { 0 } else { self.offset + slot }
    }
    fn mute_point(&self, slot: usize) -> (i32, i32) {
        let t = self.track(slot);
        if t.vertical {
            (t.x - 16, self.footer() - 24)
        } else if slot > 0 {
            (self.width() - 62, t.y)
        } else {
            (32, t.y)
        }
    }
    fn release_audio(&mut self) {
        self.watch = None;
        self.icons = Vec::new();
        self.channels = Vec::new();
        self.siblings = Vec::new();
        self.session_keys = Vec::new();
        self.levels = Vec::new();
    }
    fn group(&mut self) {
        let mut rows = std::collections::BTreeMap::new();
        for (index, ch) in std::mem::take(&mut self.channels).into_iter().enumerate() {
            if index == 0 {
                self.channels.push(ch);
                continue;
            }
            let id = format!("group:{}", prefs::key(&ch));
            let row = *rows.entry(id.clone()).or_insert(self.channels.len());
            if row == self.channels.len() {
                self.channels.push(ch);
                self.session_keys.push(id);
            } else {
                self.siblings.push((row, ch));
            }
        }
    }
    fn read_row(&self, index: usize) -> Option<(u8, bool)> {
        if self.channels[index].is_silent() {
            return None;
        }
        let mut value = self.channels[index].read().ok()?;
        let first = self.siblings.partition_point(|(row, _)| *row < index);
        for (row, ch) in &self.siblings[first..] {
            if *row != index {
                break;
            }
            let (level, muted) = ch.read().ok()?;
            value = (value.0.max(level), value.1 && muted);
        }
        Some(value)
    }
    fn row_region(&self, index: usize) -> Option<RECT> {
        let slot = if index == 0 {
            0
        } else if index > self.offset && index <= self.offset + self.capacity() {
            index - self.offset
        } else {
            return None;
        };
        let t = self.track(slot);
        let (left, top, right, bottom) = if t.vertical {
            (t.x - 38, t.y - 13, t.x + 38, self.footer() - 4)
        } else {
            (0, t.y - 17, self.width(), t.y + 17)
        };
        let area = RECT {
            left: self.px(left),
            top: self.px(top),
            right: self.px(right),
            bottom: self.px(bottom),
        };
        Some(area)
    }
    fn invalidate_row(&self, h: HWND, index: usize) {
        let Some(area) = self.row_region(index) else {
            return;
        };
        // SAFETY: Windows copies the client coordinates during this call.
        unsafe {
            InvalidateRect(h, &area, 0);
        }
    }
    fn refresh(&mut self, h: HWND) {
        if self.dragging {
            self.pending = true;
            return;
        }
        let focused = self
            .session_keys
            .get(self.focus)
            .filter(|_| self.focus != 0)
            .cloned();
        self.watch = None;
        let mut watch = Watch::new(h as isize);
        self.channels = audio::enumerate(Some(&mut watch)).unwrap_or_default();
        self.watch = Some(watch);
        self.count = 0;
        let mut hidden_apps = std::collections::BTreeSet::new();
        let mut index = 0;
        self.channels.retain(|c| {
            index += 1;
            if index == 1 {
                return true;
            }
            let app = prefs::key(c);
            let hidden = self.prefs.hidden.contains(&app);
            if hidden && (!self.prefs.grouped || hidden_apps.insert(app)) {
                self.count += 1;
            }
            hidden == self.hidden
        });
        if self.silent && !self.channels.is_empty() {
            let mut seen: std::collections::BTreeSet<_> =
                self.channels.iter().skip(1).map(prefs::key).collect();
            seen.extend(self.prefs.hidden.iter().cloned());
            self.channels.truncate(1);
            self.channels.extend(shell::without_session(seen));
        }
        let (keys, migrated) = self.prefs.session_keys(&self.channels);
        self.session_keys = keys;
        self.siblings.clear();
        if self.prefs.grouped && !self.silent {
            self.session_keys.truncate(1);
            self.group();
            self.siblings.sort_unstable_by_key(|(row, _)| *row);
        }
        if migrated {
            self.save();
        }
        self.icons.clear();
        self.icons
            .resize_with(self.channels.len(), Default::default);
        self.focus = focused
            .and_then(|key| self.session_keys.iter().position(|k| *k == key))
            .unwrap_or(0);
        self.reflow();
        self.error = false;
        self.levels.resize(self.channels.len(), None);
        for i in 0..self.channels.len() {
            self.levels[i] = self.read_row(i);
        }
        shell::resize(h, self);
    }
    fn change(&mut self, change: Change) {
        if let Some(ch) = self.channels.get(self.focus) {
            self.error = ch.apply(change).is_err();
            for (row, member) in &self.siblings {
                if *row == self.focus {
                    self.error |= member.apply(change).is_err();
                }
            }
            self.levels[self.focus] = self.read_row(self.focus);
        }
    }
    fn mute(&mut self) {
        if let Some(Some((_, muted))) = self.levels.get(self.focus) {
            self.change(Change::Mute(!muted))
        }
    }
    // Only button highlights depend on pointer position. Keep the button
    // center so crossing empty space or moving within one button is free.
    fn highlight(&self, x: i32, y: i32) -> Option<(i32, i32)> {
        if self.settings.is_some() {
            return settings::hit(self, x, y).map(|id| (0, id as i32));
        }
        let right = self.width() - 28;
        let near = |cx: i32, cy: i32| (x - cx).abs() <= 15 && (y - cy).abs() <= 15;
        for (cx, cy, enabled) in [
            (right - 34, 17, true),
            (right, 17, true),
            (right - 34, 53, self.editor.is_some()),
            (right, 53, self.editor.is_some()),
            (right - 34, 140, self.max_offset() > 0),
            (right, 140, self.max_offset() > 0),
            (right, self.footer() + 22, true),
        ] {
            if enabled && near(cx, cy) {
                return Some((cx, cy));
            }
        }
        for slot in 0..=self.capacity() {
            if self.index(slot) >= self.channels.len() {
                break;
            }
            let (mx, my) = self.mute_point(slot);
            if near(mx, my) {
                return Some((mx, my));
            }
            if slot > 0 && near(mx + 34, my) {
                return Some((mx + 34, my));
            }
        }
        None
    }
    fn slide(&mut self, x: i32, y: i32) -> bool {
        let slot = if self.focus == 0 {
            0
        } else {
            self.focus - self.offset
        };
        let value = self.track(slot).value(x, y);
        if matches!(self.levels.get(self.focus),Some(Some((level,_))) if i32::from(*level)==value) {
            return false;
        }
        self.change(Change::Volume(Percent::bounded(value)));
        true
    }
    fn scroll(&mut self, by: isize) {
        if self.dragging {
            return;
        }
        self.offset = self.offset.saturating_add_signed(by).min(self.max_offset());
        self.focus = 0;
    }
    fn layout(&mut self) {
        if !self.dragging {
            self.vertical = !self.vertical;
            self.scroll(0);
            self.save();
        }
    }
    fn save(&mut self) {
        self.prefs.vertical = self.vertical;
        self.notice = self.prefs.save().err().map(|_| "save");
    }
    fn hide(&mut self, h: HWND, index: usize) {
        if index > 0
            && !self.silent
            && let Some(ch) = self.channels.get(index)
        {
            self.prefs.toggle(prefs::key(ch));
            self.save();
            self.refresh(h);
        }
    }
    fn tab(&mut self, h: HWND, hidden: bool) {
        if !self.silent && self.hidden == hidden && self.watch.is_some() {
            self.scroll(-(self.offset as isize));
            return;
        }
        self.silent = false;
        self.hidden = hidden;
        self.offset = 0;
        self.refresh(h);
    }
    fn silent_tab(&mut self, h: HWND) {
        self.hidden = false;
        self.silent = true;
        self.focus = 0;
        self.offset = 0;
        self.refresh(h);
    }
    fn key(&mut self, h: HWND, key: u16) {
        if self.dragging {
            return;
        }
        match key {
            VK_OEM_COMMA => post(h, SETTINGS),
            VK_F2 => rename::edit_channel(h, self, self.focus),
            VK_F11 => self.toggle_size(h),
            VK_ESCAPE => post(h, DISMISS),
            VK_SPACE | VK_RETURN => self.mute(),
            VK_LEFT | VK_DOWN | VK_RIGHT | VK_UP => {
                if let Some(Some((v, _))) = self.levels.get(self.focus) {
                    let step = if key == VK_LEFT || key == VK_DOWN {
                        -1
                    } else {
                        1
                    };
                    self.change(Change::Volume(Percent::bounded(
                        *v as i32 + step * i32::from(self.prefs.step.unwrap_or(1)),
                    )));
                }
            }
            VK_TAB if !self.channels.is_empty() => {
                let n = self.channels.len();
                // SAFETY: Called during keyboard dispatch on the window thread.
                let backwards = unsafe { GetKeyState(VK_SHIFT as i32) < 0 };
                self.focus = (self.focus + if backwards { n - 1 } else { 1 }) % n;
                if self.focus > 0 {
                    self.offset = self
                        .offset
                        .min(self.focus - 1)
                        .max(self.focus.saturating_sub(self.capacity()));
                }
            }
            0x48 => self.hide(h, self.focus),
            0x54 if self.hidden => self.silent_tab(h),
            0x54 => self.tab(h, !self.silent),
            0x4f => shell::outputs(h, self),
            VK_F5 => self.refresh(h),
            0x56 => self.layout(),
            VK_APPS => shell::menu(h, self),
            _ => (),
        }
    }
    fn click(&mut self, h: HWND, x: i32, y: i32) {
        if self.dragging {
            return;
        }
        if y < 32 && x > self.width() - 46 {
            self.layout();
            return;
        }
        if y < 32 && x > self.width() - 80 {
            self.toggle_size(h);
            return;
        }
        if (33..76).contains(&y) {
            shell::outputs(h, self);
            return;
        }
        if y > self.footer() {
            if x > self.width() - 50 {
                post(h, SETTINGS)
            } else if self.releases.tag.is_some() && self.notice.is_none() && !self.error {
                self.release_menu(h);
            } else {
                shell::settings();
            }
            return;
        }
        if (122..158).contains(&y) {
            if x >= self.width() - 80 {
                self.scroll(if x < self.width() - 44 { -1 } else { 1 })
            } else if x < 198 {
                self.tab(h, x >= 108)
            } else if x < 270 {
                self.silent_tab(h);
            }
            return;
        }
        for slot in 0..=self.capacity() {
            let index = self.index(slot);
            if index >= self.channels.len() {
                break;
            }
            let (mx, my) = self.mute_point(slot);
            if slot > 0 && (x - (mx + 34)).abs() < 16 && (y - my).abs() < 16 {
                self.hide(h, index);
                return;
            }
            if (x - mx).abs() <= 17 && (y - my).abs() <= 16 {
                self.focus = index;
                self.mute();
                return;
            }
            if !self.channels[index].is_silent() && self.track(slot).contains(x, y) {
                self.focus = index;
                self.dragging = true;
                // SAFETY: Capture stays on the UI thread until button up or capture loss.
                unsafe {
                    SetCapture(h);
                }
                self.slide(x, y);
                return;
            }
        }
    }
}

fn post(h: HWND, msg: u32) {
    // SAFETY: Private window messages carry no pointers.
    unsafe {
        PostMessageW(h, msg, 0, 0);
    }
}

// A popup menu runs a nested message loop while the panel is borrowed.
// Replay audio messages once the outer handler releases the panel, otherwise
// a swallowed notification would leave its pending bit set indefinitely.
thread_local! {
    static DEFERRED_RELEASE:std::cell::Cell<bool>=const{std::cell::Cell::new(false)};
static DEFERRED:std::cell::Cell<(bool,bool)>=const{std::cell::Cell::new((false,false))};
}
fn defer_audio(msg: u32) -> bool {
    let (levels, reload) = DEFERRED.get();
    match msg {
        events::LEVELS => DEFERRED.set((true, reload)),
        events::RELOAD => DEFERRED.set((levels, true)),
        _ => return false,
    }
    true
}
unsafe extern "system" fn procedure(h: HWND, msg: u32, w: usize, l: isize) -> isize {
    // SAFETY: Windows supplies the callback parameters. Nested messages never
    // receive another mutable reference to the panel.
    unsafe {
        if msg == WM_NCCALCSIZE {
            return 0;
        }
        if msg == WM_NCHITTEST {
            return shell::hit_test(h, l);
        }
        if msg == WM_DESTROY {
            PostQuitMessage(0);
            return 0;
        }
        if msg == WM_CLOSE {
            post(h, DISMISS);
            return 0;
        }
        if msg == WM_ACTIVATE && w & 0xffff == 0 && (l == 0 || GetWindow(l as HWND, GW_OWNER) != h)
        {
            post(h, DISMISS);
            return 0;
        }
        if msg == EXIT {
            shell::notify(h, windows_sys::Win32::UI::Shell::NIM_DELETE);
            DestroyWindow(h);
            return 0;
        }
        if msg == WM_ERASEBKGND {
            return 1;
        }
        let mut outer = false;
        let result = PANEL.with(|cell| {
            let Ok(mut p) = cell.try_borrow_mut() else {
                if msg == RELEASE {
                    DEFERRED_RELEASE.set(true);
                    return Some(0);
                }
                return defer_audio(msg).then_some(0);
            };
            outer = true;
            let x = (l as i16 as i32) * 96 / p.scale.max(96);
            let y = ((l >> 16) as i16 as i32) * 96 / p.scale.max(96);
            match msg {
                WM_GETMINMAXINFO => {
                    let limits = &mut *(l as *mut MINMAXINFO);
                    let dpi = GetDpiForWindow(h).max(96) as i32;
                    limits.ptMinTrackSize = POINT {
                        x: (WIDTH * dpi + 48) / 96,
                        y: (p.min_height() * dpi + 48) / 96,
                    };
                    return Some(0);
                }
                WM_DISPLAYCHANGE if !p.sizing && IsWindowVisible(h) != 0 => {
                    shell::position(h, &mut p)
                }
                WM_DPICHANGED if p.sizing => {
                    // Windows supplies the proposed rectangle for the new monitor.
                    let suggested = *(l as *const RECT);
                    p.scale = (w as u16 as i32).max(96);
                    SetWindowPos(
                        h,
                        null_mut(),
                        suggested.left,
                        suggested.top,
                        p.px(p.width()),
                        p.px(p.footer() + 46),
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
                WM_ENTERSIZEMOVE => {
                    rename::finish(h, &mut p, false);
                    p.sizing = true;
                }
                WM_SIZE if p.sizing && w != SIZE_MINIMIZED as usize => {
                    let dpi = p.scale.max(96);
                    let logical = |n: i32| (n * 96 + dpi / 2) / dpi;
                    p.prefs.size = Some((
                        logical(l as u16 as i32).max(WIDTH),
                        logical((l >> 16) as u16 as i32).max(p.min_height()),
                    ));
                    p.reflow();
                }
                WM_EXITSIZEMOVE => {
                    p.sizing = false;
                    shell::remember_position(h, &mut p);
                    shell::position(h, &mut p);
                    p.save();
                }
                WM_PAINT => {
                    paint::draw(h, &p);
                    return Some(0);
                }
                RELEASE => {
                    p.receive_release();
                    if IsWindowVisible(h) == 0 {
                        return Some(0);
                    }
                }
                OPEN | SETTINGS => {
                    p.check_release(h, false);
                    rename::finish(h, &mut p, false);
                    p.dark = p.prefs.dark.unwrap_or_else(paint::dark);
                    p.hover = None;
                    p.notice = None;
                    p.dragging = false;
                    p.pending = false;
                    if GetCapture() == h {
                        ReleaseCapture();
                    }
                    if msg == SETTINGS {
                        p.release_audio();
                        p.settings = Some(settings::Page::open());
                    } else {
                        if p.settings.take().is_none() {
                            p.hidden = false;
                            p.silent = false;
                        }
                        p.refresh(h);
                    }
                    shell::position(h, &mut p);
                    ShowWindow(h, SW_SHOWNORMAL);
                    SetForegroundWindow(h);
                }
                DISMISS => {
                    rename::finish(h, &mut p, false);
                    if !p.tray {
                        post(h, EXIT);
                        return Some(0);
                    }
                    p.dragging = false;
                    p.pending = false;
                    p.hover = None;
                    if GetCapture() == h {
                        ReleaseCapture();
                    }
                    ShowWindow(h, SW_HIDE);
                    p.settings = None;
                    p.release_audio();
                    return Some(0);
                }
                TRAY => match l as u32 {
                    WM_LBUTTONUP => post(h, OPEN),
                    WM_RBUTTONUP => shell::menu(h, &mut p),
                    _ => (),
                },
                events::RELOAD | events::LEVELS if p.watch.is_some() => {
                    if let Some(watch) = &p.watch {
                        watch.received(msg);
                    }
                    if msg == events::RELOAD {
                        p.refresh(h)
                    } else {
                        for i in 0..p.channels.len() {
                            let next = p.read_row(i);
                            if next != p.levels[i] {
                                p.levels[i] = next;
                                p.invalidate_row(h, i);
                            }
                        }
                        return Some(0);
                    }
                }
                WM_KEYDOWN if p.settings.is_some() => settings::key(h, &mut p, w as u16),
                WM_LBUTTONDOWN if p.settings.is_some() => {
                    if let Some(row) = settings::hit(&p, x, y) {
                        settings::activate(h, &mut p, row)
                    }
                }
                WM_MOUSEWHEEL | WM_RBUTTONUP if p.settings.is_some() => return Some(0),
                WM_KEYDOWN => p.key(h, w as u16),
                WM_LBUTTONDOWN if p.editor.is_some() => {
                    let right = p.width() - x;
                    if (34..73).contains(&y) && (12..=82).contains(&right) {
                        rename::finish(h, &mut p, right > 45);
                    }
                }
                WM_LBUTTONDOWN => p.click(h, x, y),
                WM_RBUTTONUP if p.editor.is_none() => rename::context(h, &mut p, x, y),
                WM_MOUSEWHEEL => p.scroll(if ((w >> 16) as i16) > 0 { -1 } else { 1 }),
                WM_SETTINGCHANGE | WM_THEMECHANGED => {
                    if p.tray {
                        shell::notify(h, windows_sys::Win32::UI::Shell::NIM_MODIFY);
                    }
                    if p.watch.is_none() && p.settings.is_none() {
                        return Some(0);
                    }
                    p.dark = p.prefs.dark.unwrap_or_else(paint::dark);
                }
                WM_MOUSEMOVE => {
                    let hover = p.highlight(x, y);
                    let old_error = p.error;
                    let moved = p.dragging && p.slide(x, y);
                    if hover == p.hover && old_error == p.error {
                        if moved {
                            p.invalidate_row(h, p.focus);
                        }
                        return Some(0);
                    }
                    p.hover = hover;
                }
                WM_LBUTTONUP | WM_CAPTURECHANGED => {
                    p.dragging = false;
                    if GetCapture() == h {
                        ReleaseCapture();
                    }
                    if p.pending {
                        p.pending = false;
                        p.refresh(h)
                    } else {
                        return Some(0);
                    }
                }
                id if id == shell::taskbar_message() => {
                    p.tray = shell::notify(h, NIM_ADD_ID);
                }
                _ => return None,
            }
            if matches!(msg, WM_LBUTTONDOWN | WM_KEYDOWN | WM_RBUTTONUP | TRAY) {
                shell::resize(h, &mut p);
            }
            InvalidateRect(h, null(), 0);
            Some(0)
        });
        if outer {
            if DEFERRED_RELEASE.take() {
                post(h, RELEASE);
            }
            let (levels, reload) = DEFERRED.take();
            if levels {
                post(h, events::LEVELS);
            }
            if reload {
                post(h, events::RELOAD);
            }
        }
        result.unwrap_or_else(|| DefWindowProcW(h, msg, w, l))
    }
}
use windows_sys::Win32::UI::Shell::NIM_ADD as NIM_ADD_ID;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_layouts_map_endpoints_and_clamp_dragging() {
        for vertical in [true, false] {
            let p = Panel {
                vertical,
                ..Default::default()
            };
            let t = p.track(1);
            assert_eq!(t.value(t.x, t.y + t.len), 0);
            assert_eq!(t.value(t.x + t.len, t.y), 100);
            assert_eq!(t.value(t.x + t.len / 2, t.y + t.len / 2), 50);
            assert_eq!(t.value(-500, 1000), 0);
        }
    }
    #[test]
    fn larger_panels_extend_tracks_and_fit_more_channels() {
        let mut p = Panel::default();
        p.prefs.size = Some((640, 708));
        assert_eq!(p.capacity(), 8);
        assert_eq!(p.track(8).y, 635);
        assert_eq!(p.track(1).len, 465);
        assert_eq!(p.mute_point(1).0, 578);
        p.vertical = true;
        assert_eq!(p.capacity(), 6);
        assert_eq!(p.track(6).len, 370);
        assert!(p.track(6).x < 640 - 36);
        assert_eq!(p.mute_point(1).1, 638);
    }
    #[test]
    fn native_resize_updates_layout_without_showing_the_window() {
        use windows_sys::{Win32::System::LibraryLoader::GetModuleHandleW, w};
        // SAFETY: Create a private, hidden test window on this test thread.
        // Destroy it before unregistering the class and never save preferences.
        unsafe {
            let class = w!("Voluminuss.ResizeTest");
            let instance = GetModuleHandleW(null());
            let wc = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                lpszClassName: class,
                ..Default::default()
            };
            assert_ne!(RegisterClassW(&wc), 0);
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                class,
                null(),
                WS_POPUP | WS_THICKFRAME,
                0,
                0,
                WIDTH,
                HEIGHT,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!h.is_null());
            PANEL.with(|state| state.borrow_mut().scale = 96);
            SendMessageW(h, WM_ENTERSIZEMOVE, 0, 0);
            assert_ne!(
                SetWindowPos(h, null_mut(), 0, 0, 640, 708, SWP_NOACTIVATE | SWP_NOZORDER),
                0
            );
            PANEL.with(|state| {
                let p = state.borrow();
                assert_eq!(p.prefs.size, Some((640, 708)));
                assert_eq!(p.capacity(), 8);
                assert!(p.track(8).contains(520, 635));
                assert_eq!(p.mute_point(8), (578, 635));
            });
            // Exercise the same placement path used after a drag and on reopen.
            PANEL.with(|state| {
                let mut p = state.borrow_mut();
                p.sizing = false;
                shell::remember_position(h, &mut p);
                let saved = p.prefs.position.expect("window position");
                SetWindowPos(
                    h,
                    null_mut(),
                    saved.0 + 25,
                    saved.1 + 25,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                );
                shell::position(h, &mut p);
                let mut r = RECT::default();
                assert_ne!(GetWindowRect(h, &mut r), 0);
                assert_eq!((r.left, r.top), saved);
            });
            DestroyWindow(h);
            UnregisterClassW(class, instance);
        }
    }
    #[test]
    fn nested_audio_dispatch_defers_both_kinds_without_borrowing_again() {
        PANEL.with(|state| {
            let _held = state.borrow_mut();
            // SAFETY: These internal messages carry no pointers and are deferred
            // before any HWND-dependent work while the panel is borrowed.
            unsafe {
                procedure(null_mut(), events::LEVELS, 0, 0);
                procedure(null_mut(), events::RELOAD, 0, 0);
                procedure(null_mut(), events::LEVELS, 0, 0);
            }
            assert_eq!(DEFERRED.take(), (true, true));
        });
    }
    #[test]
    fn dirty_regions_follow_scroll_orientation_and_dpi() {
        for vertical in [true, false] {
            let p = Panel {
                scale: 144,
                vertical,
                offset: 2,
                ..Default::default()
            };
            assert!(p.row_region(2).is_none());
            assert!(p.row_region(3 + p.capacity()).is_none());
            for (slot, index) in [(0, 0), (1, 3)] {
                let r = p.row_region(index).unwrap();
                let t = p.track(slot);
                let (mx, my) = p.mute_point(slot);
                assert!(r.left < p.px(mx) && r.right > p.px(mx));
                assert!(r.top < p.px(my) && r.bottom > p.px(my));
                assert!(r.left < p.px(t.x) && r.top < p.px(t.y));
                assert!(r.bottom < p.px(p.footer() + 46));
            }
        }
    }
    #[test]
    fn hover_only_changes_at_button_boundaries() {
        let p = Panel::default();
        for x in 58..315 {
            assert_eq!(p.highlight(x, 95), None)
        }
        assert_eq!(p.highlight(360, 17), Some((360, 17)));
        assert_eq!(p.highlight(365, 19), p.highlight(360, 17));
        assert_eq!(p.highlight(326, 17), Some((326, 17)));
    }
    #[test]
    fn translations_have_matching_keys() {
        let keys = |s: &'static str| {
            s.lines()
                .filter_map(|l| l.split_once('=').map(|p| p.0))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            keys(include_str!("../../locales/en.txt")),
            keys(include_str!("../../locales/fr.txt"))
        );
    }
}

#[test]
#[ignore = "requires an active Windows render endpoint and sessions"]
fn filtering_preserves_live_levels() -> windows::core::Result<()> {
    audio::with_audio(|| {
        let mut p = Panel::default();
        p.refresh(null_mut());
        assert!(p.channels.len() > 1);
        let id = prefs::key(&p.channels[1]);
        let before = p.levels[1];
        p.focus = 1;
        let selected = p.session_keys[1].clone();
        p.refresh(null_mut());
        assert_eq!(p.session_keys[p.focus], selected);
        let sessions = p.session_keys.clone();
        p.prefs.grouped = true;
        p.refresh(null_mut());
        assert_eq!(p.channels.len() + p.siblings.len(), sessions.len());
        assert!(
            p.session_keys[1..]
                .iter()
                .all(|id| id.starts_with("group:"))
        );
        assert_eq!(p.session_keys[0], sessions[0]);
        p.prefs.grouped = false;
        p.refresh(null_mut());
        assert_eq!(p.session_keys, sessions);
        p.prefs.toggle(id.clone());
        p.refresh(null_mut());
        assert!(p.channels.iter().skip(1).all(|ch| prefs::key(ch) != id));
        p.tab(null_mut(), true);
        assert!(p.channels.len() > 1);
        assert!(p.channels.iter().skip(1).all(|ch| prefs::key(ch) == id));
        assert_eq!(p.levels[1], before);
        p.prefs.toggle(id);
        p.tab(null_mut(), false);
        assert_eq!(p.count, 0);
        Ok(())
    })
}

#[test]
#[ignore = "requires an active Windows render endpoint and sessions"]
fn live_alias_migration_keeps_a_single_copy_and_independent_rows() -> windows::core::Result<()> {
    audio::with_audio(|| {
        let mut p = Panel::default();
        p.refresh(null_mut());
        assert!(p.channels.len() > 1);
        let app = prefs::key(&p.channels[1]);
        p.prefs.rename(app.clone(), "Legacy");
        let (keys, changed) = p.prefs.session_keys(&p.channels);
        assert!(changed);
        assert!(!p.prefs.aliases.contains_key(&app));
        assert_eq!(
            keys.iter().collect::<std::collections::BTreeSet<_>>().len(),
            keys.len()
        );
        p.session_keys = keys;
        assert_eq!(rename::label(&p, 1), "Legacy");
        for i in 2..p.channels.len() {
            let name = format!("Test {i}");
            p.prefs.rename(p.session_keys[i].clone(), &name);
            assert_eq!(rename::label(&p, i), name);
            assert_eq!(rename::label(&p, 1), "Legacy");
        }
        Ok(())
    })
}

#[test]
#[ignore = "requires a desktop and a render endpoint"]
fn silent_tab_is_read_only_and_returns_to_the_mixer() -> windows::core::Result<()> {
    audio::with_audio(|| {
        let mut p = Panel::default();
        p.refresh(null_mut());
        assert!(!p.channels.is_empty());
        p.key(null_mut(), 0x54);
        assert!(p.hidden);
        p.key(null_mut(), 0x54);
        assert!(p.silent && !p.hidden);
        assert!(p.channels.iter().skip(1).all(audio::Channel::is_silent));
        assert!(p.levels.iter().skip(1).all(Option::is_none));
        p.key(null_mut(), 0x54);
        assert!(!p.silent && !p.hidden);
        assert!(p.channels.iter().all(|ch| !ch.is_silent()));
        Ok(())
    })
}
