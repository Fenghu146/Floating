import { spawn } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { appendFileSync, existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import net from "node:net";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { installHooks } from "../adapters/claude-code/src/install-hooks.mjs";

const repoRoot = path.resolve(fileURLToPath(new URL("..", import.meta.url)));
const evidenceDir = path.join(repoRoot, "evidence-e2e", "permanent-allow");
const id = randomUUID().slice(0, 8);
const root = path.join(os.tmpdir(), `floating-permanent-${id}`);
const configDir = path.join(root, "claude-config");
const work = path.join(root, "work");
const logPath = path.join(evidenceDir, `native-${id}.log`);
const settingsPath = path.join(configDir, "settings.json");
const pipe = `\\\\.\\pipe\\floating-permanent-${id}`;
const command = "printf CLAUDE_PERMANENT_OK > permanent.txt";
const otherCommand = "printf CLAUDE_PERMANENT_OK > permanent2.txt";

mkdirSync(evidenceDir, { recursive: true });
mkdirSync(configDir, { recursive: true });
mkdirSync(work, { recursive: true });

function log(line) {
  const stamped = `${new Date().toISOString()} ${line}\n`;
  process.stdout.write(stamped);
  appendFileSync(logPath, stamped, "utf8");
}

function findSettingsLocal(start) {
  const queue = [start];
  while (queue.length > 0) {
    const dir = queue.shift();
    let entries = [];
    try {
      entries = readdirSync(dir, { withFileTypes: true });
    } catch {
      continue;
    }
    for (const entry of entries) {
      const full = path.join(dir, entry.name);
      if (entry.isDirectory() && entry.name !== "node_modules") queue.push(full);
      if (entry.isFile() && entry.name === "settings.local.json") return full;
    }
  }
  return null;
}

function decisionFor(event, scope) {
  return {
    v: 1,
    eventId: event.id,
    sessionId: event.source.sessionId,
    outcome: "decided",
    actionId: "allow_always",
    reply: { behavior: "allow", scope },
    decidedAt: Date.now(),
  };
}

const state = { permissionRequests: 0, events: [], scope: "always" };
const sockets = new Set();

const server = net.createServer((socket) => {
  sockets.add(socket);
  socket.setEncoding("utf8");
  let buffer = "";
  socket.on("data", (chunk) => {
    buffer += chunk;
    let index;
    while ((index = buffer.indexOf("\n")) >= 0) {
      const line = buffer.slice(0, index);
      buffer = buffer.slice(index + 1);
      let event;
      try {
        event = JSON.parse(line);
      } catch {
        socket.write(`${JSON.stringify({ ...decisionFor({ id: "invalid", source: {} }, "none"), outcome: "invalid" })}\n`);
        continue;
      }
      const isApproval = event.attention === "blocking" && event.id.includes("-PermissionRequest-");
      state.events.push({ id: event.id, isApproval });
      log(`CORE received id=${event.id} approval=${isApproval}`);
      if (isApproval) {
        state.permissionRequests += 1;
        log(`CORE replied scope=${state.scope} suggestions=${JSON.stringify(event.fields?.find((field) => field.k === "rule")?.v ?? "")}`);
      }
      const reply = decisionFor(event, state.scope);
      socket.write(`${JSON.stringify(isApproval ? reply : { ...reply, outcome: "no_decision", reply: undefined })}\n`);
    }
  });
  socket.on("error", () => {});
  socket.on("close", () => sockets.delete(socket));
});

async function listen() {
  await new Promise((resolve, reject) => {
    server.once("error", reject);
    server.listen(pipe, resolve);
  });
}

function runClaude(run, targetCommand = command) {
  const prompt = `Use the Bash tool to run exactly: ${targetCommand}. Then report the raw output.`;
  const args = ["-p", "--permission-mode", "default", prompt];
  const userSettings = JSON.parse(
    readFileSync(path.join(os.homedir(), ".claude", "settings.json"), "utf8"),
  );
  const env = {
    ...process.env,
    ...(userSettings.env ?? {}),
    CLAUDE_CONFIG_DIR: configDir,
    CLAUDE_SETTINGS_PATH: settingsPath,
    FLOATING_SOCKET: pipe,
    FLOATING_CLAUDE_LOG: path.join(evidenceDir, `hook-${id}.log`),
    DISABLE_TELEMETRY: "1",
  };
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
  log(`RUN${run} cwd=${work} ${executable} ${args.map((arg) => JSON.stringify(arg)).join(" ")}`);
  return new Promise((resolve, reject) => {
    const child = spawn(executable, args, {
      cwd: work,
      env,
      stdio: ["ignore", "pipe", "pipe"],
    });
    const stdout = [];
    const stderr = [];
    child.stdout.on("data", (chunk) => stdout.push(chunk));
    child.stderr.on("data", (chunk) => stderr.push(chunk));
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error(`run ${run} timed out`));
    }, 180_000);
    child.on("error", (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      const out = Buffer.concat(stdout);
      const err = Buffer.concat(stderr);
      writeFileSync(path.join(evidenceDir, `claude-permanent-run${run}.out`), out);
      writeFileSync(path.join(evidenceDir, `claude-permanent-run${run}.err`), err);
      log(`RUN${run} exit=${code} stdout_bytes=${out.length} stderr_bytes=${err.length} permission_requests=${state.permissionRequests}`);
      resolve({ code, out, err });
    });
  });
}

