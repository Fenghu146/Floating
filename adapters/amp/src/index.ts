import { sendAndWait, type DecisionEnvelope, type IslandEvent, type Phase, type Attention } from "@floating/protocol-client";

declare const amp: {
  on(name: string, handler: (payload: unknown, ctx: unknown) => Promise<unknown> | unknown): void;
};

let counter = 0;
const now = () => Date.now();
const record = (value: unknown): Record<string, unknown> =>
  value && typeof value === "object" ? (value as Record<string, unknown>) : {};

function sessionId(payload: unknown, ctx: unknown): string {
  const thread = record(ctx).thread as Record<string, unknown> | undefined;
  return String(record(payload).sessionId ?? thread?.id ?? record(ctx).sessionId ?? "amp-unknown");
}

function makeEvent(
  sourceEvent: string,
  payload: unknown,
  ctx: unknown,
  phase: Phase,
  attention: Attention,
  title: string,
): IslandEvent {
  const id = `amp-${sessionId(payload, ctx)}-${sourceEvent}-${now()}-${counter++}`;
  const fields = Object.entries(record(payload))
    .filter(([key]) => ["command", "path", "tool", "name", "input", "args"].includes(key))
    .map(([k, v]) => ({ k, v: typeof v === "string" ? v : JSON.stringify(v) }));
  return {
    v: 1,
    id,
    ts: now(),
    source: { kind: "amp", sessionId: sessionId(payload, ctx), zone: "amp", label: String(record(ctx).label ?? "Amp session") },
    phase,
    attention,
    title,
    fields,
  };
}

const approvalActions: IslandEvent["actions"] = [
  { id: "allow_once", label: "允许一次", style: "primary", reply: { behavior: "allow", scope: "once" } },
  { id: "allow_session", label: "本会话允许", style: "secondary", reply: { behavior: "allow", scope: "session" } },
  { id: "deny", label: "拒绝", style: "danger", reply: { behavior: "deny" } },
];

function toolCallEvent(payload: unknown, ctx: unknown): IslandEvent {
  const detail = record(payload);
  return {
    ...makeEvent("tool.call", payload, ctx, "waiting", "blocking", `允许运行 ${String(detail.name ?? detail.tool ?? "tool")}？`),
    actions: approvalActions,
    deadline: now() + 90_000,
  };
}

/** Undefined means "no decision": Amp must show its native prompt. */
export function decisionToAmp(decision: DecisionEnvelope | null, payload: unknown): unknown | undefined {
  const behavior = decision?.reply?.behavior;
  if (behavior === "allow") return { behavior: "allow" };
  if (behavior === "deny") return { behavior: "reject-and-continue" };
  if (behavior === "modify") return { behavior: "modify", updatedInput: decision?.reply?.updatedInput ?? record(payload).input };
  return undefined;
}

export async function handleToolCall(payload: unknown, ctx: unknown): Promise<unknown | undefined> {
  const decision = await sendAndWait(toolCallEvent(payload, ctx)).catch(() => null);
  return decisionToAmp(decision, payload);
}

async function report(name: string, payload: unknown, ctx: unknown, phase: Phase, title: string): Promise<void> {
  await sendAndWait(makeEvent(name, payload, ctx, phase, "none", title)).catch(() => null);
}

amp.on("session.start", (payload, ctx) => report("session.start", payload, ctx, "working", "Amp 会话开始"));
amp.on("agent.start", (payload, ctx) => report("agent.start", payload, ctx, "working", "Amp agent 开始"));
amp.on("tool.call", handleToolCall);
amp.on("tool.result", (payload, ctx) => report("tool.result", payload, ctx, "working", "Amp 工具完成"));
amp.on("agent.end", (payload, ctx) => report("agent.end", payload, ctx, "completed", "Amp agent 完成"));
