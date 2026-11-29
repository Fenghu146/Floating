# macOS 窗口层真机验证（2026-11-29）

分支 `feat/macos-window`。机器：MacBook Neo（Mac17,5，Apple A18 Pro），macOS 27.2.1。
一切结论只依据本机实际命令输出；未实测的一律写“未验证”。

## 1. 环境与屏幕探底（命令原文）

```text
$ sw_vers
ProductName:		macOS
ProductVersion:		27.2.1
BuildVersion:		26B131

$ xcodebuild -version
xcode-select: error: tool 'xcodebuild' requires Xcode, but active developer directory '/Library/Developer/CommandLineTools' is a command line tools instance

$ rustc --version
rustc 1.99.0 (b940084d7 2026-09-28)

$ node --version
v22.23.1

$ pnpm --version
[WARN] The "workspaces" field in package.json is not supported by pnpm. Create a "pnpm-workspace.yaml" file instead.
11.17.0

$ xcode-select -p
/Library/Developer/CommandLineTools
```

本机没有安装完整 Xcode，`xcodebuild -version` 原样报错；Tauri 打包仍由 Command Line Tools
成功完成，未为这项验证安装 Xcode。

屏幕：

```text
$ system_profiler SPDisplaysDataType
...
Resolution: 2408 x 1506 Retina
Main Display: Yes

$ swift docs/evidence/macos/probe.swift | grep SCREEN[0]
SCREEN[0] name=Built-in Retina Display frame=0,0 1408x881 visible=0,62 1408x789 scale=2.0 safeAreaInsets.top=0.0 bottom=0.0 left=0.0 right=0.0 main=true
```

即**单块内置屏**，无外接显示器；AppKit 坐标空间 1408x881 pt，backing scale=2。
菜单栏占顶部 30 pt（881 − 62 − 789），Dock 占底部 62 pt。
`system_profiler` 报的 2408x1506 是面板物理分辨率，与 HiDPI 缩放后的逻辑坐标不同。
`safeAreaInsets` 四项全为 0 → 本机没有刘海/挖孔区域需要避让。
完整原始输出：[`evidence/macos/environment.txt`](evidence/macos/environment.txt)、
[`evidence/macos/safe-area.txt`](evidence/macos/safe-area.txt)。

## 2. 构建与启动

```text
$ npm ci
added 78 packages in 5s

$ npm run build --workspace floating-desktop-ui
✓ built in 342ms

$ cargo build -p floating-desktop
Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.44s

$ cd apps/desktop && npm exec -- tauri build --bundles app,dmg
Built application at: .../target/release/floating-desktop
Bundling Floating.app .../target/release/bundle/macos/Floating.app
Bundling Floating_0.1.0_aarch64.dmg .../target/release/bundle/dmg/Floating_0.1.0_aarch64.dmg
Finished 2 bundles at:
  .../target/release/bundle/macos/Floating.app (11.10 MiB)
  .../target/release/bundle/dmg/Floating_0.1.0_aarch64.dmg (3.07 MiB)

$ open target/release/bundle/macos/Floating.app
```

调试构建使用 `devUrl`，必须先跑 `npm run dev --workspace floating-desktop-ui`；
最初未启动 dev server 时 WKWebView 加载的是空白的 `http://127.0.0.1:1420/`，
窗口截图全白——这不是“透明已验证”。正式 bundle 内嵌前端，不依赖 dev server。

启动后窗口实测位置：`x=574, y=38, width=260, height=56`（AppKit/左上原点）。
屏宽 1408 → 左右各 (1408−260)/2=574，顶部菜单栏 30 + 8 margin = 38，**顶部居中**。
窗口层级截图见下面的逐项结论。

## 3. 逐项结论

| 项 | 结论 | 关键证据 |
| --- | --- | --- |
| 透明 + 无边框 | **PASS** | 2x 窗口截图 520x112；圆角外 alpha≈0.02，岛体内 alpha≈0.9 |
| 始终置顶（含 Safari 全屏） | **PASS** | `CGWindowListCopyWindowInfo`：岛 layer=3、onscreen=true，排在 Chrome/Safari 窗口之前 |
| 不抢焦点（启动 + 点按钮） | **PASS** | `lsappinfo front` 前后同一 ASN；`osascript` 前台始终 Google Chrome |
| 命中区域 / 透明 padding 点击 | **PASS** | 岛体内命中岛，窗口内岛体外命中 Chrome；收起态与 blocking 展开态都验了 |
| 全窗强制穿透开关 | 原生命令 **PASS（插桩版验证，同一命令路径）**；产品触发策略 **未定** | ignore=true 命中 Chrome，ignore=false 命中岛，开→关可逆；当前 UI 无该开关 |
| 跨 Space / 全屏 / 刘海避让 | 全屏 **PASS**；跨普通 Space **未验证**；刘海避让 **代码已做、本机无法实测** | Safari 全屏窗口列表；本机只有 1 个普通 Space 且 safeAreaInsets=0 |