function assert(condition, message) {
  if (!condition) throw new Error(`ASSERT ${message}`);
}

async function main() {
  installHooks({ settingsPath, logger: (line) => log(`INSTALL ${line}`) });
  await listen();
  log(`FAKE_CORE listening=${pipe}`);

  state.permissionRequests = 0;
  state.scope = "always";
  const first = await runClaude(1);
  assert(first.code === 0, "first claude run exits 0");
  assert(state.permissionRequests === 1, "first run emits exactly one PermissionRequest");

  const localPath = findSettingsLocal(root);
  assert(localPath !== null, "settings.local.json exists in the isolated config or workspace");
  const bytes = readFileSync(localPath);
  const settings = JSON.parse(bytes.toString("utf8"));
  const allow = settings.permissions?.allow ?? [];
  const expected = [`Bash(${command})`, "Edit(permanent.txt)"];
  log(`SETTINGS path=${localPath} bytes=${bytes.length} sha256=${createHash("sha256").update(bytes).digest("hex")}`);
  log(`SETTINGS allow=${JSON.stringify(allow)}`);
  for (const rule of expected) assert(allow.includes(rule), `localSettings contains ${rule}`);

  state.permissionRequests = 0;
  state.scope = "once";
  const second = await runClaude(2);
  assert(second.code === 0, "second claude run exits 0");
  assert(state.permissionRequests === 0, "second run emits no PermissionRequest");
  const artifact = path.join(work, "permanent.txt");
  assert(existsSync(artifact), "permanent.txt exists after the second run");
  const content = readFileSync(artifact);
  assert(content.toString("utf8").trim() === "CLAUDE_PERMANENT_OK", "permanent.txt content matches");
  log(`PASS second run reused ${JSON.stringify(expected)}; permanent.txt bytes=${content.length}`);

  state.permissionRequests = 0;
  state.scope = "once";
  const third = await runClaude(3, otherCommand);
  assert(third.code === 0, "negative claude run exits 0");
  assert(state.permissionRequests === 1, "same-prefix command with a different argument still asks");
  assert(!allow.some((rule) => rule.includes("permanent2.txt")), "no rule was written for the negative command");
  log(`PASS negative run asked once for ${otherCommand}; rules stayed exact`);
  log(`ROOT ${root} (isolated; no user ~/.claude was modified)`);
}

main()
  .catch((error) => {
    process.stdout.write(`FAIL ${error.message}\n`);
    process.exitCode = 1;
  })
  .finally(() => {
    for (const socket of sockets) socket.destroy();
    server.close();
  });
