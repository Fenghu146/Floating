# Claude Code → Floating 适配器

把 Claude Code 的 8 个 hook 事件翻译成统一事件，经本地 socket 送进 Core；`PermissionRequest`
同步等待岛上决策，再把 `hookSpecificOutput.decision` 回给 Claude Code。

## 安装

```powershell
node adapters/claude-code/src/install-hooks.mjs install
node adapters/claude-code/src/install-hooks.mjs status
```

安装器只改 `~/.claude/settings.json`：给 8 个事件各追加一个带指纹
`floating-claude-code-adapter-v1` 的 hook 组，其他 hook（包括 Orca）原样保留。
改文件前先把原文件复制到 `settings.json.floating-backup-<时间>-<SHA前12位>`，并在
`~/.claude/floating-adapter-install.json` 记录原 SHA256、字节数、备份路径和装后 SHA256。
重复安装只打印 `SKIP already installed`，不会覆盖原始 SHA。

```powershell
node adapters/claude-code/src/install-hooks.mjs uninstall
```

只要装后没有被别人改过，卸载直接把备份字节写回，SHA256 恢复到安装前；否则只删指纹条目，
并打印 `WARN`，不覆盖别人的改动。

## 事件与决策

| Hook | 统一事件 |
| --- | --- |
| `SessionStart` | `idle` / `none` |
| `UserPromptSubmit` | `working` / `none`，默认不把 prompt 正文送过 socket |
| `PreToolUse` | `working` / `none` |
| `PermissionRequest` | `waiting` / `blocking`，90s deadline，3 个动作 |
| `PostToolUse` | `completed` / `notify` |
| `Notification` | `completed` / `notify` |
| `Stop` | `completed` / `notify` |
| `SubagentStop` | `completed` / `notify` |

决策映射：`allow` → `behavior: "allow"`；`scope: session` → `updatedPermissions` 写
`destination: "session"`，`scope: always` → `destination: "localSettings"`；`modify` →
合并后的 `updatedInput` 对象；`deny` → `message` 与可选 `interrupt`。
所有失败路径（超时、Core 不在、解析失败、非 `decided` 信封、未知 behavior）一律输出 0 字节，
让 Claude Code 自己弹提示或按自己的策略处理。

## 显式开关

- `FLOATING_CLAUDE_CAPTURE_PROMPT=1`：才把 `UserPromptSubmit` 的 prompt 正文放进事件字段。
- `FLOATING_AUDIT_CAPTURE_PROMPT=1`：Core 才把 prompt 字段写进审计 JSONL。两者都不开就不落盘。
- `FLOATING_CLAUDE_LOG`：适配器日志路径，默认 `~/.floating/claude-code-adapter.log`。
- `FLOATING_SOCKET`：覆盖本地 socket；Windows 默认 `\\.\pipe\floating-<USERNAME>`。

测试：`npm run test --workspace @floating/adapter-claude-code`（20 项，含 0 字节回退与安装器还原）。
