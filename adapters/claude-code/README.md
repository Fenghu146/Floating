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
| `PermissionRequest` | `waiting` / `blocking`，90s deadline，4 个动作 |
| `PostToolUse` | `completed` / `notify` |
| `Notification` | `completed` / `notify` |
| `Stop` | `completed` / `notify` |
| `SubagentStop` | `completed` / `notify` |

决策映射：`allow` → `behavior: "allow"`；`scope: session` → 回显建议并写 `destination: "session"`；
`scope: always` → 从 `tool_input` 自己构造精确规则（不依赖 `permission_suggestions`），写
`destination: "localSettings"`，即 `.claude/settings.local.json`；`modify` → 合并后的 `updatedInput`
对象；`deny` → `message` 与可选 `interrupt`。

永久规则按 shell 分隔符 `&&`、`||`、`|`、`|&`、`;` 拆成精确子命令，不生成通配符；带引号的
`&&`/`|` 不拆。输出重定向与 `tee` 目标额外写 `Edit(<目标>)`，输入重定向写 `Read(<目标>)`；
目标含 `*`、`~` 或命令含 `$()`/反引号/字面 `*` 时不写持久化规则（hook 日志打印 `SKIP`）。
只有用户点“本机永远允许”（`scope: always`）才会落盘；`once`/`session` 不写 localSettings。
所有失败路径（超时、Core 不在、解析失败、非 `decided` 信封、未知 behavior）一律输出 0 字节，
让 Claude Code 自己弹提示或按自己的策略处理。

## 显式开关

- `FLOATING_CLAUDE_CAPTURE_PROMPT=1`：才把 `UserPromptSubmit` 的 prompt 正文放进事件字段。
- `FLOATING_AUDIT_CAPTURE_PROMPT=1`：Core 才把 prompt 字段写进审计 JSONL。两者都不开就不落盘。
- `FLOATING_CLAUDE_LOG`：适配器日志路径，默认 `~/.floating/claude-code-adapter.log`。
- `FLOATING_SOCKET`：覆盖本地 socket；Windows 默认 `\\.\pipe\floating-<USERNAME>`。

测试：`npm run test --workspace @floating/adapter-claude-code`（27 项，含永久规则构造、0 字节回退与安装器还原）。
