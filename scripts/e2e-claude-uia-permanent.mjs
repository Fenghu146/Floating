import { spawn, spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { installHooks } from "../adapters/claude-code/src/install-hooks.mjs";

const repoRoot = path.resolve(fileURLToPath(new URL("..", import.meta.url)));
const evidenceDir = path.join(repoRoot, "evidence-e2e", "permanent-allow");
const uiaScript = path.join(repoRoot, "scripts", "uia-click-permanent.ps1");
const desktop = "D:\\Amp\\targets\\floating\\release\\floating-desktop.exe";
const id = randomUUID().slice(0, 8);
const root = path.join(os.tmpdir(), `floating-uia-permanent-${id}`);
const configDir = path.join(root, "claude-config");
const work = path.join(root, "work");
const settingsPath = path.join(configDir, "settings.json");
const hookLog = path.join(evidenceDir, `uia-hook-${id}.log`);
const runLog = path.join(evidenceDir, `uia-run-${id}.txt`);
const command = "printf CLAUDE_UIA_ALWAYS_OK > uia-always.txt";
const prompt = `Use the Bash tool to run exactly: ${command}. Then report the raw output.`;
const permanentButton = String.fromCharCode(0x672c, 0x673a, 0x6c38, 0x8fdc, 0x5141, 0x8bb8);
const expandButton = String.fromCharCode(0x5c55, 0x5f00, 0x5217, 0x8868);

mkdirSync(evidenceDir, { recursive: true });
mkdirSync(configDir, { recursive: true });
mkdirSync(work, { recursive: true });

function log(line) {
  const stamped = `${new Date().toISOString()} ${line}\n`;
  process.stdout.write(stamped);
  appendFileSync(runLog, stamped, "utf8");
}

const delay = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
function assert(condition, message) {
  if (!condition) throw new Error(`ASSERT ${message}`);
}

async function waitFor(label, predicate, timeoutMs = 90_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    if (predicate()) return;
    await delay(250);
  }
  throw new Error(`TIMEOUT ${label}`);
}

function uiaCommand(script, args = []) {
  const fullArgs = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", script, ...args];
  const result = spawnSync("powershell", fullArgs, { encoding: "utf8" });
  return result;
}

function uiaClick(name) {
  const args = ["-NoProfile", "-ExecutionPolicy", "Bypass", "-File", uiaScript, name];
  log(`UIA_CMD powershell ${args.map((arg) => JSON.stringify(arg)).join(" ")}`);
  const result = spawnSync("powershell", args, { encoding: "utf8" });
  log(`UIA_EXIT ${result.status} ${result.stdout.trim()} ${result.stderr.trim()}`.trim());
  return result;
}

