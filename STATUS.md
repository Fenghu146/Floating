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

## M2 第一片：Claude Code 适配器 + 审计日志（2026-11-29，Windows runner）

分支 `feat/claude-code-adapter`，worktree `D:/Amp/Floating-claude-code-adapter`。
真机：`claude --version` → `2.1.329 (Claude Code)`；`~/.claude/settings.json` 基线
14671 字节，SHA256 `A1FE487290BB8BF7F6E84078E36F8C81CE455C725544103D0BA04F71D6951B9F`。
Orca 的 10 组 hook 和 statusLine 全部保留，未装 Claude Code 只为测试而装——本机本来就在用。

### 先红后绿

```text
$ node --test adapters/claude-code/test/*.test.mjs       # 断言先写，实现是 stub
ℹ tests 15
ℹ pass 1
ℹ fail 14
ℹ skipped 0

$ cargo test -p floating-core --test audit_log           # 断言先写，实现是 stub
test result: FAILED. 1 passed; 5 failed; 0 ignored; 0 measured; 0 filtered out
```

失败证据：`evidence-e2e/claude-code/red-adapter.txt`、`red-audit.txt`。实现后：

```text
$ npm run test --workspace @floating/adapter-claude-code
ℹ tests 20
ℹ pass 20
ℹ fail 0
ℹ skipped 0

$ cargo test -p floating-core -p floating-protocol
audit_log: 6 passed; 0 failed
core_behavior: 8 passed; 0 failed
roundtrip: 2 passed; 0 failed
```

`SKIP` 只出现在“装前无文件/无指纹/重复安装”这类显式分支；失败数只算 FAIL。

### 真机安装与还原

```text
$ node adapters/claude-code/src/install-hooks.mjs install
BACKUP path=C:\Users\35015\.claude\settings.json.floating-backup-2026-11-29T10-33-44-760Z-a1fe487290bb bytes=14671 sha256=a1fe487290bb8bf7f6e84078e36f8c81ce455c725544103d0ba04f71d6951b9f
INSTALLED events=8 settings=C:\Users\35015\.claude\settings.json sha256=c6a05f23a3a7a4ebb75ba2e8d8e8f31ff32f3a2326a7539f7a502ca8faf02e45
装后 settings：17152 字节，SHA256 C6A05F23A3A7A4EBB75BA2E8D8E8F31FF32F3A2326A7539F7A502CA8FAF02E45

$ node adapters/claude-code/src/install-hooks.mjs uninstall
RESTORED path=C:\Users\35015\.claude\settings.json bytes=14671 sha256=a1fe487290bb8bf7f6e84078e36f8c81ce455c725544103d0ba04f71d6951b9f expected=a1fe487290bb8bf7f6e84078e36f8c81ce455c725544103d0ba04f71d6951b9f
装回：14671 字节，SHA256 A1FE487290BB8BF7F6E84078E36F8C81CE455C725544103D0BA04F71D6951B9F（与基线一致）
$ claude --version → 2.1.329 (Claude Code)；Orca hook 仍在；STATUS events=0/8
```

### 真机代批与回退

桌面内嵌 Core（不是外部 `island-core.exe`），所以先启动 Vite 与桌面，再跑 `claude -p`。
发布构建（命令 `cargo build --release -p floating-core -p floating-bridge -p floating-desktop --target-dir D:\Amp\targets\floating`）：

```text
island-core.exe   1510912 字节 SHA256 BAB8BE92B0D9F329F94A5D870D2A860890FB9FD7318C75821ACBA7151D89E9D0
island-bridge.exe 1206272 字节 SHA256 B75E50172CCA43DE359E0827119E12F5DD5BDFDDCA91A2B0C1D2244E61585C50
floating-desktop.exe 10691072 字节 SHA256 BF1DC82EBD6C83D955B5445B093B74D0EC713F60CEACE9F04BDA3D24605F8788
```

