# Voluminuss

Native Windows 11 x64 mixer. Build with stable Rust, Visual Studio C++ Build Tools and a Windows SDK.

```powershell
cargo run --release --locked
```

Open the panel from the notification area. Click outside or press Escape to dismiss it. Right-click the tray icon for language, layout, refresh and quit.

- Select the output at the top. Switching uses the undocumented IPolicyConfig interface for console and multimedia roles, then reads each default back. Communications routing is left alone. Check Windows settings after a partial failure.
- Right-click an output or application and choose Rename, or press F2 on the focused channel. Enter saves and Escape cancels. Clear the name to restore the original. The output picker also offers renaming without switching devices. Aliases are local to Voluminuss. Each session can have its own name. An existing shared name moves to the first matching session. Voluminuss matches live instance IDs first, then logical session IDs. If Windows recreates indistinguishable sessions, names may follow enumeration order.
- Drag the output heading to move the panel. Its top-left position is restored on reopen and after restart, within the nearest available monitor's work area.
- Drag an edge or corner to resize the mixer. The square button or F11 switches between expanded and compact views. Your chosen dimensions are saved locally. More height adds rows and more width adds columns in vertical mode.
- Drag a slider or click its speaker to mute. The eye moves all sessions from the same executable into Hidden. Adjust or restore them there. Sessions keep independent gain and mute controls.
- Use the top-right button to switch layouts. Scroll with the wheel or chevrons. The panel follows the Windows app theme.
- Tab and Shift+Tab select a channel. Arrows adjust volume, Space toggles mute, H hides or restores, T switches tabs, V changes layout, O lists outputs and F5 refreshes.
- Position, dimensions, layout, language and hidden application paths are stored in `%LOCALAPPDATA%\Voluminuss\panel.txt`. Unidentified sessions may only be recognized during their process lifetime.

Core Audio notifications are registered while open. Closing the panel releases the subscriptions, audio handles and extracted icons. The windows crate provides typed audio APIs, windows-core implements COM callbacks and windows-sys provides direct GDI and shell bindings without a web runtime.

## Verification

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

On an interactive Windows desktop with an active output and at least one stable session, run `cargo test --workspace --locked -- --ignored` for the live read-only checks. Use `cargo run --release --locked -- --probe` for diagnostics. The optional `--interactive` console accepts real changes such as `2 mute`, `2 10`, `read` and `quit`.