### 3.1 透明无边框

Tauri 配置 `decorations: false`、`transparent: true`；面板 styleMask =
`Borderless | NonactivatingPanel`（`0 | 1<<7`），背景 `NSColor.clearColor`，
`opaque = NO`，无 shadow。

```text
$ screencapture -x -l <panel-window-id> -t png docs/evidence/macos/panel-before-click.png
$ swift docs/evidence/macos/pixels.swift docs/evidence/macos/panel-before-click.png
SIZE 520x112
PIXEL 10,10 = NSCalibratedRGBColorSpace 0 0 0 0.0196078
PIXEL 40,50 = NSCalibratedRGBColorSpace 0.141176 0.14902 0.176471 0.909804
PIXEL 260,56 = NSCalibratedRGBColorSpace 0.0627451 0.0705882 0.101961 0.901961
```

截图：[按钮点击前](evidence/macos/panel-before-click.png)、
[按钮点击后](evidence/macos/panel-after-click.png)。原始像素输出：
[`evidence/macos/transparency.txt`](evidence/macos/transparency.txt)。

### 3.2 置顶（浏览器普通窗口与全屏）

窗口层级原始输出（前→后）：

```text
$ swift docs/evidence/macos/probe.swift
WINDOW number=6956 owner=Floating pid=54948 layer=3 name= alpha=1.0 onscreen=true bounds=["Height": 56, "Width": 260, "Y": 38, "X": 574]
WINDOW number=6713 owner=Google Chrome pid=44718 layer=0 name= alpha=1.0 onscreen=true bounds=["Height": 41, "Y": 0, "X": 0, "Width": 1408]
...
```

全屏 Safari：`Ctrl+Cmd+F` 后 Safari 窗口 bounds 1408x881，菜单栏窗口从列表消失；
岛仍在列表上方、`layer=3`、`onscreen=true`：

```text
WINDOW number=6872 owner=floating-desktop pid=50420 layer=3 name= alpha=1.0 onscreen=true bounds=[... 260x56 at 574,38]
WINDOW number=6886 owner=Safari浏览器 pid=50640 layer=0 name=起始页 alpha=1.0 onscreen=true bounds=[... 1408x881 at 0,0]
```

原始输出：[`evidence/macos/fullscreen.txt`](evidence/macos/fullscreen.txt)。
代码设置 `NSFloatingWindowLevel (3)` 与
`CanJoinAllSpaces | Stationary | IgnoresCycle | FullScreenAuxiliary`。

### 3.3 不抢焦点

先做**失败基线**：原来的 Tauri `NSWindow` 即使调用 `setCanBecomeKey:false`，
点击后前台也从 Google Chrome 变成 `floating-desktop`。因此换成真正的 `NSPanel`。

最终版（直接打开 build 出来的 `.app`）：

```text
$ lsappinfo front
ASN:0x0-0x2fd2fd:
$ lsappinfo info -only name "$(lsappinfo front)"
"Google Chrome" ASN:0x0-0x2fd2fd: (in front)

$ open target/release/bundle/macos/Floating.app
$ lsappinfo front
ASN:0x0-0x2fd2fd:
$ lsappinfo info -only name "$(lsappinfo front)"
"Google Chrome" ASN:0x0-0x2fd2fd: (in front)

$ swift docs/evidence/macos/click.swift 599 78   # 岛上的“岛”按钮
CLICK 599.0,78.0
$ lsappinfo front
ASN:0x0-0x2fd2fd:
$ lsappinfo info -only name "$(lsappinfo front)"
"Google Chrome" ASN:0x0-0x2fd2fd: (in front)
```