1. 卡片出现 + 岛上“允许一次”：PASS。命令原文 `claude -p --permission-mode default "Use the Bash tool to run exactly: printf CLAUDE_E2E_OK > ok.txt. Then report the raw output."`；`PENDING hook=PermissionRequest` 8.5s 后出现，UIA 看到 `允许一次 / 本会话允许 / 拒绝`，点 `允许一次` 后 hook 日志 `elapsed_ms=4216 outcome=decided behavior=allow`，`ok.txt` 13 字节内容为 `CLAUDE_E2E_OK`，claude exit 0 并继续报告结果。
2. 审计落盘：PASS。`audit-2026-11-29.jsonl` 416 字节，单行含 `command=printf CLAUDE_E2E_OK > ok.txt`、`rule=PermissionRequest(Bash) → ask`、`decision=allow`、`scope=once`、`elapsed_ms=4031`、`human=true`、`prompt=null`；`island-audit export --dir ... --out ...` 输出 `EXPORTED n=1`，导出文件也是 416 字节。
3. 杀 Core 回退：PASS。停掉桌面进程（内嵌 Core）pid 26760 后跑 `printf CLAUDE_FALLBACK_OK > fallback.txt` 的同一类命令，整轮 13.89s，hook 日志 `elapsed_ms=2 outcome=no_decision behavior=none`，`fallback.txt` 不存在，stdout 明确说命令未执行，claude exit 0、不挂死、不静默放行。注意：`-p` 非交互模式下 Claude Code 没有弹可点的原生提示，而是按自己的策略阻断；原生交互提示这条未验。
4. 高风险拦截：PASS。命令原文 `rm -rf D:/Amp/scratch/claude-e2e/throwaway`，卡片 UIA 中 `允许一次` 计数 0、`按住 800ms 确认` 1、`跳到源窗口处理` 1；hook 等满 89999ms 拿到 `outcome=no_decision`，`throwaway` 目录仍在，claude 未执行删除。按住确认的点击动作本身未验。

### 4216ms 的拆分（补测）

原 `elapsed_ms=4216` 是 hook 等决策的墙钟时间，里面主要是人找按钮的时间，不是我们的链路。补测在点击脚本发出前写了毫秒级 marker：

```text
卡片出现（PENDING）        2026-11-29T10:56:30.312Z
点击脚本发出（click_before）2026-11-29T10:56:32.124Z  → 人等 1812ms
Core 写决策（audit.ts）     2026-11-29T10:56:33.031Z  → 点击发出到决策 907ms
UIA Invoke 返回            2026-11-29T10:56:33.153Z  （调用自身 1029ms，真实点击发生在调用内部，故 907ms 是链路上限）
hook 收到决策              2026-11-29T10:56:33.137Z  → 决策到 hook 106ms
hook 总墙钟                2825ms（日志按 Date.now 粒度记 2821ms）
```

结论：我们的链路是亚秒级，4 秒是人的时间；以后报这个数必须拆开。

### 第三级授权（always）实测：未通

用假 Core 回 `allow` + `scope: always`，hook stdout 确实带
`updatedPermissions: [{type:"addRules", rules:[{toolName:"Bash", ruleContent:"printf CLAUDE_ALWAYS_OK > always.txt"}], behavior:"allow", destination:"localSettings"}]`，
第一次命令执行成功（`always.txt` 16 字节 `CLAUDE_ALWAYS_OK`）。但项目 `.claude/settings.local.json`
只有 101 字节的 `additionalDirectories`，没有 Bash allow 规则；第二次跑同一命令仍触发
`PermissionRequest`（日志计数 1→2），`always.txt` 未创建。原因见抓到的 hook 输入：Claude Code 传来的
`permission_suggestions` 只有 `addDirectories`，我们把它的 `destination` 改写成 `localSettings` 后回显，
并没有生成 `addRules`。所以“永久授权写回工具自己的 allow 规则”在 Claude Code 上**不算通**，缺口保留。

证据目录：`evidence-e2e/claude-code/`（baseline、install/uninstall、adapter.log、UIA 文本、审计 JSONL、stdout/stderr、构建与测试输出、耗时 marker、always 两次运行）。

## M2 第二片：Claude Code 永久授权 + 浏览器只读通道（2026-11-29，Windows runner）

分支 `feat/permanent-allow-and-browser`，worktree `D:/Amp/Floating-permanent-allow-and-browser`，
基线 `99874a0`。本节覆盖上一节“第三级授权（always）实测：未通”的缺口。

### 先红后绿（数字实测）

命令原文 `node --test adapters/claude-code/test/permanent.test.mjs adapters/claude-code/test/events.test.mjs`
（实现前，`permanentRules` 还不存在，且动作列表仍是 3 个）：

```text
ℹ tests 11
ℹ pass 9
ℹ fail 2
ℹ skipped 0
EXIT=1
```

证据 `evidence-e2e/permanent-allow/red-new.txt`，2874 字节，
SHA256 `c5229bc2b6dc62cb66ba50a2082da3d02d94fa8b6906f842246f4f4de2a06749`。

补上“输出重定向目标也要有 `Edit(...)` 规则”的断言后，命令原文
`node --test adapters/claude-code/test/permanent.test.mjs`（实现前）：

