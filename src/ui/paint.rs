use super::*;
use windows_sys::{
    Win32::{System::Registry::*, UI::Shell::ExtractIconExW},
    w,
};

pub struct Icon(HICON);
impl Icon {
    pub fn load(path: &str) -> Self {
        let mut icon = null_mut();
        if !path.is_empty() && !path.starts_with(r"\\") {
            // SAFETY: Request one owned icon from a local process image.
            unsafe {
                ExtractIconExW(wide(path).as_ptr(), 0, &mut icon, null_mut(), 1);
            }
        }
        Self(icon)
    }
}
impl Drop for Icon {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: ExtractIconEx transfers ownership to this wrapper.
            unsafe {
                DestroyIcon(self.0);
            }
        }
    }
}

pub(super) fn dark() -> bool {
    dark_theme(w!("AppsUseLightTheme"))
}
pub(super) fn system_dark() -> bool {
    dark_theme(w!("SystemUsesLightTheme"))
}
fn dark_theme(value: *const u16) -> bool {
    let mut light = 1u32;
    // SAFETY: The destination holds one DWORD. Default to light on failure.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            value,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut light as *mut u32).cast(),
            &mut 4,
        );
    }
    light == 0
}

pub(super) fn draw(h: HWND, p: &Panel) {
    // SAFETY: Only called for WM_PAINT. Keep the memory bitmap selected until
    // the final blit, then restore each original GDI object before deletion.
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let dst = BeginPaint(h, &mut ps);
        let area = ps.rcPaint;
        let width = area.right - area.left;
        let height = area.bottom - area.top;
        if width <= 0 || height <= 0 {
            EndPaint(h, &ps);
            return;
        }
        let dc = CreateCompatibleDC(dst);
        let bitmap = CreateCompatibleBitmap(dst, width, height);
        if dc.is_null() || bitmap.is_null() {
            if !dc.is_null() {
                DeleteDC(dc);
            }
            if !bitmap.is_null() {
                DeleteObject(bitmap);
            }
            // BeginPaint has already clipped this DC to the damaged region.
            if !dst.is_null() {
                render(dst, p, &area);
            }
            EndPaint(h, &ps);
            return;
        }
        let old = SelectObject(dc, bitmap);
        SetViewportOrgEx(dc, -area.left, -area.top, null_mut());
        render(dc, p, &area);
        SetViewportOrgEx(dc, 0, 0, null_mut());
        BitBlt(dst, area.left, area.top, width, height, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        EndPaint(h, &ps);
    }
}