点击确实进了按钮：两张窗口截图 SHA256 不同，UI 从收起 pill 变成展开列表，
见 3.1 的截图。`FLOATING_TEST_PASSTHROUGH` 插桩版还打印过按钮触发的
`FLOATING_DEBUG_HOVER` / `FLOATING_DEBUG_EXPAND`，插桩已删除。
原始输出：[`evidence/macos/launch-focus-click.txt`](evidence/macos/launch-focus-click.txt)。

同时把 app 的 activation policy 设为 `Accessory`；否则即使面板是 nonactivating，
WKWebView 页面加载后 app 仍会成为前台（已实测两次差异）。

### 3.4 命中区域与点击穿透

**现在的默认命中策略：岛体范围内接收事件，岛体之外一律透传给下面的应用。**
透明 padding 不再是一块隐形挡板。岛体定义跟随布局：收起态窗口 260x56 pt，
blocking 态 380x260 pt；可见身体顶部内缩 16 pt，顶部两角半径 26 pt，
其余边缘贴窗口。hover 需要岛体接收事件（进入后展开），所以**不是**整窗
`ignoreMouseEvents=true`；只有身体外才让位给下面的应用。
`blocking` 只把窗口 520x112 放大到 760x520 physical pixels，不决定命中策略。

实现两点：content view 的 `hitTest:` 在岛体外返回 `nil`；**仅靠 `nil` 不够**，
`NSWindow` 仍会消费事件，所以必须同步 panel 的 `ignoresMouseEvents`。
早期是用 25 ms 主线程轮询判断指针位置，已删；现在是 listen-only 的 HID
`CGEventTap`，只在 `MouseMoved` 和左右键 down/up 事件到达时按指针坐标切换，
没有常驻定时器，空闲时不醒主线程。显式调用 `set_click_through(true)` 时事件监听
不再自动改状态，整窗强制穿透；调用 `false` 后回到默认身体命中策略。

没有采用“出矩形延迟 150–200 ms 再置回 `true`”的滞回：它和“移出岛体后立刻点
下层不被挡”的竞态要求冲突。这里选择进出都立即切换，竞态结果见下。

实测三组（先用 `CGWarpMouseCursorPosition` 把真实指针移到目标点，再用 AX hit
看命中了谁）：

```text
# 收起态，窗口左上 (574,38)、260x56
$ swift docs/evidence/macos/warp.swift 700 60
$ swift docs/evidence/macos/axhit.swift 700 60
AX hit status=0 point=(700.0,60.0)
role=Optional(AXGroup) title=Optional() description=Optional()
pid=58308                         # 岛进程

$ swift docs/evidence/macos/warp.swift 580 45
$ swift docs/evidence/macos/axhit.swift 580 45
AX hit status=0 point=(580.0,45.0)
role=Optional(AXGroup) title=Optional() description=Optional()
pid=56677                         # ps: /Applications/Google Chrome.app/.../Google Chrome

# blocking 展开态，窗口左上 (514,38)、380x260
$ ./target/debug/island-bridge --source other --event examples/fake-approval.json --socket /tmp/floating-fenghui.sock --timeout-ms 200
$ swift docs/evidence/macos/warp.swift 850 80
$ swift docs/evidence/macos/axhit.swift 850 80
AX hit status=0 point=(850.0,80.0)
role=Optional(AXWebArea) title=Optional() description=Optional(Floating 信息岛)
pid=58308                         # 岛进程

$ swift docs/evidence/macos/warp.swift 550 45
$ swift docs/evidence/macos/axhit.swift 550 45
pid=56677                         # Chrome
```

原始输出含圆角外第四点：
[`evidence/macos/hit-region.txt`](evidence/macos/hit-region.txt)；
展开态截图：[`evidence/macos/hit-region-blocking.png`](evidence/macos/hit-region-blocking.png)。

#### 空闲 CPU：轮询 vs 事件驱动

同一台机器，启动后预热 5 秒，指针移到屏幕别处 `(100,500)`，再空闲 10 秒：

```text
$ ps -o %cpu,rss -p <pid>
$ top -l 12 -s 1 -pid <pid> -stats cpu,mem

25 ms 轮询（改之前）: %CPU samples=0.0,1.3,1.5,1.5,1.4,1.4,1.4,1.4,1.4,1.4,1.5,1.4
                       n=12 mean=1.30 median=1.40 min=0.00 max=1.50
CGEventTap（改之后）: %CPU samples=0.0,0.7,0.8,0.9,0.9,0.8,1.0,0.9,0.9,0.8,0.9,0.9
                       n=12 mean=0.79 median=0.90 min=0.00 max=1.00
```

