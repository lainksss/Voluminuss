# Changelog

## 1.0.0 — Candidate

- Preserve session names across audio group changes, add alias recovery and list open windows without a session on the current output.

- Use public GitHub releases by default and accept either official installer filename.
- Offer an explicit switch when a different Voluminuss copy owns launch at sign-in.
- Keep keyboard selection across audio refreshes and limit slider repaints to changed regions.
- Test partial rendering at four display scales and exercise 100 audio snapshot cycles.

## Earlier releases through 0.3.0

- Build and verify Windows x64 releases automatically on protected stable tags.

- Check for stable GitHub releases in the background with opt-out, manual checks and per-version dismissal.

- Add a per-user Windows installer with optional launch at sign-in and preference retention.

- Add a bilingual settings panel, optional launch at sign-in, theme and percentage controls, keyboard steps and independent group aliases.

- Reduce release size, coalesce pending audio events and skip redundant slider writes and pointer repaints.
- Load executable icons on first display and release panel buffers on dismissal.
- Document each subsystem and add an optional Windows resource measurement script.

- Open a native mixer from the notification area and select the default output.
- Adjust master and session levels in horizontal and vertical layouts.
- Hide and restore applications independently of their volume or mute state.
- Remember layout, language and hidden applications across restarts.
- Keep console diagnostics available through `--probe` and `--interactive`.
