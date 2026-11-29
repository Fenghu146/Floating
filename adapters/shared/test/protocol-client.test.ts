import assert from "node:assert/strict";
import net from "node:net";
import { after, test } from "node:test";
import os from "node:os";
import path from "node:path";
import { sendAndWait } from "../src/index.js";
import type { DecisionEnvelope, IslandEvent } from "../src/generated.js";

const servers: net.Server[] = [];
after(() => {
  for (const server of servers) server.close();
});

function event(): IslandEvent {
  return {
    v: 1,
    id: "evt_ts_1",
    ts: Date.now(),
    source: { kind: "amp", sessionId: "s-ts", zone: "amp", label: "test" },
    phase: "waiting",
    attention: "blocking",
    title: "Allow test?",
    actions: [
      {
        id: "allow_once",
        label: "Allow once",
        style: "primary",
        reply: { behavior: "allow", scope: "once" },
      },
    ],
  };
}

function decision(eventId: string): DecisionEnvelope {
  return {
    v: 1,
    eventId,
    sessionId: "s-ts",
    outcome: "decided",
    actionId: "allow_once",
    reply: { behavior: "allow", scope: "once" },
    decidedAt: Date.now(),
  };
}

async function serve(reply: (line: string) => string | null): Promise<string> {
  // Windows named pipes are the local transport there; Unix sockets cannot be
  // created from a filesystem path on Windows.
  const socketPath = process.platform === "win32"
    ? `\\\\.\\pipe\\floating-ts-${process.pid}-${servers.length}`
    : path.join(os.tmpdir(), `floating-ts-${process.pid}-${servers.length}.sock`);
  const server = net.createServer((socket) => {
    let buffer = "";
    socket.on("data", (chunk) => {
      buffer += chunk.toString();
      const index = buffer.indexOf("\n");
      if (index < 0) return;
      const response = reply(buffer.slice(0, index));
      if (response !== null) socket.write(`${response}\n`);
    });
  });
  await new Promise<void>((resolve) => server.listen(socketPath, resolve));
  servers.push(server);
  return socketPath;
}

test("returns a decided envelope", async () => {
  const socket = await serve((line) => JSON.stringify(decision(JSON.parse(line).id)));
  const result = await sendAndWait(event(), { socket, timeoutMs: 500 });
  assert.equal(result?.outcome, "decided");
  assert.equal(result?.actionId, "allow_once");
});

test("invalid envelope falls back to null", async () => {
  const socket = await serve(() => "not-json");
  assert.equal(await sendAndWait(event(), { socket, timeoutMs: 500 }), null);
});

test("timeout returns null and sends no decision", async () => {
  const socket = await serve(() => null);
  const started = Date.now();
  assert.equal(await sendAndWait(event(), { socket, timeoutMs: 80 }), null);
  assert.ok(Date.now() - started < 500, "timeout must not wait for the full default deadline");
});
