import test from "node:test";
import assert from "node:assert/strict";
import { spawn, spawnSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import net from "node:net";
import path from "node:path";
import { fileURLToPath } from "node:url";

const hook = fileURLToPath(new URL("../src/hook.mjs", import.meta.url));
const permissionRequest = JSON.stringify({
  session_id: "e2e-session",
  hook_event_name: "PermissionRequest",
  tool_name: "Bash",
  tool_input: { command: "echo HOOK_OK" },
  permission_mode: "default",
});

function socketPath() {
  const id = randomUUID();
  return process.platform === "win32" ? `\\\\.\\pipe\\floating-hook-test-${id}` : path.join("/tmp", `floating-hook-test-${id}.sock`);
}

function runHook(input, address, timeoutMs = 10_000) {
  return new Promise((resolve, reject) => {
    const child = spawn(process.execPath, [hook], {
      env: { ...process.env, FLOATING_SOCKET: address },
      stdio: ["pipe", "pipe", "pipe"],
    });
    const stdout = [];
    const stderr = [];
    child.stdout.on("data", (chunk) => stdout.push(chunk));
    child.stderr.on("data", (chunk) => stderr.push(chunk));
    const timer = setTimeout(() => {
      child.kill();
      reject(new Error(`hook timed out after ${timeoutMs}ms`));
    }, timeoutMs);
    child.on("error", (error) => {
      clearTimeout(timer);
      reject(error);
    });
    child.on("close", (code) => {
      clearTimeout(timer);
      resolve({ code, stdout: Buffer.concat(stdout), stderr: Buffer.concat(stderr) });
    });
    child.stdin.end(input);
  });
}

async function withFakeCore(replyLine, fn) {
  const address = socketPath();
  const server = net.createServer((socket) => {
    socket.on("data", () => socket.write(`${replyLine}\n`));
  });
  await new Promise((resolve) => server.listen(address, resolve));
  try {
    return await fn(address);
  } finally {
    await new Promise((resolve) => server.close(resolve));
  }
}

test("parse failure returns zero stdout bytes", () => {
  const result = spawnSync(process.execPath, [hook], {
    input: "not json",
    encoding: "utf8",
    env: { ...process.env, FLOATING_SOCKET: socketPath() },
    timeout: 10_000,
  });
  assert.equal(result.status, 0);
  assert.equal(Buffer.byteLength(result.stdout), 0);
});

test("Core absent returns zero stdout bytes", () => {
  const result = spawnSync(process.execPath, [hook], {
    input: permissionRequest,
    encoding: "utf8",
    env: { ...process.env, FLOATING_SOCKET: socketPath() },
    timeout: 10_000,
  });
  assert.equal(result.status, 0);
  assert.equal(Buffer.byteLength(result.stdout), 0);
});

test("malformed decision envelope returns zero stdout bytes", async () => {
  await withFakeCore("this is not json", async (address) => {
    const result = await runHook(permissionRequest, address);
    assert.equal(result.code, 0);
    assert.equal(result.stdout.length, 0);
  });
});

test("non-decided envelope returns zero stdout bytes", async () => {
  const fallback = JSON.stringify({
    v: 1,
    eventId: "evt",
    sessionId: "e2e-session",
    outcome: "timeout",
    decidedAt: Date.now(),
  });
  await withFakeCore(fallback, async (address) => {
    const result = await runHook(permissionRequest, address);
    assert.equal(result.code, 0);
    assert.equal(result.stdout.length, 0);
  });
});

test("decided envelope produces Claude Code hookSpecificOutput", async () => {
  const decided = JSON.stringify({
    v: 1,
    eventId: "evt",
    sessionId: "e2e-session",
    outcome: "decided",
    actionId: "allow_once",
    reply: { behavior: "allow", scope: "once" },
    decidedAt: Date.now(),
  });
  await withFakeCore(decided, async (address) => {
    const result = await runHook(permissionRequest, address);
    assert.equal(result.code, 0);
    assert.deepEqual(JSON.parse(result.stdout.toString("utf8")), {
      hookSpecificOutput: { hookEventName: "PermissionRequest", decision: { behavior: "allow" } },
    });
  });
});
