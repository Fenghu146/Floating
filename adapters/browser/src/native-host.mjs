import { appendFileSync, mkdirSync } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";
import { sendAndWait } from "@floating/protocol-client";
import { translateDownload, translateReport } from "./events.mjs";
import { createFrame, createFrameReader } from "./native-protocol.mjs";

const FORWARD_TIMEOUT_MS = 2_000;

function log(line) {
  const file = process.env.FLOATING_BROWSER_LOG
    ? path.resolve(process.env.FLOATING_BROWSER_LOG)
    : path.join(homedir(), ".floating", "browser-adapter.log");
  try {
    mkdirSync(path.dirname(file), { recursive: true });
    appendFileSync(file, `${new Date().toISOString()} ${line}\n`, "utf8");
  } catch {
    // Logging must never turn a read-only browser event into a failure.
  }
}

function eventFrom(message) {
  if (message?.kind === "floating:download") return translateDownload(message.delta);
  if (message?.kind === "floating:report") return translateReport(message.payload);
  log(`SKIP native message kind=${String(message?.kind)}`);
  return null;
}

function reply(id) {
  process.stdout.write(createFrame({ ok: true, id: id ?? null }));
}

async function handle(message) {
  const event = eventFrom(message);
  if (!event) {
    reply(null);
    return;
  }
  try {
    const decision = await sendAndWait(event, { timeoutMs: FORWARD_TIMEOUT_MS });
    log(
      `FORWARD id=${event.id} kind=${event.source.kind} phase=${event.phase} outcome=${decision?.outcome ?? "no_decision"}`,
    );
  } catch (error) {
    log(`TRANSPORT_FAILED id=${event.id} error=${error.message}`);
  }
  reply(event.id);
}

const reader = createFrameReader({
  onMessage: (message) => {
    handle(message).catch((error) => log(`HOST_FAILED error=${error.message}`));
  },
  onSkip: (reason) => log(`SKIP ${reason}`),
});

process.stdin.on("data", (chunk) => reader.push(chunk));
process.stdin.on("end", () => log("CLOSE native host stdin ended"));
log("START native host com.floating.island");