```text
ℹ tests 7
ℹ pass 5
ℹ fail 2
ℹ skipped 0
EXIT=1
```

证据 `evidence-e2e/permanent-allow/red-redirect.txt`，3464 字节，
SHA256 `0a8dc74af479db901fde2569aee86b8305920ff5f523ffab56f30a1904f9512b`。

实现后命令原文 `npm run test --workspace @floating/adapter-claude-code`：

```text
ℹ tests 27
ℹ pass 27
ℹ fail 0
ℹ skipped 0
EXIT=0
```

证据 `evidence-e2e/permanent-allow/green-all.txt`，2205 字节，
SHA256 `d264fa3560c96a4510f8a86e33c30c52bfc3d947fa2efbe3e57411dc24473d3d`。

### 永久授权反证（同一命令跑两次）

命令原文 `node scripts/e2e-claude-permanent.mjs`。脚本在 `%TEMP%` 建独立
`CLAUDE_CONFIG_DIR`，只从本机 `~/.claude/settings.json` 读 `env` 注入子进程，不改用户配置；
假 Core 在第一次 `PermissionRequest` 回 `allow` + `scope: always`，第二次若还请求则回 `once`
并计数。Claude 命令原文：

```text
claude -p --permission-mode default "Use the Bash tool to run exactly: printf CLAUDE_PERMANENT_OK > permanent.txt. Then report the raw output."
```

```text
RUN1 exit=0 stdout_bytes=352 stderr_bytes=81 permission_requests=1
SETTINGS path=C:\Users\35015\AppData\Local\Temp\floating-permanent-f68db5fb\work\.claude\settings.local.json bytes=134 sha256=aaf2f7c2f4d1aea32f41eda0b88d5ff8db6bebd30fa4c26cb31e8ae33ada4476
SETTINGS allow=["Bash(printf CLAUDE_PERMANENT_OK > permanent.txt)","Edit(permanent.txt)"]
RUN2 exit=0 stdout_bytes=335 stderr_bytes=81 permission_requests=0
PASS second run reused ["Bash(printf CLAUDE_PERMANENT_OK > permanent.txt)","Edit(permanent.txt)"]; permanent.txt bytes=19
EXIT=0
```

证据 `evidence-e2e/permanent-allow/e2e-run.txt`，3643 字节，
SHA256 `ab1ed5b5af0d1f626d8cc88cdf4e8bd4c8861a4282a10f061b37ea925341f254`。
反证成立：第二次同命令**没有** `PermissionRequest`，规则确实落盘。

规则构造：参数保持完整字符串；管道/&& 拆成精确子命令（不生成 `*` 通配）；
输出重定向与 `tee` 目标追加 `Edit(<目标>)`；字面 `*`、`$()`、反引号不写持久化规则。
只有点“本机永远允许”（`scope: always`）才写 localSettings；`once`/`session` 不写。

### 浏览器适配器（只读）

先红后绿：命令原文 `node --test adapters/browser/test/*.test.mjs`（实现前，模块不存在），
`evidence-e2e/browser/red.txt` 2943 字节，`ℹ tests 2 / ℹ pass 0 / ℹ fail 2 / ℹ skipped 0 / EXIT=1`。
实现后命令原文 `npm run test --workspace @floating/adapter-browser`：

```text
ℹ tests 7
ℹ pass 7
ℹ fail 0
ℹ skipped 0
EXIT=0
```

证据 `evidence-e2e/browser/green.txt`，798 字节，
SHA256 `102646eab6acdaafb4e147bdc25624c20a00e0527f5f659c93152cb7b82bc878`。

真机命令原文（品牌版 Chrome 158.0.8127.37 已忽略 `--load-extension`，改用 Chrome for Testing
`D:\Amp\scratch\browsers\chrome\win64-158.0.8127.88\chrome-win64\chrome.exe`，仍是独立 profile）：

```powershell
$env:CHROME_PATH='D:\Amp\scratch\browsers\chrome\win64-158.0.8127.88\chrome-win64\chrome.exe'
node scripts/e2e-browser.mjs
```

```text
EXTENSION_ID bgbgmlkdpmimmjnocbnhlkfcjkioilkd
SERVICE_WORKER chrome-extension://bgbgmlkdpmimmjnocbnhlkfcjkioilkd/service-worker.js
CORE kind=browser title=BROWSER_E2E_REPORT phase=working attention=notify actions=0
CORE kind=browser title=下载中：browser-e2e.txt phase=working attention=none actions=0
CORE kind=browser title=下载完成：browser-e2e.txt phase=completed attention=notify actions=0
DOWNLOAD path=...\downloads\browser-e2e.txt bytes=20
HOST_LOG bytes=1059 forwards=4
PASS browser download and postMessage report reached the island as read-only events
EXIT=0
```