async function main() {
  assert(existsSync(desktop), `desktop executable ${desktop}`);
  installHooks({ settingsPath, logger: (line) => log(`INSTALL ${line}`) });

  const userSettings = JSON.parse(readFileSync(path.join(os.homedir(), ".claude", "settings.json"), "utf8"));
  const env = {
    ...process.env,
    ...(userSettings.env ?? {}),
    CLAUDE_CONFIG_DIR: configDir,
    CLAUDE_SETTINGS_PATH: settingsPath,
    FLOATING_CLAUDE_LOG: hookLog,
    DISABLE_TELEMETRY: "1",
  };
  const viteCommand = "npm run dev -w floating-desktop-ui -- --host 127.0.0.1 --port 1420";
  log(`VITE_CMD cmd.exe /d /s /c ${JSON.stringify(viteCommand)}`);
  const vite = spawn("cmd.exe", ["/d", "/s", "/c", viteCommand], {
    cwd: repoRoot,
    env,
    stdio: ["ignore", "pipe", "pipe"],
  });
  const viteOut = [];
  const viteErr = [];
  vite.stdout.on("data", (chunk) => viteOut.push(chunk));
  vite.stderr.on("data", (chunk) => viteErr.push(chunk));

  log(`DESKTOP_CMD ${desktop}`);
  const app = spawn(desktop, [], { cwd: work, env, stdio: ["ignore", "pipe", "pipe"] });
  const appOut = [];
  const appErr = [];
  app.stdout.on("data", (chunk) => appOut.push(chunk));
  app.stderr.on("data", (chunk) => appErr.push(chunk));

  try {
    await waitFor("Vite 1420", async () => {
      try {
        return (await fetch("http://127.0.0.1:1420/")).ok;
      } catch {
        return false;
      }
    }, 30_000);
    log(`VITE pid=${vite.pid} ready`);
    await delay(6_000);
    log(`DESKTOP pid=${app.pid} exited=${app.exitCode !== null}`);

    const args = ["-p", "--permission-mode", "default", prompt];
    const packaged = path.join(
      process.env.APPDATA ?? "",
      "npm",
      "node_modules",
      "@anthropic-ai",
      "claude-code",
      "bin",
      "claude.exe",
    );
    const executable = process.platform === "win32" && existsSync(packaged) ? packaged : "claude";
    log(`CLAUDE_CMD ${executable} ${args.map((arg) => JSON.stringify(arg)).join(" ")}`);
    const claude = spawn(executable, args, { cwd: work, env, stdio: ["ignore", "pipe", "pipe"] });
    const stdout = [];
    const stderr = [];
    claude.stdout.on("data", (chunk) => stdout.push(chunk));
    claude.stderr.on("data", (chunk) => stderr.push(chunk));
    const done = new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("claude UIA run timed out")), 180_000);
      claude.on("error", (error) => {
        clearTimeout(timer);
        reject(error);
      });
      claude.on("close", (code) => {
        clearTimeout(timer);
        resolve(code);
      });
    });

    await waitFor("PermissionRequest card", () => {
      if (!existsSync(hookLog)) return false;
      const text = readFileSync(hookLog, "utf8");
      return text.includes("PENDING") && text.includes("hook=PermissionRequest") && text.includes("blocking=true");
    }, 60_000);
    log("CARD PermissionRequest pending");
    const focus = uiaCommand(path.join(repoRoot, "spikes", "window-layer", "tools", "inspect-window.ps1"), ["focus", "Floating"]);
    log(`UIA_FOCUS ${focus.stdout.trim()} ${focus.stderr.trim()}`.trim());
    await delay(500);
    const tree = uiaCommand(path.join(repoRoot, "scripts", "list-island-ui.ps1"));
    writeFileSync(path.join(evidenceDir, `uia-tree-${id}.txt`), tree.stdout);
    log(`UIA_TREE bytes=${Buffer.byteLength(tree.stdout)} exit=${tree.status}`);

    let clicked = uiaClick(permanentButton);
    if (clicked.status === 2) {
      uiaClick(expandButton);
      await delay(500);
      clicked = uiaClick(permanentButton);
    }
    assert(clicked.status === 0, `UIA invoked ${permanentButton}`);

    await waitFor("permanent decision logged", () => {
      const text = readFileSync(hookLog, "utf8");
      return text.includes("PERMANENT rules=") && text.includes("destination=localSettings") && text.includes("behavior=allow");
    }, 60_000);

    const exitCode = await done;
    writeFileSync(path.join(evidenceDir, `uia-claude-${id}.out`), Buffer.concat(stdout));
    writeFileSync(path.join(evidenceDir, `uia-claude-${id}.err`), Buffer.concat(stderr));
    assert(exitCode === 0, "claude exits 0 after UIA permanent approval");

    const localPath = path.join(work, ".claude", "settings.local.json");
    assert(existsSync(localPath), "settings.local.json exists after UIA click");
    const bytes = readFileSync(localPath);
    const allow = JSON.parse(bytes.toString("utf8")).permissions?.allow ?? [];
    const expected = [`Bash(${command})`, "Edit(uia-always.txt)"];
    log(`SETTINGS path=${localPath} bytes=${bytes.length} sha256=${createHash("sha256").update(bytes).digest("hex")}`);
    log(`SETTINGS allow=${JSON.stringify(allow)}`);
    for (const rule of expected) assert(allow.includes(rule), `UIA path wrote ${rule}`);
    const artifact = path.join(work, "uia-always.txt");
    assert(existsSync(artifact), "uia-always.txt exists");
    log(`ARTIFACT bytes=${readFileSync(artifact).length}`);
    log("PASS UIA click used the same scope=always path and wrote the same exact rules");
  } finally {
    if (vite.pid) {
      const kill = spawnSync("taskkill", ["/PID", String(vite.pid), "/T", "/F"], { encoding: "utf8" });
      log(`VITE_STOP pid=${vite.pid} status=${kill.status} ${kill.stdout.trim()}`.trim());
    }
    writeFileSync(path.join(evidenceDir, `uia-vite-${id}.out`), Buffer.concat(viteOut));
    writeFileSync(path.join(evidenceDir, `uia-vite-${id}.err`), Buffer.concat(viteErr));
    if (app.pid) {
      const kill = spawnSync("taskkill", ["/PID", String(app.pid), "/T", "/F"], { encoding: "utf8" });
      log(`DESKTOP_STOP pid=${app.pid} status=${kill.status} ${kill.stdout.trim()}`.trim());
    }
    writeFileSync(path.join(evidenceDir, `uia-desktop-${id}.out`), Buffer.concat(appOut));
    writeFileSync(path.join(evidenceDir, `uia-desktop-${id}.err`), Buffer.concat(appErr));
    log(`ROOT ${root}`);
  }
}

main()
  .catch((error) => {
    process.stdout.write(`FAIL ${error.message}\n`);
    process.exitCode = 1;
  });
