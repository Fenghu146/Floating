# 浏览器 → Floating 适配器（只读）

MV3 扩展只做两条通道：`chrome.downloads.onChanged` 把进度、完成、失败翻成统一事件；
页面 `window.postMessage` 经 content script → service worker → native messaging host →
本地命名管道送进 Core。**不观察 DOM，也不代批**：所有浏览器事件都没有 `actions`，
页面把 `attention` 写成 `blocking` 也会被降级为 `notify`。

## 文件

- `manifest.json`：MV3，`downloads` + `nativeMessaging` 权限。
- `content-script.js`：只听 `window.postMessage`，要求 `{type:"floating:report",version:1,title}`，
  `origin` 由 content script 覆盖，页面不能伪造来源。
- `service-worker.js`：`onChanged` 为进度源，用 `downloads.search` 补 filename；上报消息直送 host。
- `src/events.mjs`：下载/上报到统一事件的翻译，字段与字符串长度有上限。
- `src/native-protocol.mjs`：Chrome native messaging 的 4 字节小端长度前缀帧。
- `src/native-host.mjs`：读帧 → 发事件到 `\\.\pipe\floating-<USERNAME>`，写回一个 ack 帧。日志只写文件/stderr，stdout 只走协议。
- `src/install-host.mjs`：注册/卸载 `com.floating.island` 的 HKCU 注册表项和 manifest。

## 安装与卸载

```powershell
node adapters/browser/src/install-host.mjs id
node adapters/browser/src/install-host.mjs install
node adapters/browser/src/install-host.mjs status
node adapters/browser/src/install-host.mjs uninstall
```

扩展 ID 由解压目录的绝对路径决定（Windows 用 UTF-16LE 哈希），换目录就要重装 host，
因为 `allowed_origins` 写的是具体 ID。Chrome 137+ 的品牌版忽略 `--load-extension`，
真机测试用 Chrome for Testing / Chromium。

## 真机测试

```powershell
$env:CHROME_PATH='D:\Amp\scratch\browsers\chrome\win64-158.0.8127.88\chrome-win64\chrome.exe'
node scripts/e2e-browser.mjs
```

脚本只用临时 `--user-data-dir` + `--load-extension`，结束后杀掉 Chrome 进程树、恢复注册表，
并打印临时 profile 路径和删除命令；不会碰日常浏览器配置。

单元测试：`npm run test --workspace @floating/adapter-browser`（7 项，0 FAIL）。
