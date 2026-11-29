# Floating 设计文档

本文件把[原始调研与方案](https://ampcode.com/artifacts/aeaf0d60-74e2-4eec-9205-ab4540fcccd0)（artifact revision 2）整理成仓库内的实现依据。产品定位：**给自己用的轻量桌面信息岛**，把浏览器、Amp、Pi 与其他 AI 工具的进度和审批收进屏幕顶部一条常驻小岛，减少窗口切换。Windows + macOS 双端，完全开源，自用不做账号、云端、多用户和权限系统。

## 1. 不可动摇的边界

1. Rust Core 拥有状态机与仲裁；UI 是纯投影，只渲染 Core 下发的 display-ready 快照。
2. 所有信息源先翻译为同一套统一事件，再经本地 socket 以 NDJSON 送入 Core；`crates/protocol` 的 JSON Schema 是唯一真源。
3. 审批可代批，但高风险任务必须拦截。超时、Core 崩溃、管道断开、决策信封解析失败等任何异常，都返回“无决策”，让工具走自己的原生提示；绝不静默放行。

## 2. 三层架构

```
信息源适配器                     本地 socket / NDJSON          Rust Core               快照差分
amp-plugin  pi-extension  ─────────────────────────────▶  ingest → zones → arbiter ─────────▶ Tauri Shell
browser-ext  hook bridges                              approval → store              透明置顶窗 / 托盘
```

- `crates/protocol`：事件与决策信封 Schema、生成的 Rust/TS 类型。
- `crates/core`：ingest、分区归并、优先级仲裁、显示状态机、审批路由、审计日志。
- `crates/bridge`：把 hook / CLI 的原始载荷翻译为统一事件，同步等待一个决策信封。
- `apps/desktop`：Tauri 2 外壳、透明置顶窗、托盘、React 渲染。
- `adapters/amp`、`adapters/pi`：插件侧协议客户端与生命周期事件翻译。

平台分叉只有两处：本地传输（Unix socket / Windows named pipe）和窗口层（Windows 无边框 + `WS_EX_NOACTIVATE`；macOS `NSPanel` + `nonactivatingPanel` + 跨 Space + 避让刘海）。Core 与 UI 共用。

## 3. 统一事件与决策

事件信封：`v`、`id`、`ts`、`source{kind,sessionId,zone,label}`、`phase`、`attention`、`title`、`detail`、`fields[]`、`risk{level,reasons}`、`actions[]`、`deadline`。

- `phase ∈ {idle, working, waiting, completed, error}`
- `attention ∈ {none, notify, blocking}`
- `actions[].reply` 由适配器翻译回各工具的原生格式；Core 只决定选了哪一项。

决策信封：`v`、`eventId`、`sessionId`、`actionId`、`reply`、`decidedAt`，另有 `outcome` 表示 `decided` / `timeout` / `unavailable` / `invalid`。桥接层拿到非 `decided` 或解析失败时，不向工具返回任何决策。

## 4. 分区与四级详略

四个固定分区：浏览器、Amp、Pi、其他 AI 工具。每区头部为 `图标 + 名称 + 状态点 + 计数`，空闲时收成一个点。收起态默认 240pt，最多并排 3 个区，第 4 个起合并为 `+N`；展开态按区纵向排列，每区默认 2 条，超出折叠为 `+N 条`。**放不下就降级，不加宽。**

| 级 | 形态 | 触发 | 上限 |
| --- | --- | --- | --- |
| L0 | 色点 / 数字徽标 | 常驻 | 1 个字符 |
| L1 | 单行：源 + 当前动作 + 耗时 | 展开态列表行 | 80 字，超出省略 |
| L2 | 卡片：字段表 + 动作按钮 | 点 L1，或自动浮出的完成/阻断 | 6 字段、≤3 动作（Claude Code 需要 4 个授权动作时按钮换行） |
| L3 | 跳转源窗口 | 卡片“打开”或双击行 | — |

命中 L2 必须有可执行动作或可读结论；纯进度不配 L2。

## 5. 显示状态机

| 状态 | 进入 | 让出 | 默认时长 |
| --- | --- | --- | --- |
| `collapsed` | 默认 | 任何浮出事件 | 常驻 |
| `peek` | 悬停 / 快捷键 | 移开 150ms / 点击 | 悬停 500ms 后 |
| `transient` | 完成、失败、额度重置 | 到时或交互 | 完成 5s / 错误 12s |
| `blocking` | `attention: blocking` | 处理、超时回退、源会话消失 | 不自动消失 |
| `list` | 手动展开 | 外部点击 / Esc | 用户控制 |

优先级：`blocking > error > 未读完成 > working > 常驻`；同级按等待时长升序。同一 `sessionId` 只占一格。硬规则：从不 `focus()`；全屏 / 免打扰时只留 `collapsed` 状态点；审批卡不进 `transient`，且不被覆盖。

节奏常量沿用参考项目的实测手感：悬停展开 500ms、移开收起 150ms、完成停留 5s、错误停留 12s、详情卡最小停留 1s、外部点击保护 300ms、工具详情残留 2s、消息预览最小 1.6s、紧凑标题 28 字 / 详情 120 字、活动行 ≤3、完成条目保留 24h、未读错误保留 4h。三色语义：运行中橙、等你处理青、未读完成绿。

## 6. 信息源接入

| 源 | 通道 | 能拿到 | 能代批 |
| --- | --- | --- | --- |
| Amp | 插件 `amp.on(...)` | `session.start` / `agent.start` / `tool.call` / `tool.result` / `agent.end` | 能：`allow` / `reject-and-continue` / `modify` / `synthesize` |
| Pi | 扩展 `~/.pi/agent/extensions/`，生命周期钩子 | `tool_execution_start` / `tool_call` / `tool_result` / `turn_end` / `agent_end` / `session_start` 等 | 能：`tool_call` 可阻断或改写入参 |
| 浏览器 | 扩展 + native messaging | 下载进度、网页 AI 会话生成中状态 | 不能 |
| Claude Code | `~/.claude/settings.json` hooks | `SessionStart` / `PreToolUse` / `PermissionRequest` / `PostToolUse` / `Notification` / `Stop` 等 | 能：`decision.behavior = allow/deny` |
| Codex | `~/.codex/hooks.json` + app-server JSON-RPC | `PreToolUse` / `PermissionRequest` / `item/*/requestApproval` | 能：`accept` / `acceptForSession` / `decline` / `cancel` |
| Gemini CLI | `~/.gemini/settings.json` 的 `BeforeTool` / `AfterTool` | 工具名 + 入参 | 只能否决 + 改参，不能替你放行 |

统一调用形态：`island-bridge --source <kind>` 或插件内同一个协议客户端：发事件 → 同步等一个决策信封 → 超时什么都不返回。Amp 插件事件不覆盖服务器端工具（如 `code_exec`、`Task`），也不在 Space / Puck 加载；Pi 扩展与 Pi 同进程同权限，只发事件、不改行为；浏览器 DOM 观察默认关闭，正式能力只认下载与主动上报。

## 7. 审批安全

1. 卡片显示命令/文件原文，折叠可截断、展开完整、可一键复制。
2. 永远显示命中规则（如 `Bash(npm run *) → ask`）。
3. 三级授权：允许一次 / 本会话 / 永久（写回工具自己的 allow 规则，不另建一套）。
4. 高风险拦截：`rm -rf`、`sudo`、`git push --force`、仓库外写入、外发网络请求、`curl | sh` 等 → 卡片标红，岛上不允许单击通过，只能“跳到源窗口处理”或按住 800ms 确认。规则表内置且可编辑。
5. 异常一律回退：超时 90s、Core 崩溃、管道断开、决策信封解析失败 → 无决策，回到原生提示。
6. 审计日志：时间、源会话、命令、决策、耗时；本地保留 30 天，可导出。

## 8. 阶段与验收

- **M0**：仓库骨架、协议生成、Core 最小逻辑、Amp/Pi 假源往返、延迟 P95、基线体积/资源量。
- **M1 MVP**：四区 + 四级详略、五态显示、审批卡与高风险拦截、托盘；Amp/Pi 并行不互相覆盖，P95 < 150ms，事件到显示 < 200ms。
- **M2**：浏览器下载/主动上报、Claude Code/Codex/Gemini 桥、通用 SDK 与 MCP server、额度成本环。
- **M3**：Windows 通知与 SMTC、插件 SDK alpha、macOS 系统源。

### 验证边界

当前开发环境是 Linux orb：能验编译、单元测试、假源端到端往返和 Linux 界面截图。Windows/macOS 的透明置顶不抢焦点、点击穿透、多屏 DPI 必须在对应机器实测，未验前在 `STATUS.md` 中保持“待验”。
