# STATUS

日期：2026-11-29。开发环境：Linux orb（x86_64，Rust 1.100.1，Node 26.13.1）。分支：`feat/m0-island`，未推送。

## M0：骨架 + 端到端往返 + 基线数字（已完成）

### 先红后绿证据

新断言先写过失败版本，证据保存在 `.amp/in/orb-backup/`：

```text
$ source ~/.cargo/env && cargo test -p floating-core --test core_behavior
test result: FAILED. 0 passed; 8 failed; 0 ignored; 0 measured; 0 filtered out

$ npm run test --workspace @floating/protocol-client
✖ returns a decided envelope
ℹ pass 2
ℹ fail 1
```

实现后：

```text
$ source ~/.cargo/env && cargo test -p floating-protocol -p floating-core -p floating-bridge
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out   # core_behavior
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out   # protocol roundtrip

$ npm test
ℹ tests 3
ℹ pass 3
ℹ fail 0
ℹ skipped 0

$ source ~/.cargo/env && cargo check -p floating-desktop
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.84s
```

### 构建体积

命令：`source ~/.cargo/env && cargo build --release -p floating-core -p floating-bridge -p floating-desktop`，`cd apps/desktop && npm exec -- tauri build --bundles deb`。

```text
2122760 target/release/island-core
1829224 target/release/island-bridge
13074088 target/release/floating-desktop
3601358 target/release/bundle/deb/Floating_0.1.0_amd64.deb
```

### 假 CLI 往返与回退

命令：`FLOATING_BIN_DIR=/home/user/workspace/repo/target/release ./scripts/e2e-roundtrip.sh 50`。

```text
PASS decisions 50/50
SAMPLES n=50 min_us=167 median_us=283 p95_us=535 max_us=1997
FALLBACK stdout_bytes=0 exit=2 stderr=FALLBACK: transport error: Connection refused (os error 111); source must use its native prompt
PASS timeout fallback returns no decision
TIMEOUT stdout_bytes=0 exit=2 stderr=FALLBACK: no decision; source must use its native prompt
PASS bridge timeout returns no decision
```

超时与 Core 崩溃路径都不向工具返回决策；stdout 为 0 字节。

### 空闲资源与事件延迟

命令：`./scripts/baseline.sh 10`。

```text
BYTES
2122760 island-core
1829224 island-bridge
13074088 floating-desktop
3601358 Floating_0.1.0_amd64.deb

CORE_IDLE_10S
  User time (seconds): 0.01
  System time (seconds): 0.00
  Percent of CPU this job got: 0%
  Maximum resident set size (kbytes): 3832

COMMAND xvfb-run -a target/release/floating-desktop (sample app + WebKit process tree)
DESKTOP_IDLE_PIDS=290561 290624 290646
DESKTOP_IDLE_RSS_START_KB=456212 RSS_END_KB=457448
DESKTOP_IDLE_CPU_TICKS=11 CPU_PERCENT=1.10

EVENT_TO_SNAPSHOT n=20 min_us=5000 median_us=6000 p95_us=7000 max_us=8000
NOTE event_to_snapshot_us is ingest -> Core snapshot broadcast; final GPU paint is not instrumented.
```

桌面空闲内存约 446 MiB（app + 两个 WebKit 子进程），高于方案里的 <120MB 目标；这是 Linux WebKit 的实测值，不代表 Windows/macOS 的 WRY 表现。事件到显示只量到 Core 快照广播，最终 GPU 绘制未插桩。

## Windows 真机补验（2026-11-29，Fenghu146/Floating main）

窗口层 spike 先在新目录 `spikes/window-layer/` 验证，随后把同一套原生逻辑落到
`apps/desktop/src-tauri/src/window_layer.rs`。

```text
透明 + 置顶：PASS（evidence/06-transparent-topmost-crop.png，WS_EX_TOPMOST=true）
不抢焦点：PASS（点击前后前台均为 chrome hwnd=0x60AAE pid=29764；岛按钮 click 事件落盘）
点击穿透：PASS（Tauri set_ignore_cursor_events 后浏览器标题 BG_CLICK_0 -> BG_CLICK_1；单加 WS_EX_TRANSPARENT 无效）
单屏定位：PASS（requested (900,400) -> physical rect 900,400 744x192；scale_factor=2，无拉伸）
单屏切换缩放：未验证（GetDpiForMonitor 保持 192 DPI；注册表 LogPixels 改动未生效且已还原）
真双屏不同缩放：未验证（本机只有 \\.\DISPLAY1，3200x2000 @192 DPI）
Windows 命名管道 P95：508us，n=50，min=186us，median=299us，max=2356us；orb 假源 P95=535us
```

真实适配器（临时装在个人配置目录，验证后由 `scripts/uninstall-adapters.ps1` 移除）：

```text
Amp 事件到达 + 点“允许一次”后继续：PASS（stdout 含 AMP_E2E_OK；approval behavior=allow）
Pi 事件到达 + 点“允许一次”后继续：PASS（stdout 含 PI_E2E_OK；approval elapsed_ms=767）
Core 被杀后的回退：PASS（Amp/Pi 均 elapsed_ms=0 behavior=FALLBACK，CLI 自行继续，无挂死/崩溃）
高风险拦截：PASS（rm -rf 卡片只有“跳到源窗口处理”与“按住 800ms 确认”，UIA 查无“允许一次”）
```

## 待验（不得写成已验证）

| 项 | 状态 | 原因 |
| --- | --- | --- |
| 透明置顶窗不抢焦点 | Windows 已验 / macOS 待验 | 见上方 Windows 补验；macOS 需要真机 |
| 点击穿透 | Windows 已验 / macOS 待验 | 见上方 Windows 补验；macOS 需要真机 |
| 多屏 DPI 切换 | 待验 | 单屏切换缩放未生效；真双屏不存在 |
| Windows 命名管道往返 | 已验 | 本机 n=50 P95=508us；真实 Amp/Pi 事件也走同一管道 |
| macOS `NSPanel` / 刘海避让 | 待验 | 仅做了 NSWindow 非 key / 全 Space 尽力实现，未验 |
| Amp 插件真实 `amp.on` 回调 | 已验（Windows） | 事件、代批、回退、高风险拦截均有原文日志 |
| Pi 扩展真实生命周期钩子 | 已验（7 个钩子，Windows） | 其余 12 个钩子未接 |
| Windows/macOS 安装包 | 待验 | 本机只产出 Linux `.deb` |

## 已知缺口

- 高风险按住 800ms、L2/L3 界面交互尚未在浏览器里逐态截图验证（M1 进行中）。
- 审计日志（30 天保留、导出）尚未实现。
- 永久授权写回各工具自己的 allow 规则尚未实现；协议里预留了 `scope: always`。
- 浏览器、Claude Code、Codex、Gemini 适配器尚未开始。
- M0 合并已推送（`b308a3c`）；本轮窗口层/文档/验证脚本尚未推送。未打 tag、未发版。按 AGENTS.md，这些动作和远端删除、force-push 必须先问人。
