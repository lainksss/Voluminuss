# Localization

[Technical guide](README.md)

[English](../locales/en.txt) and [French](../locales/fr.txt) are embedded with `include_str!` in [the UI module](../src/ui/mod.rs). No runtime translation directory is required. Rebuild after changing either file.

## Add a string

1. Choose a descriptive English key. Add it exactly once to both UTF-8 files, in matching order.
2. Use one `key=value` pair per line. Lookup splits on the first equals sign. There is no escaping or multiline syntax.
3. Resolve the key with `tr` in the UI. Missing keys currently produce empty text. Keep values short enough for the compact layout.
4. Run `cargo test --locked translations_have_matching_keys`. The test compares key sequences. Review the translations themselves in both orientations.

An explicit tray-menu language takes precedence over the Windows UI language. Without a saved choice, the UI resolves the system default once per UI thread. French locale variants use French and all other locales use English.

Windows device names, executable names and custom aliases remain unchanged. The system-sounds label is translated separately. Developer console output stays in English.

For each release, check the device menu, rename and reset actions, hidden and empty states, error messages, long labels and accented text. Test switching language while a session alias is set.
