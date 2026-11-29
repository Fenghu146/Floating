# AGENTS.md

## 项目边界

Floating 是自用桌面信息岛（Tauri 2 + React + Rust）。三条不可动摇：

1. 状态机与仲裁在 Rust Core；UI 只渲染 Core 下发的 display-ready 快照，不做仲裁。
2. 所有信息源翻译成同一套统一事件，经本地 socket 以 NDJSON 送入 Core。
3. 审批可以代批，但高风险任务必须拦截；任何异常（超时、Core 崩溃、管道断开、解析失败）都必须回退到工具自己的原生提示，绝不静默放行。

`crates/protocol/*.schema.json` 是事件与决策信封的唯一真源。Rust 与 TypeScript 类型由它生成，不手改生成物。

## 开发约定

- Commit message 用英文祈使句，说明做了什么；例如 `Add priority arbiter tests`。
- 一个分支一个 worktree；已推送的提交不改写历史。
- 合并后提交前必须扫一遍冲突标记：`rg -n '<<<<<<<|=======|>>>>>>>'`（或 `grep -n`），确认没有标记残留再提交。冲突标记进过 main 一次，Green 那条线的 `docs/compatibility.md` 也栽过。
- 数字必须实测。报告结果要给出命令原文、字节数、测试输出和 SHA，不只说“通过了”。
- 新断言要先验证它会失败，再写实现让它通过；保留失败证据。
- 只有 FAIL 影响退出码；skip 必须显式打印（例如 `SKIP ...`），不能静默略过。
- 打 tag、发版、删远端分支、force-push 一律停下来问人。推送、开 PR、发版等外部动作也必须先得到明确授权。

## 验证边界

当前开发环境是 Linux orb。可在这里验证：编译、单元测试、假源端到端往返与延迟、Linux 上的界面截图。Windows/macOS 的透明置顶不抢焦点、点击穿透、多屏 DPI 必须在对应机器实测；未完成前在 `STATUS.md` 标为“待验”，不得写成已验证。

## 工作顺序

先读 `docs/design.md` 与 `STATUS.md`。修改核心逻辑时同步更新相关测试和状态记录；生成物通过 `crates/protocol/generate.sh` 重建。
