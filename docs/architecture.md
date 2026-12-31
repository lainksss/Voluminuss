# Architecture and lifetime

[Technical guide](README.md)

## Entry points

[main.rs](../src/main.rs) selects the graphical mixer by default. The explicit `--probe` and `--interactive` modes attach to a parent console and run the [diagnostic client](development.md). All three use `audio::with_audio` to initialize the multithreaded COM apartment on the calling thread. Returned errors propagate to the entry point.

The graphical path enters [shell::run](../src/ui/shell.rs). One UI thread processes messages. Windows owns the threads that deliver audio callbacks. The application creates no resident service, polling loop or browser process.

## Ownership

| Resource | Owner | Release point |
| --- | --- | --- |
| Window class, main window, tray icon | Shell | Exit and message-loop teardown |
| Preferences, selection and layout | Thread-local panel | Panel replacement on exit |
| Endpoint and session interfaces | Channel snapshot | Refresh, dismissal or exit |
| Registered audio callbacks | Watch | Replaced on refresh and dropped on dismissal or exit |
| Application icons | Per-row lazy cells | Refresh or dismissal |
| Memory bitmap, brushes and fonts | Paint handler | End of draw |
| Native text field | Rename editor | Confirm, cancel, dismissal or parent destruction |

## Event flow

1. A tray click or another launch posts `OPEN`. The UI enumerates devices and sessions, filters controls and reads current levels.
2. Mouse and keyboard messages update the same [panel model](mixer.md). Audio writes go through the selected channel's COM interface.
3. [Notifications](events.md) post private messages. Only the UI thread rebuilds the model or invalidates the window.
4. Dismissing the panel drops its live snapshot. The shell blocks in `GetMessageW` until another message arrives.
5. Quit removes the tray entry, destroys the window and releases the panel before COM uninitialization.

The window procedure uses a thread-local `RefCell`. Synchronous Win32 calls may dispatch nested messages. A nested dispatch that cannot borrow the panel falls back to default window processing. Keep callbacks short and use posted messages when a transition needs a fresh borrow.
