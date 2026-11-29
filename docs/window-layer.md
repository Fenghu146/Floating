# Window layer interface (Windows / macOS)

`apps/desktop/src-tauri/src/window_layer.rs` owns only the shell window. Core,
protocol and React rendering stay with the other workstream.

## Windows (verified on the local machine, 2026-11-29)

- `apply_initial` sets `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`, calls
  `set_always_on_top(true)`, and centres the island on the current monitor's
  work area using **physical** pixels.
- `apply_layout` grows the window from 520x112 to 760x520 physical pixels when
  a blocking card appears, and shrinks it back afterwards. The monitor scale
  factor is read from Tauri, so no logical/physical conversion is hardcoded.
- `set_click_through(ignore: bool)` is exposed as a Tauri command. It delegates
  to `WebviewWindow::set_ignore_cursor_events`, which sets both
  `WS_EX_TRANSPARENT` and `WS_EX_LAYERED`. Setting only `WS_EX_TRANSPARENT` did
  not let clicks through WebView2.
- The Windows named pipe lives in `crates/protocol` / `crates/core`:
  `\\.\pipe\floating-<USERNAME>`. On this machine it is
  `\\.\pipe\floating-35015`.

## macOS (尽力实现、未验证)

`apply_noactivate` asks the Tauri-owned `NSWindow` not to become key, joins all
Spaces and raises the window level. This is **尽力实现、未验证**: Tauri creates
an `NSWindow`, not an `NSPanel`. A real `NSPanel` with `nonactivatingPanel`
does not become key by design and can be configured for cross-Space behaviour;
we only set flags on an existing window. Safe-area/刘海避让 is not implemented
at all. Both need a real Mac to verify.

## Contract for the React workstream

- Render only `snapshot` events from Core. Do not decide locally.
- Approvals call the existing `decide(eventId, actionId, confirmedHighRisk)`.
  High-risk cards must not pass `confirmedHighRisk: true` on a single click.
- Pass-through toggle should call `invoke("set_click_through", { ignore: bool })`.
  No UI change is included here because `apps/desktop/src` belongs to the other
  workstream.

## Known gaps

- Live single-monitor scaling changes 200% -> 150% -> 100% were not applied by
  the registry/`UpdatePerUserSystemParameters` route: `GetDpiForMonitor` stayed
  at 192 DPI. The probe wrote `LogPixels=150`, saw no effect, and removed that
  value again. Changing it needs an interactive sign-out, so this remains
  "single-screen scaling: unverified". True dual-monitor scaling is also
  unverified (only one display exists on this machine).
- `crates/core/Cargo.toml` now includes tokio's `io-util` feature, so
  `island-core` builds on Windows without extra Cargo flags.
