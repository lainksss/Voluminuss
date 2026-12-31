# Windows Core Audio and output switching

[Technical guide](README.md) · [Notifications](events.md)

## Build a snapshot

[Audio enumeration](../src/audio.rs) asks `IMMDeviceEnumerator` for the multimedia rendering endpoint. Channel 0 owns its `IAudioEndpointVolume`. The endpoint's `IAudioSessionManager2` supplies a session enumerator. Each live session exposes `IAudioSessionControl2` for metadata and `ISimpleAudioVolume` for gain and mute.

Expired sessions are skipped. Paused sessions remain eligible. The mixer can still show the master control if session enumeration fails. If the endpoint is unavailable, the panel can retry on a device event, reopen or F5.

Session names come from Core Audio, with a fallback to the executable stem and process ID. The process query requests limited information and closes its handle even when the image-path query fails. COM strings are copied and released with `CoTaskMemFree`. The property store's friendly-name variant is cleared after conversion.

## Change a level

The [command types](../src/command.rs) distinguish a bounded percentage from a mute flag. Reading rounds a scalar to an integer percentage. Writing converts back to the range 0 through 1 and uses the interface held by the selected channel. A zero value and mute are independent. Hiding or renaming never calls a volume setter.

A UI index has meaning only within the current snapshot. Never retain one across enumeration to identify an application. Use [session and output identifiers](preferences.md) instead.

## Switch the default device

[output.rs](../src/audio/output.rs) lists active render endpoints. The output picker displays aliases while keeping the original endpoint IDs. Its checkmark follows the current multimedia endpoint.

The policy interface is undocumented. The binding reserves ten methods before `SetDefaultEndpoint`. Keep that interface isolated and retest after Windows updates. The mixer requests the console role, then the multimedia role, reading back each role immediately. The communications role is left alone. Applications with explicit routing may stay on their chosen device.

The operation is not atomic. If the second call fails, the first role may already have changed. The UI shows an error and refreshes the actual endpoint. Inspect both roles in Windows before retrying. Do not retry automatically or use the requested name as proof of success.
