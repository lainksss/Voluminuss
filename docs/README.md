# Voluminuss technical guide

Use the [project README](../README.md) for installation prerequisites and controls. The following pages cover the current implementation.

| Area | Where to start | Main question |
| --- | --- | --- |
| [Architecture](architecture.md) | [main.rs](../src/main.rs) | Which thread owns the UI, COM objects and shutdown sequence? |
| [Audio and routing](audio.md) | [audio.rs](../src/audio.rs) and [output.rs](../src/audio/output.rs) | How do channel controls and device switching work? |
| [Notifications](events.md) | [events.rs](../src/events.rs) | How are changes from Windows delivered and combined? |
| [Window and tray](window.md) | [shell.rs](../src/ui/shell.rs) | How does the panel reopen at the right position and scale? |
| [Mixer and drawing](mixer.md) | [mod.rs](../src/ui/mod.rs) and [paint.rs](../src/ui/paint.rs) | How do the two layouts share hit testing and rendering? |
| [Settings](preferences.md#settings) | [settings.rs](../src/ui/settings.rs) | How do grouped controls and launch at sign-in work? |
| [Preferences and names](preferences.md) | [prefs.rs](../src/ui/prefs.rs) and [rename.rs](../src/ui/rename.rs) | How do aliases survive session changes? |
| [Localization](localization.md) | [English](../locales/en.txt) and [French](../locales/fr.txt) | How do I add a translated label? |
| [Build, diagnostics and tests](development.md) | [Cargo.toml](../Cargo.toml), [app.rs](../src/app.rs) and [command.rs](../src/command.rs) | How can I reproduce a problem and check a change? |
| [Updates](updates.md) | [updates.rs](../src/updates.rs) | How are releases checked and filtered? |
| [Installation](installer.md) | [setup.iss](../installer/setup.iss) | How are per-user installation, upgrades and removal tested? |
| [Resource use](performance.md) | [measure.ps1](../scripts/measure.ps1) | What was measured and how do I repeat it? |

See [Windows releases](releases.md) for tag protection, release checks and recovery.