中位数降低约 36%；剩余开销来自 WebView 与机器上其他进程，不再有 40 Hz 的
主线程唤醒。原始输出与脚本：
[`cpu-before.txt`](evidence/macos/cpu-before.txt)、
[`cpu-after.txt`](evidence/macos/cpu-after.txt)、
[`collect-cpu.sh`](evidence/macos/collect-cpu.sh)。

#### 进出岛体的即时点击竞态

用 `move.swift` 发出真实顺序的 `MouseMoved`，紧跟 `raceclick.swift` 的
down/up（两者之间没有人为 sleep）：

```text
$ # A: 从 (580,45) 岛体外快速移入 (620,70)，立刻点“岛”按钮
$ swift docs/evidence/macos/move.swift 580 45
$ swift docs/evidence/macos/move.swift 620 70
$ swift docs/evidence/macos/raceclick.swift 620 70
RACE_CLICK 620.0,70.0
# 随后 AX hit = AXButton title="收起列表"：第一下就生效，没有被吞

$ # B: 从 (620,70) 岛体内快速移出到 (580,45) Chrome 地址栏，立刻点击
$ swift docs/evidence/macos/move.swift 620 70
$ swift docs/evidence/macos/move.swift 580 45
$ swift docs/evidence/macos/raceclick.swift 580 45
RACE_CLICK 580.0,45.0
$ swift docs/evidence/macos/axhit.swift 580 45
pid=56677                         # Google Chrome，下面应用收到
# 岛按钮仍是“收起列表”，说明这次外部点击没改动岛状态
```

完整原文：[`evidence/macos/hit-region-races.txt`](evidence/macos/hit-region-races.txt)。

#### tap 权限与静默禁用

未授权时 `AXIsProcessTrusted()=false`，但 `CGEventTapCreate` 仍可能返回非 NULL，
事件静默丢失且不弹窗（独立 probe bundle 实测）。应用在启动时检查信任状态；
未授权/tap 创建失败都进入安全模式：全窗透传 + Tray 菜单提示
“缺少输入监视权限：岛暂不可点击”，授权后需重启。强制未授权后，岛内
`(700,75)` 的 AX hit 落到 Chrome（pid 56677），不再是隐形挡板。
原始日志：[`evidence/macos/permission-matrix.txt`](evidence/macos/permission-matrix.txt)、
[`evidence/macos/permission-denied-forced.txt`](evidence/macos/permission-denied-forced.txt)。
本次未用 System Settings UI 手动撤销已授权应用，用未授权 bundle + `tccutil reset`
得到等价状态，如实记录。

tap 的 out-of-band `TapDisabledByTimeout` / `TapDisabledByUserInput` 在回调里
`CGEventTapEnable(port,true)` 自恢复。用 `CGEventTapEnable(port,false)` 造禁用后
经同一回调恢复：`disabled=true recovered=true count=1`；随后系统真的送来一次
`TapDisabledByUserInput` 也自动恢复。原文：
[`evidence/macos/tap-recovery.txt`](evidence/macos/tap-recovery.txt)。

CPU 粗拆：tap 正常 median=0.90、无 tap 安全模式 median=0.60，差值约 0.3pp
只是上界估计；两次独立运行噪声较大，无法把 WebView 与 tap 精确拆开。
原文：[`evidence/macos/cpu-notap.txt`](evidence/macos/cpu-notap.txt)。

**全窗强制穿透的命令仍只是接口，产品触发策略未定。**
`invoke("set_click_through", { ignore: bool })` 没有任何 UI 调用方；
它曾在临时插桩里验证过 `ignore=true` 命中 Chrome、`false` 回到岛、开→关可逆，
插桩已删除并重建。不要把“身体外自动透传”和“整窗强制穿透开关”混为一谈：
[`evidence/macos/click-through.txt`](evidence/macos/click-through.txt)。

### 3.5 跨 Space / 全屏 / 刘海避让

