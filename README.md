# Voluminuss

A Windows 11 volume mixer in early development. The current console prototype uses windows-rs to access Core Audio directly.

## Run

Use stable Rust for x64 MSVC, Visual Studio C++ Build Tools and a Windows SDK.

```powershell
cargo run --release --locked
cargo run --release --locked -- --interactive
```

The first command lists active outputs and reads the default multimedia endpoint (index 0) and its sessions. Restart to refresh the list.

Interactive mode changes Windows audio. Enter an index followed by a percentage from 0 to 100, `mute` or `unmute`. For example, `2 mute` silences session 2. Use `read` to check levels and `quit` to exit. Changes persist after exit.

## Verify

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

Run `cargo test --locked --test probe -- --ignored` on a Windows desktop with an active output to check read-only audio access.
