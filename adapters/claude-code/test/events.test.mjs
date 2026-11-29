import test from "node:test";
import assert from "node:assert/strict";
import { decisionToHookOutput, translateHook, HOOK_EVENTS } from "../src/events.mjs";

const NOW = 1_800_000_000_000;
const session = "cc-session-1";

function hook(name, extra = {}) {
  return {
    session_id: session,
    cwd: "D:/Amp/scratch/claude-e2e",
    hook_event_name: name,
    permission_mode: "default",
    ...extra,
  };
}

function decision(reply, extra = {}) {
  return {
    v: 1,
    eventId: "evt-1",
    sessionId: session,
    outcome: "decided",
    actionId: "allow_once",
    reply,
    decidedAt: NOW,
    ...extra,
  };
}

test("all eight Claude Code hooks translate into the unified event model", () => {
  for (const name of HOOK_EVENTS) {
    const event = translateHook(hook(name, { tool_name: "Bash", tool_input: { command: "echo OK" } }), NOW);
    assert.ok(event, `${name} must translate`);
    assert.equal(event.v, 1);
    assert.equal(event.source.kind, "other");
    assert.equal(event.source.zone, "other");
    assert.equal(event.source.sessionId, session);
    assert.equal(event.source.label, "Claude Code");
    assert.ok(event.id.startsWith("cc-"));
    assert.equal(event.ts, NOW);
    assert.ok(["idle", "working", "waiting", "completed", "error"].includes(event.phase));
    assert.ok(["none", "notify", "blocking"].includes(event.attention));
    assert.equal(event.fields.some((field) => field.k === "tool"), ["PreToolUse", "PermissionRequest", "PostToolUse"].includes(name));
  }
});

test("PermissionRequest is blocking and carries the raw command and a deadline", () => {
  const event = translateHook(
    hook("PermissionRequest", { tool_name: "Bash", tool_input: { command: "rm -rf ./build" } }),
    NOW,
  );
  assert.equal(event.phase, "waiting");
  assert.equal(event.attention, "blocking");
  assert.equal(event.deadline, NOW + 90_000);
  assert.deepEqual(event.fields.find((field) => field.k === "command").v, "rm -rf ./build");
  assert.ok(event.actions.length <= 3);
  assert.deepEqual(event.actions.map((action) => action.id), ["allow_once", "allow_session", "deny"]);
  assert.equal(event.actions[0].reply.behavior, "allow");
  assert.equal(event.actions[0].reply.scope, "once");
});

test("prompt text is not put on the wire unless explicitly enabled", () => {
  const input = hook("UserPromptSubmit", { prompt: "SECRET_FULL_PROMPT" });
  const event = translateHook(input, NOW);
  assert.ok(!JSON.stringify(event).includes("SECRET_FULL_PROMPT"));
  process.env.FLOATING_CLAUDE_CAPTURE_PROMPT = "1";
  try {
    const captured = translateHook(input, NOW);
    assert.equal(captured.fields.find((field) => field.k === "prompt").v, "SECRET_FULL_PROMPT");
  } finally {
    delete process.env.FLOATING_CLAUDE_CAPTURE_PROMPT;
  }
});

test("allow once returns only behavior=allow", () => {
  const output = decisionToHookOutput(decision({ behavior: "allow", scope: "once" }), hook("PermissionRequest"));
  assert.deepEqual(output, {
    hookSpecificOutput: { hookEventName: "PermissionRequest", decision: { behavior: "allow" } },
  });
});

test("allow for the session writes an in-memory permission rule", () => {
  const input = hook("PermissionRequest", { tool_name: "Bash", tool_input: { command: "echo OK" } });
  const output = decisionToHookOutput(decision({ behavior: "allow", scope: "session" }), input);
  const rule = output.hookSpecificOutput.decision.updatedPermissions[0];
  assert.equal(rule.type, "addRules");
  assert.equal(rule.behavior, "allow");
  assert.equal(rule.destination, "session");
  assert.equal(rule.rules[0].toolName, "Bash");
  assert.equal(rule.rules[0].ruleContent, "echo OK");
});

test("allow forever writes a persistent rule to localSettings", () => {
  const input = hook("PermissionRequest", { tool_name: "Bash", tool_input: { command: "echo OK" } });
  const output = decisionToHookOutput(decision({ behavior: "allow", scope: "always" }), input);
  assert.equal(output.hookSpecificOutput.decision.updatedPermissions[0].destination, "localSettings");
});

test("permission suggestions from Claude Code are echoed for a session allow", () => {
  const input = hook("PermissionRequest", {
    tool_name: "Bash",
    tool_input: { command: "echo OK" },
    permission_suggestions: [{ type: "addRules", rules: [{ toolName: "Bash", ruleContent: "echo OK" }], behavior: "allow", destination: "localSettings" }],
  });
  const output = decisionToHookOutput(decision({ behavior: "allow", scope: "session" }), input);
  assert.deepEqual(output.hookSpecificOutput.decision.updatedPermissions, [
    { type: "addRules", rules: [{ toolName: "Bash", ruleContent: "echo OK" }], behavior: "allow", destination: "session" },
  ]);
});

test("updatedInput is merged into the original tool input", () => {
  const input = hook("PermissionRequest", { tool_name: "Bash", tool_input: { command: "echo OLD", description: "demo" } });
  const output = decisionToHookOutput(decision({ behavior: "modify", updatedInput: "echo NEW" }), input);
  assert.deepEqual(output.hookSpecificOutput.decision, {
    behavior: "allow",
    updatedInput: { command: "echo NEW", description: "demo" },
  });
});

test("deny carries message and interrupt", () => {
  const output = decisionToHookOutput(
    decision({ behavior: "deny", message: "blocked by island", interrupt: true }),
    hook("PermissionRequest"),
  );
  assert.deepEqual(output.hookSpecificOutput.decision, {
    behavior: "deny",
    message: "blocked by island",
    interrupt: true,
  });
});

test("no decision, fallback and unknown behavior produce no output", () => {
  const input = hook("PermissionRequest");
  assert.equal(decisionToHookOutput(null, input), null);
  assert.equal(decisionToHookOutput(undefined, input), null);
  for (const outcome of ["timeout", "unavailable", "invalid", "no_decision"]) {
    assert.equal(decisionToHookOutput(decision({ behavior: "allow" }, { outcome }), input), null);
  }
  assert.equal(decisionToHookOutput(decision({ behavior: "none" }), input), null);
  assert.equal(decisionToHookOutput(decision({ behavior: "allow" }, { reply: null }), input), null);
  assert.equal(decisionToHookOutput(decision({ behavior: "modify" }), input), null);
});
