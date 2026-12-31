use super::*;
use crate::updates::{self, Failure, Outcome, VERSION};
use std::sync::mpsc::{self, Receiver};
use windows_sys::{
    Win32::{System::Time::FileTimeToSystemTime, UI::Shell::ShellExecuteW},
    w,
};

#[derive(Default)]
pub(super) struct Checks {
    pub tag: Option<String>,
    waiting: Option<Receiver<Outcome>>,
    manual: bool,
    status: Option<&'static str>,
}
impl Checks {
    fn status(&self) -> &'static str {
        if self.waiting.is_some() {
            tr("checking")
        } else {
            tr(self.status.unwrap_or("updates"))
        }
    }
    pub fn caption(&self) -> String {
        if let Some(tag) = &self.tag {
            format!("{} · v{} → {}", tr("available"), VERSION, tag)
        } else if self.status.is_none() && self.waiting.is_none() {
            self.status().into()
        } else {
            format!("{} · {}", tr("updates"), self.status())
        }
    }
}
fn last_success(seconds: Option<u64>) -> String {
    let Some(t) = seconds
        .and_then(|s| s.checked_add(11644473600))
        .and_then(|s| s.checked_mul(10000000))
    else {
        return tr("never").into();
    };
    let file = FILETIME {
        dwLowDateTime: t as u32,
        dwHighDateTime: (t >> 32) as u32,
    };
    let mut d = SYSTEMTIME::default();
    // SAFETY: Both structures remain valid during conversion.
    if unsafe { FileTimeToSystemTime(&file, &mut d) } == 0 {
        return tr("never").into();
    }
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02} UTC",
        d.wYear, d.wMonth, d.wDay, d.wHour, d.wMinute
    )
}
impl Panel {
    pub(super) fn check_release(&mut self, h: HWND, manual: bool) {
        let checks = &mut self.releases;
        if checks.waiting.is_some() {
            checks.manual |= manual;
            return;
        }
        let now = updates::now();
        if !manual && !self.prefs.updates.due(now) {
            return;
        }
        self.prefs.updates.last_attempt = Some(now);
        if self.prefs.save().is_err() && !manual {
            checks.status = Some("save");
            return;
        }
        let (tx, rx) = mpsc::channel();
        let hwnd = h as usize;
        if std::thread::Builder::new()
            .spawn(move || {
                if tx.send(updates::check()).is_ok() {
                    post(hwnd as HWND, RELEASE);
                }
            })
            .is_err()
        {
            checks.status = Some("unavailable");
            return;
        }
        checks.waiting = Some(rx);
        checks.manual = manual;
    }
    pub(super) fn receive_release(&mut self) {
        let checks = &mut self.releases;
        let Some(rx) = checks.waiting.as_ref() else {
            return;
        };
        let Ok(outcome) = rx.try_recv() else { return };
        checks.waiting = None;
        checks.status = Some(match outcome {
            Ok(tag) => {
                self.prefs.updates.last_success = Some(updates::now());
                checks.tag = tag.filter(|t| self.prefs.updates.show(t, checks.manual));
                if self.prefs.save().is_err() {
                    "save"
                } else if checks.tag.is_some() {
                    "available"
                } else {
                    "noUpdate"
                }
            }
            Err(Failure::MissingCli) => "missingCli",
            Err(Failure::Invalid) => "invalidUpdate",
            Err(Failure::Unavailable) => {
                if cfg!(feature = "public-releases") {
                    "offlineUpdate"
                } else {
                    "privateUpdate"
                }
            }
        });
    }
    pub(super) fn release_menu(&mut self, h: HWND) {
        let checks = &self.releases;
        // SAFETY: This UI thread owns the popup. AppendMenuW copies its labels.
        let cmd = unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }
            let item = |id, label: &str, flags| {
                AppendMenuW(menu, flags, id, wide(label).as_ptr());
            };
            item(0, &format!("Voluminuss v{VERSION}"), MF_GRAYED);
            item(
                0,
                &format!(
                    "{} · {}",
                    tr("lastCheck"),
                    last_success(self.prefs.updates.last_success)
                ),
                MF_GRAYED,
            );
            if checks.status.is_some() || checks.waiting.is_some() {
                item(0, checks.status(), MF_GRAYED);
            }
            item(0, "", MF_SEPARATOR);
            item(
                1,
                tr("autoCheck"),
                if self.prefs.updates.disabled {
                    MF_STRING
                } else {
                    MF_CHECKED
                },
            );
            item(
                2,
                tr("checkNow"),
                if checks.waiting.is_some() {
                    MF_GRAYED
                } else {
                    MF_STRING
                },
            );
            if let Some(tag) = &checks.tag {
                item(0, "", MF_SEPARATOR);
                item(3, &format!("{} {tag}", tr("update")), MF_STRING);
                item(0, tr("manualInstall"), MF_GRAYED);
                item(4, tr("later"), MF_STRING);
                item(5, tr("ignore"), MF_STRING);
            }
            item(0, "", MF_SEPARATOR);
            item(6, tr("versions"), MF_STRING);
            let mut pt = POINT {
                x: self.px(self.width() - 22),
                y: self.px(if self.settings.is_some() {
                    440
                } else {
                    self.footer() + 22
                }),
            };
            ClientToScreen(h, &mut pt);
            let selected = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                h,
                null(),
            );
            DestroyMenu(menu);
            selected
        };
        match cmd {
            1 => {
                self.prefs.updates.disabled = !self.prefs.updates.disabled;
                self.save();
                self.check_release(h, false);
            }
            2 => self.check_release(h, true),
            3 | 6 => {
                let mut url = updates::RELEASES.to_string();
                if cmd == 3
                    && let Some(tag) = &checks.tag
                {
                    url.push_str("/tag/");
                    url.push_str(tag);
                }
                // SAFETY: Only a validated numeric stable tag can extend the fixed GitHub URL.
                if unsafe {
                    ShellExecuteW(
                        h,
                        w!("open"),
                        wide(&url).as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    )
                } as isize
                    <= 32
                {
                    self.notice = Some("linkFail");
                }
            }
            4 => {
                self.releases.tag = None;
                self.releases.status = None;
            }
            5 => {
                self.releases.status = None;
                self.prefs.updates.ignored = self.releases.tag.take();
                self.save();
            }
            _ => (),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_check_keeps_last_success_and_coalesces_manual_requests() {
        let mut p = Panel::default();
        let (tx, rx) = mpsc::channel();
        p.releases.waiting = Some(rx);
        p.prefs.updates.last_success = Some(123);
        p.check_release(null_mut(), true);
        assert!(p.releases.manual);
        tx.send(Err(Failure::Invalid)).unwrap();
        p.receive_release();
        assert_eq!(p.prefs.updates.last_success, Some(123));
        assert_eq!(p.releases.status, Some("invalidUpdate"));
        assert!(p.releases.waiting.is_none());
        assert_eq!(last_success(Some(0)), "1970-01-01 00:00 UTC");
    }
}
