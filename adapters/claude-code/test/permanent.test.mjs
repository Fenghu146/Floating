import test from "node:test";
import assert from "node:assert/strict";
import { decisionToHookOutput, permanentRules, translateHook } from "../src/events.mjs";

const NOW = 1_800_000_000_000;

function hook(input = {}) {
  return {
    session_id: "permanent-session",
    cwd: "D:/Amp/scratch/permanent-e2e",
    hook_event_name: "PermissionRequest",
    permission_mode: "default",
    tool_name: "Bash",
    tool_input: {},
    ...input,
  };
}

function decision() {
  return {
    v: 1,
    eventId: "evt-permanent",
    sessionId: "permanent-session",
    outcome: "decided",
    actionId: "allow_always",
    reply: { behavior: "allow", scope: "always" },
    decidedAt: NOW,
  };
}

test("permanent scope is an explicit action in the approval card", () => {
  const event = translateHook(hook({ tool_input: { command: "npm run test:unit" } }), NOW);
  assert.deepEqual(
    event.actions.map((action) => [action.id, action.label, action.reply.scope]),
    [
      ["allow_once", "允许一次", "once"],
      ["allow_session", "本会话允许", "session"],
      ["allow_always", "本机永远允许", "always"],
      ["deny", "拒绝", undefined],
    ],
  );
});

test("permanent allow ignores addDirectories suggestions and builds a Bash rule from tool_input", () => {
  const input = hook({
    tool_input: { command: "npm run test:unit" },
    permission_suggestions: [
      { type: "addDirectories", directories: ["D:/Amp/scratch/permanent-e2e"], destination: "session" },
    ],
  });
  const output = decisionToHookOutput(decision(), input);
  assert.deepEqual(output.hookSpecificOutput.decision.updatedPermissions, [
    {
      type: "addRules",
      rules: [{ toolName: "Bash", ruleContent: "npm run test:unit" }],
      behavior: "allow",
      destination: "localSettings",
    },
  ]);
});

test("permanent rules keep arguments, pipes and && exact without wildcards", () => {
  assert.deepEqual(permanentRules("Bash", { command: "npm run test:unit -- --watch" }), [
    { toolName: "Bash", ruleContent: "npm run test:unit -- --watch" },
  ]);
  assert.deepEqual(permanentRules("Bash", { command: "npm run test:unit | tee result.txt" }), [
    { toolName: "Bash", ruleContent: "npm run test:unit" },
    { toolName: "Bash", ruleContent: "tee result.txt" },
    { toolName: "Edit", ruleContent: "result.txt" },
  ]);
  assert.deepEqual(permanentRules("Bash", { command: "npm run test:unit && echo DONE" }), [
    { toolName: "Bash", ruleContent: "npm run test:unit" },
    { toolName: "Bash", ruleContent: "echo DONE" },
  ]);
});

test("permanent rules also allow the exact output-redirect target", () => {
  assert.deepEqual(permanentRules("Bash", { command: "printf PERMANENT_OK > result.txt" }), [
    { toolName: "Bash", ruleContent: "printf PERMANENT_OK > result.txt" },
    { toolName: "Edit", ruleContent: "result.txt" },
  ]);
});

test("quoted shell operators stay inside one exact rule", () => {
  assert.deepEqual(permanentRules("Bash", { command: 'printf "%s" "a && b | c"' }), [
    { toolName: "Bash", ruleContent: 'printf "%s" "a && b | c"' },
  ]);
});

test("a literal star never becomes a wildcard allow rule", () => {
  assert.deepEqual(permanentRules("Bash", { command: "find . -name '*.tmp'" }), []);
  const output = decisionToHookOutput(decision(), hook({ tool_input: { command: "find . -name '*.tmp'" } }));
  assert.equal(output.hookSpecificOutput.decision.updatedPermissions, undefined);
});

test("once and session scope never persist a localSettings rule", () => {
  const input = hook({ tool_input: { command: "npm run test:unit" } });
  for (const scope of ["once", "session"]) {
    const result = decisionToHookOutput(
      { ...decision(), reply: { behavior: "allow", scope } },
      input,
    );
    const updates = result.hookSpecificOutput.decision.updatedPermissions ?? [];
    assert.ok(!updates.some((update) => update.destination === "localSettings"), scope);
  }
});
