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

## 待验（不得写成已验证）

| 项 | 状态 | 原因 |
| --- | --- | --- |
| 透明置顶窗不抢焦点 | 待验 | 需要 Windows/macOS 真实桌面 |
| 点击穿透 | 待验 | 需要 Windows/macOS 真实桌面 |
| 多屏 DPI 切换 | 待验 | 需要多显示器环境 |
| Windows 命名管道往返 | 待验 | 本 orb 只有 Unix socket；代码有 cfg(windows) 分支但未在 Windows 编译 |
| macOS `NSPanel` / 刘海避让 | 待验 | 尚未实现平台专用窗口层 |
| Amp 插件真实 `amp.on` 回调 | 待验 | 本 orb 没有 Amp 运行时；只做了 TS 编译与协议客户端测试 |
| Pi 扩展真实生命周期钩子 | 待验 | 本 orb 没有 Pi 运行时；只接入了方案列出的 7 个钩子，不是全部 19 个 |
| Windows/macOS 安装包 | 待验 | 本机只产出 Linux `.deb` |

## 已知缺口

- 高风险按住 800ms、L2/L3 界面交互尚未在浏览器里逐态截图验证（M1 进行中）。
- 审计日志（30 天保留、导出）尚未实现。
- 永久授权写回各工具自己的 allow 规则尚未实现；协议里预留了 `scope: always`。
- 浏览器、Claude Code、Codex、Gemini 适配器尚未开始。
- 未推送、未打 tag、未发版。按 AGENTS.md，这些动作和远端删除、force-push 必须先问人。
