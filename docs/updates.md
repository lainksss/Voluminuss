# Release checks

[Transport and validation](../src/updates.rs) · [UI and scheduling](../src/ui/releases.rs)

## Access

The optional private build (`cargo build --no-default-features` or `./scripts/package.ps1 -PublicReleases:$false`) invokes GitHub CLI from an absolute standard installation path with prompts and CLI update notices disabled. It uses the signed-in account for github.com. No credentials are embedded. Missing CLI, access failure (including no published release) and invalid metadata are distinct from a successful check.

The standard build selects the `public-releases` feature and uses Windows curl without GitHub CLI. Both builds request only the latest release metadata for lainksss/Voluminuss. Response size is capped at 512 KiB and process time at ten seconds. No mixer or audio data is sent.

## Lifecycle

At startup and panel open, compare Unix time with the last attempt. Save the attempt before starting automatic work. Failure to save suppresses that request. Manual checks bypass the delay and also reset the interval. One worker and a temporary pipe reader handle the request. A private window message delivers the result. A nested popup defers completion until the panel borrow ends. There is no polling timer for scheduling checks.

The installer sets HKCU Software/Voluminuss NoAutoUpdates when opted out on first install. Explicit panel.txt records take priority. The records are updates-on or updates-off, attempt and success in Unix seconds, and ignore followed by one stable tag. Success is shown in UTC. Network failure preserves the previous success.

A newer numeric vX.Y.Z tag requires a nonempty uploaded Voluminuss-X.Y.Z-x64-Setup.exe or Voluminuss-Setup.exe. Drafts and prereleases do not trigger a banner. Only validated tags extend the fixed GitHub URL. Later dismisses the banner until another check. Skip persists a single tag. Manual checks can rediscover it. The user downloads and runs the installer separately.

## Verification

Run `cargo test --locked` and repeat with `--no-default-features`. In an authorized test account, check a published stable release, repeat while offline, then restart within 24 hours. Confirm that the last successful check is unchanged on failure, that no automatic retry runs early and that a manual check still works when disabled.
