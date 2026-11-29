# Daily driver：托盘、自启与适配器开关

这一轮把 Floating 从“验完就卸”的样品变成可日常使用的外壳。只新增托盘/自启平台代码，不改 Core 仲裁，也不改 `apps/desktop/src-tauri/src/window_layer.rs`。

## 托盘

托盘菜单：

- `显示 / 隐藏`：切换主岛窗口；左键点图标也是同一动作。
- `暂停提醒` → `暂停 5 / 15 / 30 / 60 分钟`：给 Core 发 `UiCommand::Suppress(true)`，卡片与 transient 不再浮出；到期自动 `Suppress(false)`。暂停**不会**替你批准任何请求，审批超时仍按既有规则回退到工具自己的原生提示。
- `恢复提醒`：立即取消暂停。
- `开机自启`：可勾选，点一下写入/删除登录项。
- `退出`：退出外壳。

图标共六态，由 Core 快照推导，UI 不参与仲裁：

| 状态 | 含义 |
| --- | --- |
| idle | 所有区空闲 |
| unread | 有未读完成/错误或通知卡 |
| approval | `display=blocking` 或卡片 `attention=blocking`；优先级高于未读 |
| paused-idle / paused-unread / paused-approval | 同一状态叠加暂停斜杠标记 |

图标是 `scripts/generate-tray-icons.mjs` 用纯 Node 生成的 32×32 PNG，产物在 `apps/desktop/src-tauri/icons/tray/`，由 `tray.rs` 内嵌。重新生成：`node scripts/generate-tray-icons.mjs`。

## Windows 开机自启：为什么选 HKCU Run

二选一选 **HKCU `Software\Microsoft\Windows\CurrentVersion\Run` 的单个 `Floating` 值**，不写启动文件夹：

1. 一个注册表值就够了，托盘里勾一下即可切换，不需要创建 `.lnk`、不需要处理快捷参数编码。
2. 删除时只删这一个值，不会留下启动文件夹里的孤儿快捷方式。
3. 只作用于当前用户，不需要管理员权限，也不改系统级状态。

实现位于 `apps/desktop/src-tauri/src/autostart.rs`。写入前先读旧值：如果同名值不属于本应用（命令原文不匹配），拒绝覆盖并打印 `REFUSE`；不猜、不抢。禁用同样先校验是自己的值。命令行入口：

```powershell
island-autostart.exe status
island-autostart.exe enable
island-autostart.exe disable
island-autostart.exe uninstall
```

`enable` 默认指向同目录的 `floating-desktop.exe`；可用 `--exe <path>` 指定别的产物。`uninstall` 在 `disable` 后再查一次残留并打印 `RESIDUE autostart none`。

## macOS LaunchAgent（已实现，未在 Mac 上验）

按边界要求，macOS 窗口逻辑没有改动；只写了登录项实现：

- plist：`~/Library/LaunchAgents/com.floating.island.plist`
- Label：`com.floating.island`，`ProgramArguments` 是单个桌面可执行文件路径，`RunAtLoad=true`、`KeepAlive=false`
- 启用：写 plist 后 `launchctl bootstrap gui/$UID <plist>`
- 禁用：`launchctl bootout gui/$UID <plist>`，然后删除 plist
- 拒绝覆盖不属于本应用的同名 plist；XML 特殊字符按 `&amp;` 等转义

这条线按任务边界**没有在 Mac 真机验证**，只由 macOS CI 编译和单测覆盖。验证状态见 `STATUS.md`。

## 适配器一键开关

命令（仓库根目录执行）：

```powershell
node scripts/floating.mjs adapters enable amp pi claude-code
node scripts/floating.mjs adapters status amp pi claude-code
node scripts/floating.mjs adapters disable amp pi claude-code
```

也可用 `npm run floating -- adapters ...`。省略名字时默认三个全选。

每个适配器都在 `~/.floating/adapters/<name>.json` 留一份收据：

- `installed.sha256` / `bytes`：装进去的文件指纹；
- `original.exists` / `sha256` / `bytes`：装之前的精确状态；
- `backupPath`：装前备份的绝对路径；目标原本不存在时为 `null`，禁用时恢复“不存在”；
- `fingerprint`：写进插件文件/hook 的唯一标记。

`status` 会打印每个目标的 `installed`、`fingerprint=OK|BAD`、`sha_match`、`sha256`、`backup`、`original_sha`，最后给 `SUMMARY`。

安全约束：

- 目标已存在且没有我们的指纹 → `REFUSE`，一个字节都不改。
- 目标被用户改过（当前 SHA 与收据不符）→ `disable` 打印 `REFUSE drift`，不删、不还原。
- 备份 SHA 与收据不符 → `REFUSE backup`，不覆盖用户文件。
- 成功还原后再删备份与收据；如果原本没有文件，验证“仍不存在”。
- `SKIP` 只用于“已装/已卸/无备份”这类显式分支，会打印到 stdout，不影响退出码；只有 FAIL 影响退出码。

Amp 与 Pi 写入的是自包含插件文件（内联协议客户端，只依赖 Node 内置模块），分别放到 `~/.config/amp/plugins/floating-island.ts` 与 `~/.pi/agent/extensions/floating-island.ts`。Claude Code 仍复用 `adapters/claude-code/src/install-hooks.mjs` 的 8 个 hook 安装器，本命令只增加统一的备份收据、校验和清理。

彻底卸载（删除可执行文件或工作目录前）：

```powershell
node scripts/floating.mjs uninstall
```

它按上述顺序 `disable` 三个适配器并调用 `island-autostart uninstall`。找不到自启 CLI 时会显式打印 `SKIP`，不会假装完成。

## CI

`.github/workflows/ci.yml` 在 `windows-latest` 与 `macos-latest` 各跑：

```text
cargo test --workspace
npm ci && npm test
cargo check -p floating-desktop
```

没有发布流水线、没有 tag、没有自动发版。
