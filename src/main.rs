#![windows_subsystem = "windows"]
mod app;
mod audio;
mod command;
mod events;
mod ui;

mod updates;
fn main() -> windows::core::Result<()> {
    audio::with_audio(|| {
        if matches!(
            std::env::args().nth(1).as_deref(),
            Some("--probe" | "--interactive")
        ) {
            use windows_sys::Win32::System::Console::*;
            // SAFETY: Attach only to the caller's console for explicit diagnostics.
            unsafe {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
            app::probe()
        } else {
            ui::run()
        }
    })
}
