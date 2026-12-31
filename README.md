# Voluminuss

A native Windows 11 x64 volume mixer that lives in the notification area. Adjust the main output and individual sessions, hide infrequently used controls and switch devices without leaving the panel.

**AI-assisted development.** OpenAI Codex assists with implementation, testing and documentation. Mixing runs locally through Windows Core Audio. The application does not use an AI service, collect telemetry or require a network connection.

## Run

Build with stable Rust, Visual Studio C++ Build Tools and a Windows SDK.

```powershell
cargo build --release --locked
.\target\release\voluminuss.exe
```

Only `voluminuss.exe` is needed from the build directory. The translation strings are embedded. Preferences are created on demand under `%LOCALAPPDATA%\Voluminuss`. An installer is still pending.

## Use the mixer

Click the tray icon to open the panel. Click outside or press Escape to dismiss it. Right-click the tray icon to choose a language, change the layout, refresh or quit.

| Action | Mouse | Keyboard |
| --- | --- | --- |
| Select the default output | Open the output list | O |
| Adjust a channel | Drag its slider | Tab or Shift+Tab, then arrows |
| Toggle mute | Click the speaker | Space or Enter |
| Rename a session or output | Right-click the control and choose Rename | F2, then Enter |
| Hide or restore an application | Click the eye | H |
| Switch between visible and hidden applications | Select the tab | T |
| Change slider orientation | Use the top-right button | V |
| Expand or restore | Click the square button | F11 |
| Refresh the snapshot | Right-click the tray icon and choose Refresh | F5 |
| Open settings | Click the gear | Comma |

Drag the output heading to move the panel or an edge to resize it. The mixer remembers the position and dimensions. Each session has its own alias, volume and mute state. Visibility applies to the whole application. Clear an alias to restore the original label.

## Settings

Choose system, French or English language, system, light or dark theme, slider orientation, percentage visibility and keyboard steps of 1, 2, 5 or 10 percentage points. Press Escape to return to the mixer. The sound settings link still opens Windows.

Sessions are separate by default. Grouping shows the highest session level per application. Moving a grouped slider sets all its sessions to the selected level. Group names are independent of individual aliases.

Launch at sign-in is optional. Enable it from the executable you intend to keep and disable it before moving the file. The About section opens GitHub only on request.

## Development

See the [technical guide](docs/README.md) for the architecture, [verification steps](docs/development.md) and [resource measurements](docs/performance.md). Changes are listed in the [changelog](CHANGELOG.md).
