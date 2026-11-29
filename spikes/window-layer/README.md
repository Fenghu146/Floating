# Windows window-layer spike (Tauri 2)

**这是验证用代码，不是产品代码，验证过就冻结。** 不要从这里继续做产品功能；
产品实现落在 `apps/desktop/`，本目录只保留当次真机验证的源码、脚本和证据。

Minimal Tauri 2 app used to verify the M0 window requirements on Windows before
building the real island shell. It is deliberately standalone: no React bundle,
no protocol crate, one HTML file and one Rust file.

## Build

```powershell
$env:CARGO_TARGET_DIR = 'D:\Amp\targets\floating'
$env:PATH = 'C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Tools\MSVC\14.44.35207\bin\Hostx64\x64;' + $env:PATH
cargo build --release --manifest-path 'D:\Amp\Floating\spikes\window-layer\src-tauri\Cargo.toml'
```

## Test setup

```powershell
powershell -ExecutionPolicy Bypass -File tools\probe-displays.ps1
powershell -ExecutionPolicy Bypass -File tools\launch-browser.ps1
powershell -ExecutionPolicy Bypass -File tools\launch-spike.ps1
```

All coordinate-based tools are DPI-aware (`SetProcessDpiAwarenessContext(-4)`).
Coordinates passed to `tools\window-tools.ps1 click` are **physical** pixels.

## Results on the test machine

| Check | Result | Evidence |
| --- | --- | --- |
| Borderless transparent window | Pass | `evidence/06-transparent-topmost-crop.png`: browser stripes and text show through the island body. |
| Always on top over a browser | Pass | Same capture; island stays above the foreground Chrome window. `WS_EX_TOPMOST` is set in `evidence/spike.log`. |
| No focus steal | Pass | `evidence/nofocus.txt`: Chrome `hwnd=0x60AAE pid=29764` before and after clicking the island button; `button_click` appears in the log. |
| Click-through toggle | Pass | `evidence/passthrough.txt`: `set_ignore_cursor_events(true)` sets `WS_EX_TRANSPARENT|WS_EX_LAYERED`; the same click then reaches the browser and changes its title to `BG_CLICK_1`. `WS_EX_TRANSPARENT` alone was **not** enough; Tauri's API also adds `WS_EX_LAYERED`. Toggling off restores island clicks. |
| Position on a scaled display | Pass for one display | `evidence/spike.log`: `move requested=(900, 400)`, actual physical position `(900, 400)`, window `744x192` physical = `372x96` CSS at `scale_factor=2`; no DPI stretch. |
| Different scaling across monitors | Blocked | Only one monitor exists: `\\.\DISPLAY1`, `0,0 3200x2000`, effective DPI `192` (200%). No second monitor with a different scale is available, so this case cannot be tested here. |

## Why `set_ignore_cursor_events`

`WS_EX_TRANSPARENT` by itself did not let clicks through WebView2. Tao/Tauri's
implementation sets both `WS_EX_TRANSPARENT` and `WS_EX_LAYERED`; that version
passed the physical-click test. The spike also subclasses the window and its
children for `WM_NCHITTEST`, but that alone was not sufficient.

Full-screen captures and the local Chrome profile are intentionally not committed.
