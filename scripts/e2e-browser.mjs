import { spawn, spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import http from "node:http";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
  extensionIdForPath,
  installHost,
  uninstallHost,
} from "../adapters/browser/src/install-host.mjs";

const repoRoot = path.resolve(fileURLToPath(new URL("..", import.meta.url)));
const extensionDir = path.join(repoRoot, "adapters", "browser");
const evidenceDir = path.join(repoRoot, "evidence-e2e", "browser");
const id = randomUUID().slice(0, 8);
const profile = path.join(os.tmpdir(), `floating-browser-${id}`);
const downloadDir = path.join(profile, "downloads");
const logPath = path.join(evidenceDir, `native-${id}.log`);
const hostLog = path.join(evidenceDir, `host-${id}.log`);
const chromeCandidates = [
  process.env.CHROME_PATH,
  "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe",
  "C:\\Program Files (x86)\\Google\\Chrome\\Application\\chrome.exe",
  path.join(os.homedir(), "AppData", "Local", "Google", "Chrome", "Application", "chrome.exe"),
].filter(Boolean);
const chrome = chromeCandidates.find((candidate) => existsSync(candidate));

mkdirSync(evidenceDir, { recursive: true });
mkdirSync(profile, { recursive: true });
mkdirSync(downloadDir, { recursive: true });

function log(line) {
  const stamped = `${new Date().toISOString()} ${line}\n`;
  process.stdout.write(stamped);
  appendFileSync(logPath, stamped, "utf8");
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function freePort() {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.once("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

function assert(condition, message) {
  if (!condition) throw new Error(`ASSERT ${message}`);
}

async function waitFor(label, predicate, timeoutMs = 30_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (await predicate()) return;
    await delay(250);
  }
  throw new Error(`TIMEOUT ${label}`);
}

async function waitForServiceWorker(port, expectedId, timeoutMs = 20_000) {
  const version = await fetch(`http://127.0.0.1:${port}/json/version`).then((response) => response.json());
  const socket = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  let nextId = 1;
  const pending = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      pending.get(message.id)(message);
      pending.delete(message.id);
    }
  };
  const send = (method, params = {}) =>
    new Promise((resolve) => {
      const messageId = nextId++;
      pending.set(messageId, resolve);
      socket.send(JSON.stringify({ id: messageId, method, params }));
    });
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    const response = await send("Target.getTargets");
    const worker = response.result?.targetInfos?.find(
      (target) =>
        target.type === "service_worker" &&
        target.url.startsWith(`chrome-extension://${expectedId}/`),
    );
    if (worker) {
      socket.close();
      return { id: new URL(worker.url).host, url: worker.url };
    }
    await delay(250);
  }
  socket.close();
  throw new Error("TIMEOUT extension service worker");
}

async function attachWorkerConsole(worker, port) {
  const targets = await fetch(`http://127.0.0.1:${port}/json/list`).then((response) => response.json());
  const target = targets.find((entry) => entry.url === worker.url);
  if (!target) return null;
  const socket = new WebSocket(target.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  let nextId = 1;
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (message.method === "Runtime.consoleAPICalled") {
      const text = message.params.args.map((arg) => arg.value ?? arg.description).join(" ");
      log(`WORKER_CONSOLE ${message.params.type} ${text}`);
    }
    if (message.method === "Runtime.exceptionThrown") {
      log(`WORKER_EXCEPTION ${JSON.stringify(message.params.exceptionDetails)}`);
    }
  };
  socket.send(JSON.stringify({ id: nextId++, method: "Runtime.enable", params: {} }));
  return socket;
}

