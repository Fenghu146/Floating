# Floating

自用桌面信息岛：把浏览器、Amp、Pi 与其他 AI 工具的进度和审批收进屏幕顶部一条常驻小岛。技术栈为 Tauri 2 + React + Rust，许可为 Apache-2.0。

架构与验收边界见 [docs/design.md](docs/design.md)；窗口层接口与跨线分工见 [docs/window-layer-interface.md](docs/window-layer-interface.md)；托盘、自启和适配器开关的日常用法见 [docs/daily-driver.md](docs/daily-driver.md)；当前实测数字、待验项与已知缺口见 [STATUS.md](STATUS.md)。

## 三条约束

1. 状态机与仲裁只在 Rust Core；React 只渲染 Core 下发的快照。
2. 所有来源翻译成统一事件，经本地 socket 以 NDJSON 送入 Core。
3. 审批可代批，但高风险必须拦截；超时、崩溃、断连、解析失败一律回退到工具自己的原生提示，绝不静默放行。

## 目录

- `crates/protocol`：事件、决策与快照 JSON Schema（唯一真源）及生成的 Rust/TS 类型。
- `crates/core`：ingest、分区归并、优先级仲裁、显示状态机、审批与本地 socket 服务。
- `crates/bridge`：`island-bridge`，发一个事件并同步等一个决策信封。
- `adapters/shared`：TS 侧协议客户端；`adapters/amp`、`adapters/pi` 为对应插件骨架。
- `adapters/claude-code`：Claude Code hooks 桥；`adapters/browser`：只读的 MV3 扩展与 native messaging host。
- `apps/desktop`：Tauri 2 外壳、托盘与 React 界面。
- `scripts`：假 CLI 往返、延迟与基线量测脚本。
- `spikes/window-layer`：已冻结的窗口层验证代码，不是产品入口；真实实现见 `apps/desktop/src-tauri/src/window_layer.rs`。

## 开发

前置：Rust stable、Node.js 20+、Tauri 2 的 Linux 系统依赖。

```bash
./crates/protocol/generate.sh
cargo test -p floating-protocol -p floating-core -p floating-bridge
npm install
npm test
./scripts/e2e-roundtrip.sh 50
./scripts/baseline.sh 10
```

重建 Schema 类型后，Rust 生成物在 `crates/protocol/src/generated.rs`，TS 生成物在 `adapters/shared/src/generated.ts` 与 `apps/desktop/src/generated.ts`。不要手改生成物。

启动桌面开发版：

```bash
cd apps/desktop
npm run dev          # 另一个终端
npm exec -- tauri dev
```

`island-core --auto-approve-fake` 仅供假源往返测试使用，桌面外壳不会启用它。

浏览器扩展注意：品牌版 Chrome 158 会忽略 `--load-extension`，所以不要以为“装上就能用”。
日常使用请用 Chrome for Testing / Chromium 加 `--load-extension`，或在 `chrome://extensions`
打开开发者模式后手动“加载已解压的扩展程序”；正式商店版本另说。安装 native host 与测试命令见
[adapters/browser/README.md](adapters/browser/README.md)。

## 日常使用

托盘提供显示/隐藏、暂停提醒（5/15/30/60 分钟）、开机自启开关和退出；图标区分空闲、有未读、等审批及对应的暂停态。适配器不再手工装卸：

```bash
node scripts/floating.mjs adapters enable amp pi claude-code
node scripts/floating.mjs adapters status amp pi claude-code
node scripts/floating.mjs adapters disable amp pi claude-code
```

改动用户配置前会备份并记录 SHA256，状态命令能看到装了什么、指纹对不对、备份在哪；检测到用户改动会拒绝还原而不是覆盖。Windows 自启用 HKCU Run 项，macOS 用 LaunchAgent，细节与卸载步骤见 [docs/daily-driver.md](docs/daily-driver.md)。

## 验证边界

这里能验的是编译、单元测试、假源端到端往返和 Linux 界面渲染。Windows/macOS 的透明置顶不抢焦点、点击穿透、多屏 DPI 必须在对应机器上实测，当前状态见 `STATUS.md`。
