# Preferences, identity and renaming

[Technical guide](README.md) · [Audio](audio.md)

## Local file

[prefs.rs](../src/ui/prefs.rs) reads `%LOCALAPPDATA%\Voluminuss\panel.txt`. A missing or unreadable file uses defaults. A save creates the directory if needed, writes a sibling temporary file and renames it over the destination. A failed save shows an error. The current in-memory selection can then differ from the next launch.

The format is UTF-8 with one record per line. In the table, `TAB` denotes a literal tab character.

| Record | Purpose |
| --- | --- |
| `horizontal` or `vertical` | Slider orientation |
| `en` or `fr` | Explicit language, omitted when following the system |
| `dark` or `light` | Theme override, omitted for system theme |
| `hide-levels` | Hide volume percentages |
| `step N` | Keyboard increment of 2, 5 or 10 points, default 1 |
| `grouped` | Use a shared slider per application |
| `size width height` | Custom logical dimensions, omitted for compact mode |
| `position x y` | Signed top-left desktop coordinates |
| `hide application` | Visibility shared by an executable's sessions |
| `alias key TAB label` | Custom output or session name |
| `binding application TAB slot TAB logical TAB instance TAB group` | Session matching data for an application with a custom name |

The file can contain local paths, Windows identifiers and user-entered labels. Redact those fields before sharing a bug report. Changing a volume or mute flag does not write this file.

## How names are matched

1. An output alias uses `output:` followed by the endpoint ID. Two devices with identical display names can have different aliases.
2. An application is grouped by lowercased executable path. The channel label is the fallback when the path is unavailable. A fallback containing a process ID may change after restart.
3. Within an application, all matching live instance IDs reserve their slots first. Unique audio group GUIDs come next, then unique logical identifiers. Legacy records without a group still load.
4. A session alias uses `session:<slot>:<application>`. A legacy application-wide name migrates once to the first matching row. When multiple recreated sessions remain ambiguous, saved names stay available in the context menu instead of being assigned by enumeration order.

For example, rename two sessions of the same application to Call and Alerts. A refresh in reversed order should preserve both names while the instances remain alive. Resetting Call removes only its alias. The eye still hides both sessions.

## Editing and recovery

[rename.rs](../src/ui/rename.rs) creates a native single-line edit control. Enter accepts and Escape cancels. An empty value restores the original. The editor keeps its target key even when the list refreshes. The output menu can edit a device without selecting it.

To troubleshoot a preference problem, quit the application, back up `panel.txt` and temporarily move it out of the directory. Reopen to check defaults. Quit before restoring the backup.


## Settings

Opening [settings](../src/ui/settings.rs) releases the mixer snapshot, icons and audio subscriptions. Returning rebuilds them. The gear and tray command share the same window. Arrow keys or Tab move between rows, Enter or Space activates the selection and Escape returns to the mixer.

Grouped mode resolves session slots before combining controls by application. It keeps the endpoint separate and uses `group:<application>` for each shared alias. The displayed level is the maximum. The group appears muted only when every member is muted. A volume or mute action writes that property to all members. Switching modes alone never writes audio levels. Returning to separate mode keeps the latest levels and restores individual labels.

Launch at sign-in reads the current user's `Software\Microsoft\Windows\CurrentVersion\Run` value named `Voluminuss`. Only an explicit toggle registers or removes the quoted executable path followed by `--tray`. An explicit confirmation allows another recognized Voluminuss copy to take over sign-in. The command is checked again before writing. Unknown commands and unsupported paths remain unavailable. Windows startup policy may still prevent launch. If the tray icon cannot be created the mixer opens normally.

The About section uses the Cargo package version and opens fixed GitHub links in the default browser. See [update checks](updates.md) for automatic requests and stored state.