fn render(dc: HDC, p: &Panel, area: &RECT) {
    // SAFETY: The caller supplies a valid paint or compatible memory DC.
    unsafe {
        let (bg, fg, sub, line, card, accent, rail) = if p.dark {
            (
                0x222222, 0xffffff, 0xcccccc, 0x414141, 0x303030, 0xc4e45e, 0x858585,
            )
        } else {
            (
                0xfafafa, 0x1b1b1b, 0x555555, 0xe5e5e5, 0xffffff, 0x725700, 0xa5a5a5,
            )
        };
        let px = |v| p.px(v);
        let rect = |x, y, w, h| RECT {
            left: px(x),
            top: px(y),
            right: px(x + w),
            bottom: px(y + h),
        };
        let fill = |x, y, w, h, c| {
            let brush = CreateSolidBrush(c);
            FillRect(dc, &rect(x, y, w, h), brush);
            DeleteObject(brush);
        };
        let circle = |x, y, r, c| {
            let brush = CreateSolidBrush(c);
            let before = SelectObject(dc, brush);
            let pen = SelectObject(dc, GetStockObject(NULL_PEN));
            Ellipse(dc, px(x - r), px(y - r), px(x + r) + 1, px(y + r) + 1);
            SelectObject(dc, pen);
            SelectObject(dc, before);
            DeleteObject(brush);
        };
        let font = |size, bold, symbol| {
            CreateFontW(
                -px(size),
                0,
                0,
                0,
                if bold { 600 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                if symbol {
                    w!("Segoe Fluent Icons")
                } else {
                    w!("Segoe UI")
                },
            )
        };
        let fonts = [
            font(13, false, false),
            font(14, true, false),
            font(16, false, true),
            font(12, false, false),
            font(20, false, true),
        ];
        SetBkMode(dc, TRANSPARENT as _);
        let text = |x, y, width, height, s: &str, f: usize, c, align| {
            let prev = SelectObject(dc, fonts[f]);
            SetTextColor(dc, c);
            // UTF-8 byte length bounds the UTF-16 unit count.
            let mut local = [0u16; 128];
            let long;
            let units = if s.len() <= local.len() {
                let mut len = 0;
                for unit in s.encode_utf16() {
                    local[len] = unit;
                    len += 1;
                }
                &local[..len]
            } else {
                long = s.encode_utf16().collect::<Vec<_>>();
                &long[..]
            };
            DrawTextW(
                dc,
                units.as_ptr(),
                units.len() as i32,
                &mut rect(x, y, width, height),
                DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX | align,
            );
            SelectObject(dc, prev);
        };
        let button = |x: i32, y: i32, s: &str, c| {
            if p.hover
                .is_some_and(|(a, b)| (a - x).abs() <= 15 && (b - y).abs() <= 15)
            {
                circle(x, y, 15, line)
            }
            text(x - 14, y - 14, 28, 28, s, 2, c, DT_CENTER);
        };
        let extra = p.width() - WIDTH;
        fill(0, 0, p.width() + 1, p.footer() + 47, bg);
        if let Some(page) = &p.settings {
            let w = p.width();
            let active = |i: usize| p.hover.map(|(_, id)| id as usize).or(page.focus) == Some(i);
            text(
                18,
                0,
                w - 70,
                38,
                tr(p.notice.unwrap_or("preferences")),
                1,
                fg,
                DT_LEFT,
            );
            button(
                w - 28,
                19,
                "\u{e72b}",
                if active(settings::BACK) { accent } else { fg },
            );
            for (title, top) in [
                ("general", 32),
                ("appearance", 132),
                ("audio", 268),
                ("about", 362),
            ] {
                text(20, top, w - 40, 24, tr(title), 3, accent, DT_LEFT);
                if title == "about" {
                    text(
                        20,
                        top,
                        w - 40,
                        24,
                        concat!("Voluminuss  ", env!("CARGO_PKG_VERSION")),
                        3,
                        sub,
                        DT_RIGHT,
                    );
                }
            }
            for (i, &(key, y)) in settings::ROWS.iter().enumerate() {
                fill(14, y - 17, w - 28, 34, if active(i) { line } else { card });
                if page.focus == Some(i) {
                    fill(14, y - 11, 3, 22, accent);
                }
                if i == 8 {
                    let caption = p.releases.caption();
                    text(
                        26,
                        y - 15,
                        w - 82,
                        30,
                        &caption,
                        0,
                        if p.releases.tag.is_some() { accent } else { fg },
                        DT_LEFT,
                    );
                } else {
                    text(26, y - 15, w - 146, 30, tr(key), 0, fg, DT_LEFT);
                }
                match i {
                    1 | 4 | 6 => {
                        let enabled = match i {
                            1 => match page.startup {
                                settings::Startup::Enabled => Some(true),
                                settings::Startup::Disabled => Some(false),
                                _ => None,
                            },
                            4 => Some(!p.prefs.hide_levels),
                            _ => Some(p.prefs.grouped),
                        };
                        if let Some(on) = enabled {
                            let c = if on { accent } else { rail };
                            circle(w - 54, y, 9, c);
                            circle(w - 36, y, 9, c);
                            fill(w - 54, y - 9, 18, 19, c);
                            circle(
                                if on { w - 36 } else { w - 54 },
                                y,
                                6,
                                if on { bg } else { card },
                            );
                        } else {
                            text(
                                w - 130,
                                y - 15,
                                104,
                                30,
                                tr(if matches!(page.startup, settings::Startup::Other(_)) {
                                    "otherCopy"
                                } else {
                                    "unavailable"
                                }),
                                3,
                                sub,
                                DT_RIGHT,
                            );
                        }
                    }
                    7 | 8 => text(w - 50, y - 14, 24, 28, "\u{e8a7}", 2, accent, DT_CENTER),
                    _ => {
                        text(
                            w - 144,
                            y - 15,
                            94,
                            30,
                            settings::value(p, i),
                            0,
                            accent,
                            DT_RIGHT,
                        );
                        text(w - 48, y - 14, 24, 28, "\u{e70d}", 2, sub, DT_CENTER);
                    }
                }
            }
            for f in fonts {
                DeleteObject(f);
            }
            return;
        }
        if area.top < px(74) {
            button(
                326 + extra,
                17,
                if p.prefs.size.is_some() {
                    "\u{e923}"
                } else {
                    "\u{e922}"
                },
                fg,
            );
            if let Some(ed) = &p.editor {
                text(
                    16,
                    3,
                    285 + extra,
                    30,
                    &format!("{} · {}", tr("rename"), ed.original),
                    3,
                    sub,
                    0,
                );
            } else {
                text(16, 3, 285 + extra, 30, tr("output"), 3, sub, 0);
            }
            if p.vertical {
                button(360 + extra, 17, "\u{e8fd}", fg);
            } else {
                if p.hover.is_some_and(|(x, y)| x > 342 + extra && y < 32) {
                    circle(360 + extra, 17, 15, line)
                }
                for (x, y) in [(354, 15), (360, 20), (366, 13)] {
                    fill(x + extra, 10, 1, 15, fg);
                    circle(x + extra, y, 2, fg);
                }
            }
            if p.editor.is_some() {
                button(326 + extra, 53, "\u{e73e}", accent);
                button(360 + extra, 53, "\u{e711}", fg);
            } else {
                fill(15, 34, 356 + extra, 38, line);
                fill(16, 35, 354 + extra, 36, card);
                text(20, 34, 30, 38, "\u{e7f5}", 2, fg, DT_CENTER);
                let label = p
                    .channels
                    .first()
                    .map_or(tr("offline"), |_| rename::label(p, 0));
                text(54, 34, 279 + extra, 38, label, 0, fg, 0);
                text(336 + extra, 34, 32, 38, "\u{e70d}", 2, fg, DT_CENTER);
            }
        }
        if area.bottom > px(118) && area.top < px(if p.channels.len() <= 1 { 226 } else { 160 }) {
            fill(16, 119, 354 + extra, 1, line);
            let active = if p.silent {
                202
            } else if p.hidden {
                112
            } else {
                16
            };
            for (x, w, label) in [
                (16, 92, tr("apps").to_owned()),
                (112, 86, format!("{} ({})", tr("hidden"), p.count)),
                (202, 70, tr("silent").to_owned()),
            ] {
                text(
                    x,
                    123,
                    w,
                    32,
                    &label,
                    0,
                    if x == active { fg } else { sub },
                    0,
                );
            }
            fill(active, 155, 32, 3, accent);
            if p.max_offset() > 0 {
                text(
                    272 + extra,
                    125,
                    37,
                    28,
                    &format!("{}/{}", p.offset + 1, p.channels.len() - 1),
                    3,
                    sub,
                    DT_CENTER,
                );
                button(
                    326 + extra,
                    140,
                    "\u{e70e}",
                    if p.offset > 0 { fg } else { rail },
                );
                button(
                    360 + extra,
                    140,
                    "\u{e70d}",
                    if p.offset < p.max_offset() { fg } else { rail },
                );
            }
            if p.channels.len() <= 1 {
                text(
                    10,
                    166,
                    366 + extra,
                    56,
                    tr(if p.silent {
                        "noSilent"
                    } else if p.hidden {
                        "none"
                    } else {
                        "empty"
                    }),
                    0,
                    sub,
                    DT_CENTER,
                );
            }
        }
        for slot in 0..=p.capacity() {
            let index = p.index(slot);
            if index >= p.channels.len() {
                break;
            }
            let t = p.track(slot);
            let (x, y) = (t.x, t.y);
            if t.vertical {
                if area.right <= px(x - 45) || area.left >= px(x + 45) || area.bottom <= px(158) {
                    continue;
                }
            } else if area.bottom <= px(y - 35) || area.top >= px(y + 18) {
                continue;
            }
            let (mx, my) = p.mute_point(slot);
            if slot > 0 {
                let name = rename::label(p, index);
                let (ix, iy) = if t.vertical { (x, 174) } else { (31, y - 8) };
                let icon = p.icons[index]
                    .get_or_init(|| Icon::load(&p.channels[index].path))
                    .0;
                if icon.is_null() {
                    text(ix - 14, iy - 14, 28, 28, "\u{e770}", 4, accent, DT_CENTER)
                } else {
                    DrawIconEx(
                        dc,
                        px(ix - 12),
                        px(iy - 12),
                        icon,
                        px(24),
                        px(24),
                        0,
                        null_mut(),
                        DI_NORMAL,
                    );
                }
                if t.vertical {
                    text(x - 43, 186, 86, 18, name, 3, fg, DT_CENTER);
                } else {
                    text(x, y - 34, 291 + extra, 22, name, 0, fg, 0);
                }
                if p.channels[index].is_silent() {
                    if t.vertical {
                        text(x - 43, 210, 86, 26, tr("waiting"), 3, sub, DT_CENTER);
                    } else {
                        text(
                            x,
                            y - 14,
                            p.width() - x - 20,
                            28,
                            tr("noSession"),
                            3,
                            sub,
                            0,
                        );
                    }
                    continue;
                }
                button(
                    mx + 34,
                    my,
                    if p.hidden { "\u{e7b3}" } else { "\u{ed1a}" },
                    sub,
                );
            }
            let Some((level, muted)) = p.levels[index] else {
                button(mx, my, "\u{e7ba}", sub);
                continue;
            };
            let color = if muted { rail } else { accent };
            let d = t.len * i32::from(level) / 100;
            let (knob_x, knob_y) = if t.vertical {
                fill(x - 2, y, 4, t.len, rail);
                fill(x - 2, y + t.len - d, 4, d, color);
                if !p.prefs.hide_levels {
                    text(
                        x - 34,
                        p.footer() - 66,
                        68,
                        24,
                        &format!("{level}%"),
                        0,
                        fg,
                        DT_CENTER,
                    );
                }
                (x, y + t.len - d)
            } else {
                fill(x, y - 2, t.len, 4, rail);
                fill(x, y - 2, d, 4, color);
                let right = if slot == 0 { 370 } else { 316 };
                if !p.prefs.hide_levels {
                    text(
                        right + extra - 38,
                        y - 14,
                        38,
                        28,
                        &format!("{level}%"),
                        0,
                        fg,
                        DT_CENTER,
                    );
                }
                (x + d, y)
            };
            circle(
                knob_x,
                knob_y,
                10,
                if p.focus == index { accent } else { line },
            );
            circle(knob_x, knob_y, 9, card);
            circle(knob_x, knob_y, 6, color);
            button(
                mx,
                my,
                if muted { "\u{e74f}" } else { "\u{e767}" },
                if muted { sub } else { fg },
            );
        }
        if area.bottom >= px(p.footer()) {
            fill(0, p.footer(), p.width(), 1, line);
            if let Some(tag) = &p.releases.tag
                && p.notice.is_none()
                && !p.error
            {
                text(
                    16,
                    p.footer() + 1,
                    p.width() - 72,
                    43,
                    &format!(
                        "{} · v{} → {}",
                        tr("available"),
                        env!("CARGO_PKG_VERSION"),
                        tag
                    ),
                    1,
                    accent,
                    DT_LEFT,
                );
            } else {
                text(16, p.footer() + 1, 24, 43, "\u{e8a7}", 2, sub, 0);
                text(
                    42,
                    p.footer() + 1,
                    285 + extra,
                    43,
                    tr(p.notice
                        .unwrap_or(if p.error { "error" } else { "settings" })),
                    0,
                    fg,
                    0,
                );
            }
            button(360 + extra, p.footer() + 22, "\u{e713}", fg);
        }
        for f in fonts {
            DeleteObject(f);
        }
    }
}
#[cfg(test)]
fn snapshot(p: &Panel, area: RECT) -> Vec<u32> {
    let width = area.right - area.left;
    let height = area.bottom - area.top;
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    let mut bits = null_mut();
    // SAFETY: Own the DC and top-down 32-bit bitmap. Flush GDI before copying
    // exactly width * height pixels and deselect the bitmap before deleting it.
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bits.is_null());
        let old = SelectObject(dc, bitmap);
        SetViewportOrgEx(dc, -area.left, -area.top, null_mut());
        render(dc, p, &area);
        GdiFlush();
        let pixels =
            std::slice::from_raw_parts(bits.cast::<u32>(), (width * height) as usize).to_vec();
        SelectObject(dc, old);
        DeleteObject(bitmap);
        DeleteDC(dc);
        pixels
    }
}