async function cdpSession(port) {
  const targets = await fetch(`http://127.0.0.1:${port}/json/list`).then((response) => response.json());
  const page = targets.find((target) => target.type === "page");
  assert(page !== undefined, "Chrome page target is available");
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => {
    socket.onopen = resolve;
    socket.onerror = reject;
  });
  let nextId = 1;
  const pending = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (message.id && pending.has(message.id)) {
      pending.get(message.id)(message);
      pending.delete(message.id);
      return;
    }
    if (message.method === "Runtime.consoleAPICalled") {
      const text = message.params.args.map((arg) => arg.value ?? arg.description).join(" ");
      log(`PAGE_CONSOLE ${message.params.type} ${text}`);
    }
    if (message.method === "Runtime.exceptionThrown") {
      log(`PAGE_EXCEPTION ${message.params.exceptionDetails.text}`);
    }
  };
  const send = (method, params = {}) =>
    new Promise((resolve) => {
      const messageId = nextId++;
      pending.set(messageId, resolve);
      socket.send(JSON.stringify({ id: messageId, method, params }));
    });
  return { socket, send };
}

const events = [];
const coreSockets = new Set();

function startCore(address) {
  return new Promise((resolve, reject) => {
    const server = net.createServer((socket) => {
      coreSockets.add(socket);
      socket.setEncoding("utf8");
      let buffer = "";
      socket.on("data", (chunk) => {
        buffer += chunk;
        let index;
        while ((index = buffer.indexOf("\n")) >= 0) {
          const line = buffer.slice(0, index);
          buffer = buffer.slice(index + 1);
          try {
            const event = JSON.parse(line);
            events.push(event);
            log(
              `CORE kind=${event.source?.kind} id=${event.id} phase=${event.phase} attention=${event.attention} title=${event.title}`,
            );
          } catch {
            log("SKIP core event: invalid JSON");
          }
          socket.write(
            `${JSON.stringify({
              v: 1,
              eventId: "browser-e2e",
              sessionId: "browser-e2e",
              outcome: "no_decision",
              decidedAt: Date.now(),
            })}\n`,
          );
        }
      });
      socket.on("close", () => coreSockets.delete(socket));
      socket.on("error", () => {});
    });
    server.once("error", reject);
    server.listen(address, () => resolve(server));
  });
}

