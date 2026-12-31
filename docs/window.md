# Window, tray and monitor placement

[Technical guide](README.md) · [Mixer](mixer.md)

## Startup and exit

[shell.rs](../src/ui/shell.rs) requests per-monitor DPI awareness and looks up the `Voluminuss.Mixer` window class. A second launch posts `OPEN` to an existing window and returns. The lookup is a convenience check. Two processes starting simultaneously can race before registration.

The shell creates a tool window and a transparent tray icon at the system small-icon size. `Shell_NotifyIconW` registers its callback. After an Explorer restart the registered `TaskbarCreated` message triggers re-registration. The window class retains the original icon. On dark taskbars the shell uses a temporary light rendering of the black artwork, preserving transparency and gold. Windows theme notifications refresh it without polling.

Left-click posts `OPEN`. Right-click opens the tray menu. Escape, closing the window and loss of activation post `DISMISS`. The process normally keeps running. If icon registration failed, dismissal exits to avoid leaving an inaccessible process. Quit removes the tray entry, destroys the window and ends the message loop.

## Coordinates

- Layout and stored sizes use logical units at 96 DPI. The saved top-left position uses signed desktop pixels. Negative coordinates are valid on monitors left of or above the primary screen.
- On first open, the panel uses the pointer's monitor and anchors near the bottom right of its work area. After a move, the saved point selects the nearest available monitor.
- `WM_NCHITTEST` reserves the outer edges and corners for native resizing. The heading returns `HTCAPTION` except over the two top-right controls. Windows performs the move.
- During sizing, `WM_SIZE` recalculates logical dimensions. A DPI change uses the suggested origin and scales the current layout. `WM_EXITSIZEMOVE` saves the constrained position and size once.
- When a display disappears, the panel is constrained to an available work area. Its minimum dimensions still apply. Very small work areas require a manual check.

## Checks after changing geometry

At 100% and 150% scaling, drag the heading between monitors, resize from all four corners, click both top-right buttons, then dismiss and reopen. Repeat after disconnecting one monitor. Confirm that the dropdown, slider endpoints, mute buttons and eye buttons still match the drawing.
