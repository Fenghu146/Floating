# 窗口层接口（交给 D:\Amp 那条线）

文件边界：本文件只描述接口。`apps/desktop` 的窗口层——窗口创建、置顶层级、不抢焦点、点击穿透、多屏 DPI、Windows 命名管道、macOS `NSPanel`——归另一条线实现；React 渲染层（`apps/desktop/src/**`）、`crates/*`、`adapters/*`、`scripts/*` 归本线。现有 `src-tauri/` 文件只是让 Linux orb 能编译截图的临时脚手架，不视为窗口层验收结果。

## 数据契约

- `crates/protocol/schemas/snapshot.schema.json` 是快照唯一真源；TS 生成物在 `apps/desktop/src/generated.ts`。
- Core 通过 Tauri event `snapshot` 推送 `IslandSnapshot`。UI 启动时调用 `get_snapshot` 获取当前快照。
- UI 只发意图，不做仲裁：`decide { eventId, actionId, confirmedHighRisk }`，以及 `hover`、`leave`、`expand`、`collapse`、`suppress { suppressed }`、`open_source { source }`。
- 高风险卡：Core 拒绝未确认的 allow/modify；UI 提供 800ms 长按与“跳到源窗口处理”，不允许单击通过。窗口层不要替 UI 做审批决策。

## 窗口层必须实现、且只能由本机验证

| 项 | 交给窗口层的动作 | 验证条件 |
| --- | --- | --- |
| 透明置顶不抢焦点 | 创建无边框透明窗口，置顶但不调用激活；Windows `WS_EX_NOACTIVATE`，macOS `NSPanel` + `nonactivatingPanel` | 在 Windows/macOS 真机确认不抢前台焦点 |
| 点击穿透 | 提供可切换的 hit-test 策略，命中卡片时接收输入，其余区域穿透 | 真机鼠标/触控板实测 |
| 多屏 DPI | 按当前显示器缩放，跨屏移动时重算位置与尺寸 | 多显示器环境实测 |
| 本地传输 | Windows named pipe 与 Core `transport.rs` 的 `\\.\pipe\floating-<user>` 对齐；Unix socket 已在此环境跑通 | Windows 上跑 `scripts/e2e-roundtrip.sh` |
| macOS 刘海避让 | `safeAreaInsets` / `NSPanel` 布局避让物理刘海 | 带刘海 Mac 实测 |

这些项在当前 Linux orb 一律标“依赖本机验证”，不得以编译通过或 Linux 截图代替。

## 不支持的跨线改动

窗口层可以改 `apps/desktop/src-tauri/**` 和 Tauri 配置，但不要改 `apps/desktop/src/**` 的快照解释方式；需要新字段时先在 `crates/protocol/schemas/` 加 Schema，再跑 `crates/protocol/generate.sh`，由本线同步 UI。
