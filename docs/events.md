# Audio notifications

[Technical guide](README.md) · [Audio](audio.md)

[events.rs](../src/events.rs) implements COM sinks. Each subscription retains the source interface and callback together in a cleanup action. Dropping `Watch` unregisters pairs in reverse order. Registration is best effort. A missed change can be recovered with F5.

| Source | Event | UI work |
| --- | --- | --- |
| Endpoint volume | Volume or mute | Read levels |
| Session events | Simple volume or mute | Read levels |
| Session events | Display name, expiry or disconnection | Rebuild snapshot |
| Session manager | Session creation | Rebuild snapshot |
| Device enumerator | Addition, removal, state change or new default multimedia output | Rebuild snapshot |

Channel arrays, grouping parameters, device property changes and non-expiry session states do not trigger a rebuild. A device property rename may therefore need an explicit refresh.

## Burst handling

Each watch owns two pending bits, one for `LEVELS` and one for `RELOAD`. The first callback for a kind claims its bit and posts a pointer-free message. Other callbacks of that kind share the pending read. If posting fails the callback releases the bit so the next event can retry.

The UI clears a bit before reading Windows. Changes arriving during the read can schedule another pass. Relaxed atomic ordering is sufficient because the bits only suppress duplicate work. No shared volume payload crosses threads. A replacement watch starts with fresh bits. An old queued message may cause an extra read of current state.

A popup menu can dispatch messages while its caller holds the panel borrow. The window procedure defers one message of each kind and posts them again after the outer handler releases the panel. This avoids leaving a pending bit set after a nested dispatch.

While a slider owns mouse capture, a rebuild sets a pending flag. Releasing capture consumes the flag. This keeps the drag attached to its original channel. Dismissal unregisters the callbacks and drops the live controls. Reopening always obtains a new snapshot.

Tests cover duplicate bursts and independent message kinds. On hardware, also check external volume changes, device unplugging during a drag and session creation while the panel is open.