- 全屏 Safari：**PASS**，见 3.2。
- 两个普通 Space 之间切换：**未验证/做不到**。本机当前只有一个普通 Space；
  `Ctrl+Right`（`swift docs/evidence/macos/keys.swift 124 control`）前后
  `CGWindowListCopyWindowInfo` 的窗口号、窗口集合和 `onscreen` 状态完全相同
  （只列出了同一个 Space 的 Chrome/岛窗口），说明切换没有生成另一个 Space，
  因此拿不到“切换前/后分别在两个普通 Space 看到岛”的对照证据。
  这里只能验 Safari 全屏 Space；后续补测需要一台至少有两个普通 Space 的 Mac，
  在 Space A 和 Space B 分别采样 `CGWindowListCopyWindowInfo` 并截图，
  再检验遍历 Space 时岛仍为 `layer=3`、`onscreen=true`。
  不宣称“所有普通 Space 已实测”。
- 刘海/挖孔避让：**代码已实现，本机无法实测**。`apply_layout` 取
  `max(NSScreen.safeAreaInsets.top, 菜单栏高度)`；本机 `safeAreaInsets.top = 0`、
  无刘海/挖孔，因此没有可避让的区域。需要有刘海的 Mac 真机把岛放在刘海下方截图确认。

## 4. 未签名首启 / Gatekeeper（实际做法）

打包产物未做 Developer ID 签名和 notarization：
`codesign -dv` 显示 `Signature=adhoc`、`TeamIdentifier=not set`；
`spctl --assess --type execute --verbose=4` 返回
`code has no resources but signature indicates they must be present`。
长期分发必须签名 + notarize；本机自用先这样处理（没有装到 `/Applications`）：

```bash
# 从 dmg 挂载后把 Floating.app 拷到任意目录，然后：
xattr -dr com.apple.quarantine /path/to/Floating.app
open /path/to/Floating.app
# 若仍被拦：右键 app -> Open，或 System Settings -> Privacy & Security -> Open Anyway
```

本机诚实结论：用 `xattr -w com.apple.quarantine '0083;...'` 模拟下载后，
`spctl --status` 为 `assessments enabled`，但 `open` 返回 0 且进程被 App Translocated，
50 秒内未出现窗口——**没能在本机复现“被 Gatekeeper 拦截”的弹窗**；
因此不写“已实测拦截”。删除 quarantine 后 `open` 返回 0，岛窗口出现在
`x=574,y=38,260x56`。原始输出：
[`evidence/macos/gatekeeper.txt`](evidence/macos/gatekeeper.txt)。

## 5. 与 Windows 的差异

| 维度 | Windows（已实测） | macOS（本轮） |
| --- | --- | --- |
| 不激活 | `WS_EX_NOACTIVATE \| WS_EX_TOOLWINDOW` | 真 `NSPanel` 子类：`nonactivatingPanel`、`canBecomeKey/canBecomeMain=false`；Tauri NSWindow 隐藏 |
| 置顶 | `set_always_on_top(true)` | `NSFloatingWindowLevel`，all-Spaces + fullscreen auxiliary |
| 点击穿透 | Tauri `set_ignore_cursor_events`，依赖 `WS_EX_TRANSPARENT + WS_EX_LAYERED` | 岛体外自动透传（`hitTest:` + 指针轮询）；全窗强制穿透仍是同一原生命令，但 UI 未接 |
| 定位 | 物理像素 + `monitor.work_area()` + `TOP_MARGIN=16` | 逻辑点 = 物理常量 / `backingScaleFactor`，顶部取菜单栏与 `safeAreaInsets.top` 的较大值 |
| 多屏/DPI | 单屏同 DPI 已验；切缩放、真双屏未验 | 本机单屏 @2x；多显示器未验 |
| 刘海 | 不适用 | 代码已做 safe area，本机无刘海无法实测 |

`spikes/window-layer/` 里 Windows 的数字是拿**整个窗口矩形**测出来的。
命中区域改成“岛体内/岛体外”之后，“透明、置顶、不抢焦点”的结论不受影响；
但那里关于点击穿透的适用范围必须按新命中区域重述：它验证的是整窗开关，
不是 macOS 现在的身体命中策略，两份文档不能互相当成同一条结论。

`window_layer.rs` 是两条线共用文件；本轮 macOS 侧编译、构建与实测不能替代
Windows 对 `#[cfg(windows)]` 分支的验证。本机只装了 Command Line Tools，
无法在这里检查 MSVC 目标；Windows 机器须另行 `cargo check -p floating-desktop`
才算 Windows 分支通过，本轮没有尝试交叉编译。

不改 `crates/core`、`adapters/**`、`STATUS.md`；Windows 分支代码保持原样。
