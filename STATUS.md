# STATUS

日期：2026-11-29。原 M0/M1 开发环境：Linux orb（x86_64，Rust 1.100.1，Node 26.13.1）；本轮真机环境：Windows runner（x86_64，Rust 1.99.0，Node 24.22.1）。当前分支：`main`（已推送，HEAD 以 `git rev-parse HEAD` 为准）。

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
单屏同 DPI：已验证（requested (900,400) -> physical rect 900,400 744x192；scale_factor=2，无拉伸）
单屏切换缩放：待验（不为此交互式注销；注册表 LogPixels 改动未生效且已还原）
真双屏：待验（本机只有 \\.\DISPLAY1，3200x2000 @192 DPI）
Windows 命名管道 P95：508us，n=50，min=186us，median=299us，max=2356us；orb 假源 P95=535us
```

真实适配器（临时装在个人配置目录，验证后由 `scripts/uninstall-adapters.ps1` 移除）：

```text
Amp 事件到达 + 点“允许一次”后继续：PASS（stdout 含 AMP_E2E_OK；approval behavior=allow）
Pi 事件到达 + 点“允许一次”后继续：PASS（stdout 含 PI_E2E_OK；approval elapsed_ms=767）
Core 被杀后的回退：PASS（Amp/Pi 均 elapsed_ms=0 behavior=FALLBACK，CLI 自行继续，无挂死/崩溃）
Amp 原生回退补验：把 Orca 插件临时移开后，amp plugins list 只剩 floating-island.ts；杀掉 Core 再触发 tool.call，日志 `behavior=FALLBACK elapsed_ms=1`，Amp stdout 含 AMP_NATIVE_FALLBACK_OK。--execute 非交互模式下 Amp 没有弹原生提示，而是按自己的策略继续；去掉我们插件的对照运行同样执行了 AMP_CONTROL_NO_PLUGIN_OK，证明不是我们的插件静默放行。Orca 已放回，SHA256 仍为 FAAC4B0AECBFE0A2BCE911B40883ED008C0D4CCEEB8B1C895C2636BD783D418B。
高风险拦截：PASS（rm -rf 卡片只有“跳到源窗口处理”与“按住 800ms 确认”，UIA 查无“允许一次”）
```

## M1 切片：渲染层跑通（已完成，不再扩范围）

### 补测的两个数字

命令：`./scripts/baseline.sh 10`（预热 3s 后空闲 10s）。

```text
DESKTOP_IDLE_AFTER_WARMUP_S=3 IDLE_S=10
DESKTOP_IDLE_RSS_START_KB=456112 RSS_END_KB=457864
DESKTOP_PROCESS pid=327202 comm=floating-deskto rss_kb=161052
DESKTOP_PROCESS pid=327265 comm=WebKitNetworkPr rss_kb=51928
DESKTOP_PROCESS pid=327287 comm=WebKitWebProces rss_kb=244876
```

即约 446MiB 拆成：主进程 161052 kB、WebKitNetworkProcess 51928 kB、WebKitWebProcess 244876 kB；采样时刻是启动后 13s（3s 预热 + 10s 空闲）。

延迟拆分（同一命令，n=20）：

```text
SOURCE_TS_TO_SNAPSHOT n=20 min_us=7000 median_us=7000 p95_us=8000 max_us=9000
TRANSPORT_BRIDGE_TO_CORE n=20 min_us=127 median_us=147 p95_us=193 max_us=205
INGEST_TO_SNAPSHOT n=20 min_us=40 median_us=76 p95_us=130 max_us=238
PUBLISH_TRIGGER publish_trigger=ingest snapshot_push_interval_ms=200
SNAPSHOT_POLL_ON_EVENT_PATH_US=0 (ingest publishes immediately; 200ms tick is for expiry only)
```

结论：之前 5–8ms 的 `source_ts → snapshot` 主要来自“事件 ts 先生成、再启动 bridge 进程”的启动开销和毫秒时间戳粒度；真正链路是 193µs（socket 传输）+ 130µs（Core 处理与快照广播）P95。快照推送轮询在这条路径上占 **0µs**：ingest 直接触发广播，200ms tick 只处理 transient 过期。最终 GPU 绘制仍未插桩。

### 逐态截图（Linux Chromium 渲染 React 快照，不是原生窗口）

- 全空闲：`.amp/in/artifacts/m1-idle.png`
- 一个区运行：`.amp/in/artifacts/m1-working.png`
- 一个区等审批：`.amp/in/artifacts/m1-approval-full.png`
- 放不下降级成 `+1`：`.amp/in/artifacts/m1-overflow.png`
- 额外：高风险拦截 `.amp/in/artifacts/m1-high-risk-full.png`，L1 展开 `.amp/in/artifacts/m1-expanded-l1.png`

交互断言：普通审批卡点“允许一次”后 `.approval-card` 数量 0；高风险卡没有 `decide-allow_once` 按钮（count 0），按住 800ms 后卡片数量 0。

最后四处语义修正已复验：全空闲主色点与分区点均为中性灰（`rgb(92, 98, 114)`）；卡片徽标改为“详情”、按钮改为“打开源窗口”；`命中规则` 只保留一行，命令字段完整可复制；高风险卡主按钮是“跳到源窗口处理”，按住确认降为次按钮。复验截图覆盖了空闲、审批与高风险三态。

### 文件边界与本机依赖

窗口层归 D:\Amp 那条线；接口写在 `docs/window-layer-interface.md`。置顶不抢焦点、点击穿透、多屏 DPI、Windows named pipe、macOS `NSPanel` 全部标为 **依赖本机验证**，本 orb 没有把它们当成通过。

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

- M1 切片到此为止；L3“打开源窗口”在 Linux 上只是 best-effort，真机行为依赖窗口层。
- 审计日志（30 天保留、导出）尚未实现。
- 永久授权写回各工具自己的 allow 规则尚未实现；协议里预留了 `scope: always`。
- 浏览器、Claude Code、Codex、Gemini 适配器尚未开始。
- M0 合并 `b308a3c`、M1 合并 `f9f9a21`、窗口层与真机验证 `d11e3cd` 均已推送到 GitHub `Fenghu146/Floating`；当前 HEAD 以 `git rev-parse HEAD` 为准（本次修正的 SHA 见回信）。未打 tag、未发版。按 AGENTS.md，打 tag、发版、远端删除和 force-push 必须先问人。