async function main() {
  assert(chrome !== undefined, "Chrome executable is available");
  const pipe = `\\\\.\\pipe\\floating-browser-${id}`;
  const cdpPort = await freePort();
  const fixturePort = await freePort();
  const core = await startCore(pipe);
  log(`CORE listening=${pipe}`);

  const installed = installHost({ extensionDir });
  assert(installed.status === "installed" || installed.status === "unchanged", "native host installed");
  const expectedId = extensionIdForPath(extensionDir);
  log(`EXTENSION_ID ${expectedId}`);

  const fixtureHtml = readFileSync(path.join(extensionDir, "test", "fixture.html"));
  const fixture = http.createServer((request, response) => {
    if (request.url?.startsWith("/artifact.txt")) {
      response.writeHead(200, { "Content-Type": "text/plain", "Content-Disposition": 'attachment; filename="browser-e2e.txt"' });
      response.end("BROWSER_DOWNLOAD_OK\n");
      return;
    }
    response.writeHead(200, { "Content-Type": "text/html; charset=utf-8" });
    response.end(fixtureHtml);
  });
  await new Promise((resolve) => fixture.listen(fixturePort, "127.0.0.1", resolve));

  const env = {
    ...process.env,
    FLOATING_SOCKET: pipe,
    FLOATING_BROWSER_LOG: hostLog,
  };
  const args = [
    `--user-data-dir=${profile}`,
    `--load-extension=${extensionDir}`,
    `--disable-extensions-except=${extensionDir}`,
    `--remote-debugging-port=${cdpPort}`,
    "--headless=new",
    "--disable-gpu",
    "--no-first-run",
    "--no-default-browser-check",
    "about:blank",
  ];
  log(`CHROME ${chrome} ${args.map((arg) => JSON.stringify(arg)).join(" ")}`);
  const browser = spawn(chrome, args, { env, stdio: ["ignore", "pipe", "pipe"] });
  const browserOut = [];
  const browserErr = [];
  browser.stdout.on("data", (chunk) => browserOut.push(chunk));
  browser.stderr.on("data", (chunk) => browserErr.push(chunk));
  let workerSocket = null;

  try {
    await waitFor("Chrome DevTools", async () => {
      try {
        const response = await fetch(`http://127.0.0.1:${cdpPort}/json/version`);
        return response.ok;
      } catch {
        return false;
      }
    });
    const worker = await waitForServiceWorker(cdpPort, expectedId);
    log(`SERVICE_WORKER ${worker.url}`);
    assert(worker.id === expectedId, `extension ID ${worker.id} matches host manifest ${expectedId}`);
    workerSocket = await attachWorkerConsole(worker, cdpPort);
    const { socket, send } = await cdpSession(cdpPort);
    await send("Page.enable");
    await send("Runtime.enable");
    await send("Page.setDownloadBehavior", { behavior: "allow", downloadPath: downloadDir });
    await send("Page.navigate", { url: `http://127.0.0.1:${fixturePort}/fixture.html` });
    await delay(3_000);
    const state = await send("Runtime.evaluate", {
      expression: "({ready: document.readyState, injected: Boolean(window.__FLOATING_CONTENT__), href: location.href})",
      returnByValue: true,
    });
    log(`PAGE_STATE ${JSON.stringify(state.result?.result?.value ?? null)}`);
    await waitFor("report event", () =>
      events.some((event) => event.title === "BROWSER_E2E_REPORT"),
    );
    await waitFor("download event", () =>
      events.some((event) => event.fields?.some((field) => field.k === "filename" && field.v === "browser-e2e.txt")),
    );
    await waitFor("download completion", () =>
      events.some(
        (event) =>
          event.phase === "completed" &&
          event.fields?.some((field) => field.k === "filename" && field.v === "browser-e2e.txt"),
      ), 15_000,
    );
    await waitFor("native host forwards", () =>
      existsSync(hostLog) && readFileSync(hostLog, "utf8").includes("FORWARD"),
    );
    const hostText = readFileSync(hostLog, "utf8");
    assert(!hostText.includes("TRANSPORT_FAILED"), "no native host transport failures");
    const downloaded = path.join(downloadDir, "browser-e2e.txt");
    assert(existsSync(downloaded), "downloaded artifact exists in the isolated profile");
    log(`DOWNLOAD path=${downloaded} bytes=${readFileSync(downloaded).length}`);
    const report = events.find((event) => event.title === "BROWSER_E2E_REPORT");
    const download = events.find((event) =>
      event.fields?.some((field) => field.k === "filename" && field.v === "browser-e2e.txt"),
    );
    log(`EVENT report kind=${report.source.kind} zone=${report.source.zone} attention=${report.attention} actions=${report.actions ?? 0}`);
    log(`EVENT download phase=${download.phase} attention=${download.attention} actions=${download.actions ?? 0}`);
    log(`HOST_LOG bytes=${Buffer.byteLength(hostText)} forwards=${hostText.split("FORWARD").length - 1}`);
    log("PASS browser download and postMessage report reached the island as read-only events");
    socket.close();
  } finally {
    workerSocket?.close();
    if (browser.pid) {
      const kill = spawnSync("taskkill", ["/PID", String(browser.pid), "/T", "/F"], { encoding: "utf8" });
      log(`CHROME_STOP pid=${browser.pid} status=${kill.status} output=${kill.stdout.trim()}`);
    }
    writeFileSync(path.join(evidenceDir, `chrome-${id}.out`), Buffer.concat(browserOut));
    writeFileSync(path.join(evidenceDir, `chrome-${id}.err`), Buffer.concat(browserErr));
    fixture.close();
    uninstallHost({ extensionDir });
    for (const socket of coreSockets) socket.destroy();
    core.close();
    log(`PROFILE ${profile}`);
    log(`DELETE_PROFILE Remove-Item -LiteralPath '${profile}' -Recurse -Force`);
  }
}

main()
  .catch((error) => {
    process.stdout.write(`FAIL ${error.message}\n`);
    process.exitCode = 1;
  });
