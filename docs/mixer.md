# Mixer state and GDI rendering

[Technical guide](README.md) · [Window placement](window.md)

## Model and input

[Panel](../src/ui/mod.rs) keeps the channel list, matching alias keys, levels and lazy icon cells in the same order. The master always occupies index 0 when an endpoint exists. A visible application slot maps to `offset + slot`. Filtering takes place before the panel builds parallel arrays.

| Layout | Capacity | Gain direction |
| --- | --- | --- |
| Horizontal | One row per 62 logical units below the application header | Left to right |
| Vertical | One column per 90 logical units inside the side margins | Bottom to top |

The master stays horizontal. `Track::value` rounds to the nearest integer and clamps pointer input to the track. `Track::contains`, `mute_point` and the renderer share geometry. Tab moves focus across the complete filtered snapshot, scrolling the selected channel into view. Resizing reflows the current selection.

Visibility uses application identity. Muting and changing volume use one channel. The [rename editor](preferences.md) uses a separate session key. Check these three behaviors independently after any index or filter change.

## Drawing path

[paint.rs](../src/ui/paint.rs) paints into a compatible memory bitmap during `WM_PAINT`, blits to the window and restores the original GDI objects. The bitmap scales with the physical window area. An enlarged high-DPI panel costs more to draw.

The theme is read on open and refreshed when Windows reports theme or settings changes. A row extracts its executable icon on its first draw. A failed extraction is cached as an empty icon and displays a fallback glyph. Scrolling can populate more cells. Refresh and dismissal release all extracted handles.

A pointer move invalidates the panel only if the highlighted button changes or a drag requests a different displayed level. Moving across a static track should cost no redraw. Keep `Panel::highlight`, click handling and button centers in sync when adding controls. Each draw still paints the full client area.

## Regression checks

Use a snapshot longer than one page. Change orientation and scroll to the last row. Drag beyond both ends of a track, then hide and restore its application. Confirm the master stays fixed, no sibling changes, and the last page remains reachable. Repeat with an unavailable endpoint.
