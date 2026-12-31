# Build, diagnostics and verification

[Technical guide](README.md) · [Performance](performance.md)

## Toolchain and dependencies

Use a Windows 11 x64 desktop with stable Rust for MSVC, Visual Studio C++ Build Tools, a Windows SDK, rustfmt and Clippy. Run commands from the repository root. Commit [Cargo.lock](../Cargo.lock) with dependency changes.

| Direct dependency | Reason |
| --- | --- |
| `windows` | Typed Core Audio interfaces, COM allocation and property-store access |
| `windows-core` | COM callback implementations and the isolated output policy binding |
| `windows-sys` | Low-level Win32, GDI, tray, input, DPI and console functions |

Keep the feature list in [Cargo.toml](../Cargo.toml) narrow. Measure release size and idle overhead whenever a dependency changes.

## Checks

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

The normal suite covers command parsing, geometry, layout, alias matching, translations, native editing, event bursts and pointer highlights. Windows tests can create invisible windows.

On an interactive desktop with an active output and at least one stable session, also run the opt-in read-only suite.

```powershell
cargo test --workspace --locked -- --ignored
cargo run --release --locked -- --probe
```

[The integration test](../tests/probe.rs) runs the executable and checks the master reading and diagnostic stream. Additional live tests filter real channels and migrate sample aliases in memory. An unavailable audio service or changing session list can invalidate a live test. Record those conditions before retrying.

## Console diagnostics

[app.rs](../src/app.rs) lists active outputs and the selected endpoint's channels. `--probe` reads once. `--interactive` keeps the same interfaces and accepts [commands](../src/command.rs) on standard input. Restart it after a topology change.

| Input | Effect |
| --- | --- |
| `read` | Re-read the snapshot |
| `2 mute` or `2 unmute` | Change channel 2's mute flag |
| `2 10` | Set channel 2 to 10 percent |
| `quit` | End the session |

Writes affect Windows immediately and survive process exit. For manual checks use a disposable playback session at a safe level, record the initial state and restore it afterwards. Index 0 is the master.

## Manual release checks

- Reopen via the tray, start a second instance and verify Quit removes the icon.
- Check external volume changes, partial device-switch failures and hot-plug behavior.
- Rename two sessions of one executable, hide and restore them, then restart.
- Check both layouts, both languages, keyboard navigation and multiple DPI settings.
- Repeat the [resource protocol](performance.md). Record the commit and any missing scenarios. Installer, upgrade and release validation are pending implementation.
