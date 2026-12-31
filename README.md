# Voluminuss

A native Windows 11 x64 volume mixer that lives in the notification area. Adjust the main output and individual sessions, hide infrequently used controls and switch devices without leaving the panel.

**AI-assisted development.** OpenAI Codex assists with implementation, testing and documentation. Mixing runs locally through Windows Core Audio. The application does not use an AI service, collect telemetry or require a network connection.

[Download for Windows x64](https://github.com/lainksss/Voluminuss/releases/latest/download/Voluminuss-Setup.exe) · [Portable build and checksums](https://github.com/lainksss/Voluminuss/releases/latest) · [Report an issue](https://github.com/lainksss/Voluminuss/issues)

## Install

Run `Voluminuss-Setup.exe` (identical to the versioned installer) for the current Windows user. Choose the folder and whether to launch at sign-in (checked by default). Quit a portable copy before switching to the installed version. If Settings shows **Other copy**, click it and confirm the switch to launch the current executable at sign-in. Run a newer installer to upgrade. Remove Voluminuss from Windows Settings → Apps → Installed apps. Keep your preferences or explicitly delete them.

See the [packaging guide](docs/installer.md) to build the installer and SHA-256 file.

## Run without installing

For portable use, download the file ending in `-x64-Portable.exe` and run it directly. Both editions use the same local preferences.

### Build from source

Build with stable Rust, Visual Studio C++ Build Tools and a Windows SDK.

```powershell
cargo build --release --locked
.\target\release\voluminuss.exe
```

Only `voluminuss.exe` is needed from the build directory. The translation strings are embedded. Preferences are created on demand under `%LOCALAPPDATA%\Voluminuss`.

## Use the mixer

Click the tray icon to open the panel. Click outside or press Escape to dismiss it. Right-click the tray icon to choose a language, change the layout, refresh or quit.

| Action | Mouse | Keyboard |
| --- | --- | --- |
| Select the default output | Open the output list | O |
| Adjust a channel | Drag its slider | Tab or Shift+Tab, then arrows |
| Toggle mute | Click the speaker | Space or Enter |
| Rename a session or output | Right-click the control and choose Rename | F2, then Enter |
| Hide or restore an application | Click the eye | H |
| Cycle through Apps, Hidden and No audio | Select the tab | T |
| Change slider orientation | Use the top-right button | V |
| Expand or restore | Click the square button | F11 |
| Refresh the snapshot | Right-click the tray icon and choose Refresh | F5 |
| Open settings | Click the gear | Comma |

Drag the output heading to move the panel or an edge to resize it. The mixer remembers the position and dimensions. Each session has its own alias, volume and mute state. Visibility applies to the whole application. Clear an alias to restore the original label.

The **No audio** tab lists open application windows without an audio session on the selected output. These rows have no volume control. Start playback and look under Apps. Press F5 to refresh. Apps using another output may appear under No audio for this device.

Right-click a session to swap its name with another session of the same application or recover an unmatched saved name. This leaves both volumes unchanged.

## Settings

Choose system, French or English language, system, light or dark theme, slider orientation, percentage visibility and keyboard steps of 1, 2, 5 or 10 percentage points. Press Escape to return to the mixer. The sound settings link still opens Windows.

Sessions are separate by default. Grouping shows the highest session level per application. Moving a grouped slider sets all its sessions to the selected level. Group names are independent of individual aliases.

Launch at sign-in is optional. Enable it from the executable you intend to keep and disable it before moving the file. Open Settings → About → Updates to check now, toggle automatic checks or view the last successful check.

## Updates

By default, the mixer checks GitHub at startup or when opened, at most once per 24 hours. You can disable this during first installation or in Settings. A newer stable release appears in the mixer. Open its official page to download and run the installer yourself, choose Later, or skip that version. Manual checks include skipped versions.

Public builds use the Windows copy of curl. No GitHub account is needed. Private builds require GitHub CLI installed in its standard location and an authorized account. Run `gh auth login --hostname github.com` separately and sign in to GitHub in your browser. The mixer works offline. See [update behavior](docs/updates.md).

## Publishing

Follow the [release checklist](docs/releases.md) to prepare a stable version and push a stable tag. The workflow builds the installer and portable executable, verifies SHA-256 checksums and publishes through a GitHub draft.

## Development

See the [technical guide](docs/README.md) for the architecture, [verification steps](docs/development.md) and [resource measurements](docs/performance.md). Changes are listed in the [changelog](CHANGELOG.md).