证据 `evidence-e2e/browser/e2e-run.txt`，3748 字节，
SHA256 `f4c12e22f27eb0f274805833889603a89a094ec15c9e8c38b553fa2bc6130e8e`。
native host manifest 281 字节，SHA256 `969eb0aeb74a05d9a2ef08e1b7242f1dcaae5b05d0f279ebb04435a271f95d3c`。
测试结束 `taskkill /PID <pid> /T /F` 已停掉 Chrome 进程树，HKCU 注册表已还原到 `none`；
日常浏览器 profile 未触碰。

临时 profile：`C:\Users\35015\AppData\Local\Temp\floating-browser-01c556bf`。删除命令：

```powershell
Remove-Item -LiteralPath 'C:\Users\35015\AppData\Local\Temp\floating-browser-01c556bf' -Recurse -Force
```

调试中发现并修掉三处真问题：Windows 路径 ID 必须按 UTF-16LE 哈希；native host 的 `SKIP`
不能写 stdout（会污染 4 字节帧）；`chrome.downloads.onChanged.state` 是 `{current, previous}`
对象而不是字符串。浏览器事件没有 `actions`，页面写 `attention: "blocking"` 也会降级成 `notify`，没有绕过只读边界。

### 全量与 UI

`npm test`：3 + 27 + 7 = 37 项，0 FAIL、0 skipped，EXIT=0（证据 `evidence-e2e/browser/npm-test-all.txt`，
3488 字节）。`npm run build --workspace floating-desktop-ui`：32 modules，`built in 895ms`，EXIT=0
（证据 433 字节）。`cargo test -p floating-core -p floating-protocol`：audit 6 / core 8 /
roundtrip 2 全过，EXIT=0（证据 3448 字节）。

审批卡截图 `.amp/in/artifacts/claude-permanent-actions.png`，25788 字节，DOM 实测按钮
`允许一次 / 本会话允许 / 本机永远允许 / 拒绝 / 打开源窗口`；四个授权动作换行显示，没有遮挡。

## 收口：Windows 交叉验证、负向测试与真实 UIA 路径（2026-11-29）

macOS 线把共用窗口层改到 `c7c3c8a` 后，在本分支执行 `git fetch && git merge origin/main`，
无冲突（`git merge` 输出 `Merge made by the 'ort' strategy.`）。合并后 `rg -n '^(<<<<<<<|=======|>>>>>>>)'`
输出 `NO_CONFLICT_MARKERS`。

Windows 交叉验证命令原文与结果：

```text
cargo check -p floating-desktop
warning: unused import: `Manager`  (apps\desktop\src-tauri\src\window_layer.rs:3:13)
Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.65s
EXIT=0
```

证据 `evidence-e2e/browser/cargo-check-desktop-merge.txt`，1148 字节，
SHA256 `7926711284c7d9c325c662bbfbb28072f5518125de602e62ddcb7e1a38ebb3dd`。
只有既有的 `PathBuf`/`Manager` 未使用警告，无错误；MSVC 目标编译通过，macOS 的 cfg 分支没有污染 Windows 构建。

合并后全量测试：

```text
npm test        ℹ tests 3 / 27 / 7，全部 0 FAIL、0 skipped，EXIT=0
cargo test -p floating-core -p floating-protocol
                audit 6 / core 8 / roundtrip 2 全过，EXIT=0
```

证据 `npm-test-after-merge.txt` 3487 字节、`cargo-test-after-merge.txt` 3246 字节。
发布构建 `cargo build --release -p floating-desktop --target-dir D:\Amp\targets\floating` 也通过，
产物 `floating-desktop.exe` 10691072 字节，EXIT=0。

负向测试（只改参数的同前缀命令）命令原文 `node scripts/e2e-claude-permanent.mjs`：

```text
RUN2 ... permission_requests=0
RUN3 ... "Use the Bash tool to run exactly: printf CLAUDE_PERMANENT_OK > permanent2.txt..."
CORE ... PermissionRequest ... approval=true
RUN3 exit=0 stdout_bytes=143 stderr_bytes=81 permission_requests=1
PASS negative run asked once for printf CLAUDE_PERMANENT_OK > permanent2.txt; rules stayed exact
EXIT=0
```

