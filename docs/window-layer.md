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

## macOS (真机已验证，见 `docs/macos-verification.md`)

The Tauri/tao `NSWindow` could not be made non-activating: clicking it made the
app frontmost. The shell now moves Tauri's webview content view onto a real
`NSPanel` subclass (`nonactivatingPanel`, `canBecomeKeyWindow = false`,
`canBecomeMainWindow = false`, all-Spaces + fullscreen-auxiliary behaviour),
keeps the original window hidden, and frames the panel in physical-to-logical
converted points below the menu bar or `NSScreen.safeAreaInsets.top`, whichever
is larger. The panel is created on macOS only; the Windows code path is
unchanged.

The content view now overrides `hitTest:` with a rounded island-body region:
points inside the visible pill/card go to the webview (so hover can expand the
island); transparent padding returns `nil`. **仅靠 `hitTest:` 不够**——macOS 的
`NSWindow` 在 content view 返回 `nil` 后仍会消费这次点击，下层应用收不到，
所以必须同时改 panel 的 `ignoresMouseEvents`。这一点很容易反复踩。

现在用 listen-only 的 HID `CGEventTap`（`MouseMoved` + 左右键 down/up）做事件驱动
进出判定：指针在岛体内则 `ignoresMouseEvents=false`，出去立即改 `true`；没有定时器。
早期版本的 25 ms 主线程轮询已移除（空闲 10 秒 %CPU 中位数 1.40 -> 0.90，
见 `docs/macos-verification.md`）。没有采用建议的 150–200 ms 退出延迟：那会让
“刚移出就点下层”的前 150–200 ms 仍被岛吞掉，与竞态验收冲突；这里选择立即切换。
命中区域从当前 panel 尺寸推导，自动跟随 260x56 pt 收起态和 380x260 pt blocking 态。
`set_click_through(true)` 仍是全窗强制穿透开关，产品 UI 尚未接。

Measured results, commands and screenshots are in `docs/macos-verification.md`:
transparency, always-on-top over fullscreen Safari, no focus steal on launch or
button click, the three body/padding hit-test groups, and top-centre positioning.
The older `spikes/window-layer/` click-through numbers measured whole-window
rectangles; only that conclusion needs restating under the new hit region.
Notch avoidance is implemented but unverified on this display
(`safeAreaInsets.top = 0`); a second ordinary Space was unavailable.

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
