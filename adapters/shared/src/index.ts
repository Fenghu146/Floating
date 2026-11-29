import net from "node:net";
import type { DecisionEnvelope, IslandEvent } from "./generated.js";

export type { Attention, DecisionEnvelope, IslandEvent, Phase } from "./generated.js";

export interface SendOptions {
  socket?: string;
  timeoutMs?: number;
}

export function socketAddress(): string {
  if (process.env.FLOATING_SOCKET) return process.env.FLOATING_SOCKET;
  if (process.platform === "win32") {
    const user = process.env.USERNAME ?? "unknown";
    return `\\\\.\\pipe\\floating-${user}`;
  }
  const user = process.env.USER ?? "unknown";
  return `/tmp/floating-${user}.sock`;
}

/**
 * Sends one NDJSON event and waits for exactly one decision envelope.
 * Every failure resolves to null, so the calling adapter returns nothing and
 * the source tool falls back to its own native prompt.
 */
export function sendAndWait(event: IslandEvent, options: SendOptions = {}): Promise<DecisionEnvelope | null> {
  const address = options.socket ?? socketAddress();
  const timeout = options.timeoutMs ?? 90_000;
  const remaining = event.deadline ? event.deadline - Date.now() : timeout;
  const waitMs = Math.max(0, Math.min(timeout, remaining));
  if (waitMs === 0) return Promise.resolve(null);

  return new Promise((resolve) => {
    const socket = net.createConnection(address);
    let settled = false;
    let buffer = "";

    const finish = (decision: DecisionEnvelope | null) => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      socket.destroy();
      resolve(decision);
    };

    const timer = setTimeout(() => finish(null), waitMs);
    socket.setEncoding("utf8");
    socket.on("connect", () => socket.write(`${JSON.stringify(event)}\n`));
    socket.on("data", (chunk: string) => {
      buffer += chunk;
      const index = buffer.indexOf("\n");
      if (index < 0) return;
      try {
        const decision = JSON.parse(buffer.slice(0, index)) as DecisionEnvelope;
        finish(decision.outcome === "decided" && decision.reply ? decision : null);
      } catch {
        finish(null);
      }
    });
    socket.on("error", () => finish(null));
    socket.on("close", () => finish(null));
  });
}
