# Windows installer

Use Windows x64, PowerShell, the Rust release toolchain and Inno Setup 6 with French language support. Run from the repository root.

```powershell
.\scripts\package.ps1
```

Pass `-Compiler` with the full ISCC.exe path for a custom installation. The script reads the stable Cargo version, builds with the lockfile and writes the installer and SHA-256 checksum under `target/dist`. The portable executable stays under `target/release`. Builds are unsigned. The checksum verifies file integrity only.

## Lifecycle

The installer uses a stable per-user AppId and a Start menu shortcut. The default directory is `%LOCALAPPDATA%\Programs\Voluminuss`. Only a fresh installation with a free Run value offers startup registration. It uses the same quoted path and `--tray` command as [settings](preferences.md). Upgrades leave the Run entry untouched. Uninstall removes only the matching command. Silent uninstall keeps preferences. Interactive removal offers to delete only panel.txt and panel.tmp, which portable and installed copies share.

The mixer window class and exit message must match shell.rs and mod.rs. Before replacing or removing a running executable, setup checks the process image path, requests a normal exit and waits up to five seconds. It never force-kills a process.

## Verification

Quit Voluminuss first for full coverage. Pass `-SkipLaunch` to test setup without launching a second mixer. Run these commands in a disposable Windows user session. The test installer uses a distinct AppId, Run value, shortcut and directory. The mixer itself still uses the normal preferences path.

```powershell
.\scripts\package.ps1 -SmokeTest
.\scripts\test-installer.ps1 -Version 1.0.0
```

Use the version in Cargo.toml. The test checks the default startup command, a path with spaces, a running tray instance, reinstall with startup enabled and disabled, and silent removal. Do not distribute the test installer.

Before release, test real sign-out and sign-in, a version change, and both answers to the preference deletion prompt in a clean account. Confirm one instance after sign-in when enabled and none when disabled.