证据 `evidence-e2e/permanent-allow/negative-run.txt`，5452 字节，
SHA256 `5d58b8ad5a310d3f109cf2ab40862831bbbe058df23f2af2e91a7ab02322fdd6`。
同前缀但参数不同的命令**仍然弹了一次** PermissionRequest，没有静默放行，规则也没有扩成前缀通配。

真实 UI 路径命令原文 `node scripts/e2e-claude-uia-permanent.mjs`：

```text
UIA_CMD powershell ... uia-click-permanent.ps1 "本机永远允许"
UIA_EXIT 0 UIA_MATCHES name=本机永远允许 count=1
UIA_FOUND name=本机永远允许 class=action secondary rect=1,579,571,246,67
UIA_INVOKED name=本机永远允许
HOOK ... outcome=decided behavior=allow
PERMANENT rules=2 destination=localSettings command=printf CLAUDE_UIA_ALWAYS_OK > uia-always.txt | uia-always.txt
SETTINGS bytes=137 sha256=4645e8ee1c3d292cecca52e9be272cdc48449bbb32447ec4b5cba96f3c0edbf7
SETTINGS allow=["Bash(printf CLAUDE_UIA_ALWAYS_OK > uia-always.txt)","Edit(uia-always.txt)"]
ARTIFACT bytes=20
PASS UIA click used the same scope=always path and wrote the same exact rules
EXIT=0
```

证据 `evidence-e2e/permanent-allow/uia-run.txt`，3296 字节，
SHA256 `5b6c18712b7c2d2f56f1cb8ec1f4de07e65143a613269d4d2c3132d28f5dbd30`；
UIA 树快照 2787 字节。按钮不是 mock：桌面从 Vite 1420 + release Tauri 外壳启动，
`chrome`-free 的原生 WebView 里真实出现四个按钮，InvokePattern 点中后走同一条 `scope: always` 决策。

README 已补日常使用提示：品牌版 Chrome 158 忽略 `--load-extension`，需用 Chrome for Testing /
Chromium，或在 `chrome://extensions` 手动“加载已解压的扩展程序”；商店版另说。

临时 profile 清理：先按用户给的命令删除
`C:\Users\35015\AppData\Local\Temp\floating-browser-01c556bf`（`BEFORE_EXISTS=True`、`AFTER_EXISTS=False`），
再把调试过程中本脚本创建的 `floating-browser-*` 全部删除，最后
`REMAINING_BROWSER_PROFILES=0`。日常浏览器配置未触碰。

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
| Claude Code 原生交互提示 | 待验 | 真机只跑了 `-p`；Core 不在时 Claude Code 按自己的策略阻断，没有可点的原生提示 |
| 高风险卡“按住 800ms 确认” | 待验 | UIA 确认按钮存在、单击通过按钮不存在；按住动作本身未点 |
| Claude Code Linux/macOS 安装器 | 待验 | 只在 Windows 真机跑了安装、代批、回退和还原 |
| Claude Code“本机永远允许”按钮真实 UIA 点击 | 已验（Windows） | Vite 1420 + release Tauri 外壳，InvokePattern 真点按钮，hook 走 `scope: always` 并写回精确规则 |
| 浏览器下载失败真机事件 | 待验 | `interrupted` 翻译有单测；真机只跑了进度与完成 |
| 品牌版 Chrome `--load-extension` | 已验不可用（158.0.8127.37） | 真机测试改用 Chrome for Testing 158.0.8127.88 + 独立 profile |

## 已知缺口

- M1 切片到此为止；L3“打开源窗口”在 Linux 上只是 best-effort，真机行为依赖窗口层。
- 审计日志已实现 30 天滚动与 `island-audit export`；Claude Code 的永久授权已按本轮反证修通（精确规则 + 重定向目标写回 `.claude/settings.local.json`）。Amp/Pi/Codex/Gemini 的永久授权写回仍未做。
- 浏览器适配器的下载进度/完成与页面主动上报已通，DOM 观察明确不做；Codex、Gemini 适配器尚未开始。Claude Code 已完成 8 个 hook 的翻译与代批回信。
- M0 合并 `b308a3c`、M1 合并 `f9f9a21`、窗口层与真机验证 `d11e3cd` 均已推送到 GitHub `Fenghu146/Floating`；当前 HEAD 以 `git rev-parse HEAD` 为准（本次修正的 SHA 见回信）。未打 tag、未发版。按 AGENTS.md，打 tag、发版、远端删除和 force-push 必须先问人。