#[test]
#[ignore = "requires an active Windows render endpoint with audio sessions"]
fn partial_paints_match_full_frames() -> windows::core::Result<()> {
    audio::with_audio(|| {
        let mut p = Panel::default();
        p.refresh(null_mut());
        assert!(p.channels.len() > 1);
        for vertical in [false, true] {
            p.vertical = vertical;
            for scale in [96, 120, 144, 192] {
                p.scale = scale;
                let frame = RECT {
                    left: 0,
                    top: 0,
                    right: p.px(p.width()),
                    bottom: p.px(p.footer() + 46),
                };
                for index in [0, 1] {
                    p.levels[index] = Some((0, false));
                    let mut before = snapshot(&p, frame);
                    p.levels[index] = Some((100, true));
                    let region = p.row_region(index).unwrap();
                    let patch = snapshot(&p, region);
                    let stride = (region.right - region.left) as usize;
                    for (row, src) in patch.chunks_exact(stride).enumerate() {
                        let start = (region.top as usize + row) * frame.right as usize
                            + region.left as usize;
                        before[start..start + stride].copy_from_slice(src);
                    }
                    let after = snapshot(&p, frame);
                    let mismatch = before.iter().zip(after).position(|(a, b)| *a != b);
                    assert!(
                        mismatch.is_none(),
                        "layout={vertical}, dpi={scale}, row={index}, pixel={mismatch:?}"
                    );
                }
            }
        }
        Ok(())
    })
}
#[test]
#[ignore = "requires an active Windows render endpoint"]
fn repeated_snapshots_release_audio_and_icons() -> windows::core::Result<()> {
    audio::with_audio(|| {
        let mut p = Panel {
            scale: 96,
            ..Default::default()
        };
        for cycle in 0..100 {
            p.vertical = cycle % 2 == 1;
            p.prefs.grouped = cycle % 4 >= 2;
            p.refresh(null_mut());
            assert!(!p.channels.is_empty());
            let frame = RECT {
                left: 0,
                top: 0,
                right: p.width(),
                bottom: p.footer() + 46,
            };
            let _ = snapshot(&p, frame);
            p.release_audio();
            assert!(p.watch.is_none());
            assert_eq!(
                p.icons.capacity()
                    + p.channels.capacity()
                    + p.levels.capacity()
                    + p.siblings.capacity()
                    + p.session_keys.capacity(),
                0
            );
        }
        Ok(())
    })
}
