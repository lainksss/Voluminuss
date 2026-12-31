# Resource use

[Technical guide](README.md) · [Build and tests](development.md)

## Design budget

| Metric | Design target | Proposed upper limit |
| --- | --- | --- |
| Private working set, closed | 3–5 MB | 10 MB |
| Private working set, open | 8–15 MB | 25 MB |
| Average idle CPU | As close to zero as possible | 0.1% |
| Executable size | 1–3 MB | 5 MB |
| Installed files | 3–5 MB | 10 MB |

These are goals. The measurements below use binary KiB and MiB. Measure the installer separately from the installed application and uninstaller.

## Build and runtime choices

- The [release profile](../Cargo.toml) uses size optimization, whole-program LTO, one code generation unit and stripping. Release panics abort the process, so unexpected panics skip unwinding. Recoverable errors must use normal error handling. The development profile keeps line tables and disables incremental caches, trading longer rebuilds for less disk use.
- Distribute only the release executable. Cargo artifacts, diagnostics symbols, tests, scripts, Markdown and source translations stay in the development checkout. User preferences consume a separate, variable amount of storage.
- The tray waits for Win32 messages. There is no application polling timer, service or embedded browser. [Event coalescing](events.md) keeps at most one pending message per event kind for each watch.
- [Rendering](mixer.md) loads icons for drawn rows on demand. Highlight transitions and changed slider values cause work. A static pointer sweep across a track avoids repeated full paints. Dismissal drops the snapshot buffers and unregisters audio callbacks.

## Partial painting in 1.0

An audio notification reads the current values and invalidates only visible rows whose rounded volume or mute state changed. The paint buffer matches the Windows invalidation rectangle. A drag on a 388 × 460 horizontal mixer at 96 DPI can update a 388 × 34 strip, about 7.4% of the full pixel area. This is a geometry comparison, not a measured CPU reduction.

The desktop tests compare partial and full frames at 96, 120, 144 and 192 DPI and release 100 consecutive audio snapshots. The older measurements below are historical. Repeat the normal process measurements before drawing conclusions about resident memory in 1.0.

## Measuring a normal release

1. Build the release. Record the Git revision, OS build, CPU, display scale, panel dimensions and active outputs. Run `cargo run --release --locked -- --probe` before starting the UI to count sessions. Record any active playback separately.
2. Launch one release instance. Run the following commands separately in a PowerShell terminal. The state parameter labels the measurement. Set the intended panel state during the warmup and keep it there. Clicking the terminal dismisses the mixer, so open the panel after starting an open-panel run.
3. For playback, keep the same set of sources active across comparisons. For a leak check, open and dismiss the panel twenty times and repeat the closed run. Compare private memory and process handles after the same warmup.
4. Save the output with the test conditions. If a counter is unavailable, record that failure. Do not substitute total working set or private committed bytes.

```powershell
.\scripts\measure.ps1 -State Closed
.\scripts\measure.ps1 -State Open
.\scripts\measure.ps1 -State Playback
```

[The observer](../scripts/measure.ps1) runs separately, waits 60 seconds and samples the process by PID at roughly 30-second intervals for five minutes. It reads `WorkingSetPrivate` from Windows performance counters and the difference in total process CPU time. One-core CPU percentage is 100 × CPU seconds / wall seconds. Task Manager may normalize across logical processors. A zero delta means no CPU time registered at the counter's resolution.

## Local comparison

The normal x64 release decreased from **329,728 bytes (322 KiB)** at `830311f` to **264,704 bytes (258.5 KiB)**, a 19.7% reduction. These are executable sizes from local builds. Memory and CPU require a separate comparison.

### Test conditions

Windows build 26300, AMD Ryzen 7 7800X3D, 16 logical processors, 11 audio sessions. The comparison used separate instrumented release builds with default preferences, no tray registration, and the same off-screen 388 × 460 panel at 96 DPI. No audio levels or routes were changed. Output count and playback activity were not controlled. Level meters were absent.

Each run exercised 20 open and dismiss cycles, reopened the panel and sent 1,000 mouse moves along the master track without pressing a button. It then left the window open or dismissed it for the idle test. Both states ran in separate processes. The observer waited 60 seconds and recorded 11 private working set samples over approximately five minutes for each process.

| Version and panel state | Mean private MiB | Min–max MiB | Process CPU time | One-core average |
| --- | ---: | ---: | ---: | ---: |
| Baseline, closed | 1.765 | 1.738–1.801 | 0 ms | 0.0000% |
| Baseline, open | 1.890 | 1.859–1.918 | 0 ms | 0.0000% |
| Optimized, closed | 1.657 | 1.629–1.691 | 0 ms | 0.0000% |
| Optimized, open | 1.676 | 1.637–1.699 | 15.625 ms | 0.0052% |

The two baseline runs completed 20 cycles in 234–243 ms. The two optimized runs took 219–227 ms. In the static sweep, forcing a paint opportunity after each movement took 821–900 ms before and less than 0.1 ms after. This microbenchmark isolates skipped repaints. It does not measure live dragging, which still changes audio and redraws.

The comparison is an engineering check. The harness omitted the normal tray and on-screen composition. A subsequent fix for notifications during nested popup menus is included in the final executable size, outside the timing run. Repeat with the normal release, real tray and controlled playback before distribution. A single short CPU increment at this resolution is insufficient to infer a change in sustained idle CPU use.
