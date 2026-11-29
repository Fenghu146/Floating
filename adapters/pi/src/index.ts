import { sendAndWait, type DecisionEnvelope, type IslandEvent } from "@floating/protocol-client";

declare const pi: {
  on(name: string, handler: (payload: unknown, ctx: unknown) => Promise<unknown> | unknown): void;
};

const HOOKS = [
  "session_start",
  "agent_start",
  "tool_execution_start",
  "tool_call",
  "tool_result",
  "turn_end",
  "agent_end",
] as const;

let counter = 0;
const now = () => Date.now();
const record = (value: unknown): Record<string, unknown> =>
  value && typeof value === "object" ? (value as Record<string, unknown>) : {};

function makeEvent(hook: string, payload: unknown, phase: IslandEvent["phase"], attention: IslandEvent["attention"]): IslandEvent {
  const fields = Object.entries(record(payload))
    .filter(([key]) => ["command", "path", "tool", "name", "args"].includes(key))
    .map(([k, v]) => ({ k, v: typeof v === "string" ? v : JSON.stringify(v) }));
  return {
    v: 1,
    id: `pi-${hook}-${now()}-${counter++}`,
    ts: now(),
    source: {
      kind: "pi",
      sessionId: String(record(payload).sessionId ?? "pi-unknown"),
      zone: "pi",
      label: "Pi session",
    },
    phase,
    attention,
    title: `Pi ${hook.replaceAll("_", " ")}`,
    fields,
  };
}

const approvalActions: IslandEvent["actions"] = [
  { id: "allow_once", label: "允许一次", style: "primary", reply: { behavior: "allow", scope: "once" } },
  { id: "allow_session", label: "本会话允许", style: "secondary", reply: { behavior: "allow", scope: "session" } },
  { id: "deny", label: "拒绝", style: "danger", reply: { behavior: "deny" } },
];

/** Undefined means "no decision": Pi must use its native prompt. */
export function decisionToPi(decision: DecisionEnvelope | null): unknown | undefined {
  const behavior = decision?.reply?.behavior;
  if (behavior === "deny") return { block: true };
  if (behavior === "modify") return { args: decision?.reply?.updatedInput };
  if (behavior === "allow") return undefined;
  return undefined;
}

export async function handleToolCall(payload: unknown): Promise<unknown | undefined> {
  const event: IslandEvent = {
    ...makeEvent("tool_call", payload, "waiting", "blocking"),
    actions: approvalActions,
    deadline: now() + 90_000,
  };
  const decision = await sendAndWait(event).catch(() => null);
  return decisionToPi(decision);
}

for (const hook of HOOKS) {
  pi.on(hook, (payload) => {
    if (hook === "tool_call") return handleToolCall(payload);
    const phase = hook.includes("end") ? "completed" : hook === "tool_result" ? "working" : "working";
    return sendAndWait(makeEvent(hook, payload, phase, "none")).catch(() => null);
  });
}
