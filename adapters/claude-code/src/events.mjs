import { randomUUID } from "node:crypto";

export const FINGERPRINT = "floating-claude-code-adapter-v1";
export const HOOK_EVENTS = [
  "SessionStart",
  "UserPromptSubmit",
  "PreToolUse",
  "PermissionRequest",
  "PostToolUse",
  "Notification",
  "Stop",
  "SubagentStop",
];

const APPROVAL_TIMEOUT_MS = 90_000;
const SHAPES = {
  SessionStart: ["idle", "none", "Claude Code session started"],
  UserPromptSubmit: ["working", "none", "Claude Code prompt submitted"],
  PreToolUse: ["working", "none", "Claude Code tool call"],
  PermissionRequest: ["waiting", "blocking", "Claude Code requests permission"],
  PostToolUse: ["completed", "notify", "Claude Code tool finished"],
  Notification: ["completed", "notify", "Claude Code notification"],
  Stop: ["completed", "notify", "Claude Code stopped"],
  SubagentStop: ["completed", "notify", "Claude Code subagent stopped"],
};

const HIGH_RISK_PATTERNS = [
  "rm -rf",
  "sudo ",
  "git push --force",
  "--force-with-lease",
  "curl ",
  "wget ",
  "| sh",
  "| bash",
  "dd if=",
  "http://",
  "https://",
];

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const text = (value) => (typeof value === "string" && value.length > 0 ? value : null);

function splitShellCommand(command) {
  if (command.includes("$(") || command.includes("`") || /[|;&\n]\s*$/.test(command)) return [];
  const parts = [];
  let current = "";
  let quote = null;
  for (let index = 0; index < command.length; index += 1) {
    const character = command[index];
    if (quote) {
      current += character;
      if (character === "\\" && quote === '"' && index + 1 < command.length) current += command[++index];
      else if (character === quote) quote = null;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
      current += character;
      continue;
    }
    if (character === "\\" && index + 1 < command.length) {
      current += character + command[++index];
      continue;
    }
    let separator = null;
    if (character === "&" && command[index + 1] === "&") separator = "&&";
    else if (character === "|" && command[index + 1] === "|") separator = "||";
    else if (character === "|" && command[index + 1] === "&") separator = "|&";
    else if (character === "|" || character === ";" || character === "\n") separator = character;
    else if (character === "&" && command[index + 1] !== ">") separator = "&";
    if (separator) {
      const part = current.trim();
      if (part) parts.push(part);
      current = "";
      index += separator.length - 1;
      continue;
    }
    current += character;
  }
  const last = current.trim();
  if (last) parts.push(last);
  return parts;
}

function shellWords(command) {
  const words = [];
  let current = "";
  let quote = null;
  let active = false;
  for (const character of command) {
    if (quote) {
      if (character === quote) quote = null;
      else current += character;
      continue;
    }
    if (character === '"' || character === "'") {
      quote = character;
      active = true;
      continue;
    }
    if (/\s/.test(character)) {
      if (active) {
        words.push(current);
        current = "";
        active = false;
      }
      continue;
    }
    current += character;
    active = true;
  }
  if (active) words.push(current);
  return words;
}

function exactFileRule(toolName, target) {
  if (!target || target.includes("*") || target.startsWith("~") || target === "/dev/null") return null;
  return { toolName, ruleContent: target };
}

function fileRules(parts) {
  const rules = [];
  for (const part of parts) {
    const words = shellWords(part);
    for (let index = 0; index < words.length; index += 1) {
      const word = words[index];
      let toolName = null;
      let target = null;
      if (/^\d*>>?$/.test(word)) {
        toolName = "Edit";
        target = words[index + 1];
      } else if (/^\d*>>?.+/.test(word)) {
        toolName = "Edit";
        target = word.replace(/^\d*>>?/, "");
      } else if (/^\d*<$/.test(word)) {
        toolName = "Read";
        target = words[index + 1];
      } else if (/^\d*<.+/.test(word)) {
        toolName = "Read";
        target = word.replace(/^\d*</, "");
      }
      const rule = toolName ? exactFileRule(toolName, target) : null;
      if (rule) rules.push(rule);
    }
    const tee = words.findIndex((word) => word === "tee" || word.endsWith("/tee"));
    if (tee >= 0) {
      for (const word of words.slice(tee + 1)) {
        if (word.startsWith("-")) continue;
        const rule = exactFileRule("Edit", word);
        if (rule) rules.push(rule);
      }
    }
  }
  const seen = new Set();
  return rules.filter((rule) => {
    const key = `${rule.toolName}:${rule.ruleContent}`;
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
}

/** Exact, non-wildcard rules derived from the tool input, never from permission_suggestions. */
export function permanentRules(toolName, toolInput) {
  const input = isObject(toolInput) ? toolInput : {};
  const name = text(toolName);
  if (!name) return [];
  if (name === "Bash" || name === "PowerShell") {
    const command = text(input.command);
    if (!command) return [];
    const parts = splitShellCommand(command);
    if (parts.length === 0 || parts.some((part) => part.includes("*"))) return [];
    return [
      ...parts.map((ruleContent) => ({ toolName: name, ruleContent })),
      ...fileRules(parts),
    ];
  }
  const specifier =
    text(input.file_path) ?? text(input.notebook_path) ?? text(input.path) ?? text(input.url);
  if (!specifier || specifier.includes("*")) return [];
  return [{ toolName: name, ruleContent: specifier }];
}

function toolFields(name, input) {
  const fields = [];
  const toolInput = isObject(input.tool_input) ? input.tool_input : {};
  const toolName = text(input.tool_name);
  const toolEvent = ["PreToolUse", "PermissionRequest", "PostToolUse"].includes(name);
  if (toolEvent && toolName) fields.push({ k: "tool", v: toolName });
  for (const [key, value] of Object.entries(toolInput)) {
    if (["command", "file_path", "path", "notebook_path", "url"].includes(key) && text(value)) {
      fields.push({ k: key === "notebook_path" ? "path" : key, v: value });
    }
  }
  if (name === "Notification" && text(input.message)) fields.push({ k: "notification", v: input.message });
  if (text(input.cwd)) fields.push({ k: "cwd", v: input.cwd });
  if (name === "UserPromptSubmit" && capturePromptEnabled() && text(input.prompt)) {
    fields.push({ k: "prompt", v: input.prompt });
  }
  if (name === "PermissionRequest" || name === "PreToolUse") {
    fields.push({ k: "rule", v: `${name}(${toolName ?? "*"}) → ask` });
  }
  return fields;
}

function capturePromptEnabled() {
  const value = process.env.FLOATING_CLAUDE_CAPTURE_PROMPT;
  return value === "1" || (typeof value === "string" && value.toLowerCase() === "true");
}

export function translateHook(input, now = Date.now()) {
  if (!isObject(input)) return null;
  const name = input.hook_event_name;
  const shape = SHAPES[name];
  if (!shape) return null;
  const [phase, attention, title] = shape;
  const sessionId = text(input.session_id) ?? "claude-unknown";
  const fields = toolFields(name, input);
  const command = fields.find((field) => field.k === "command")?.v ?? "";
  const lowered = command.toLowerCase();
  const reasons = HIGH_RISK_PATTERNS.filter((pattern) => lowered.includes(pattern));
  const event = {
    v: 1,
    id: `cc-${sessionId}-${name}-${text(input.tool_use_id) ?? randomUUID()}`,
    ts: now,
    source: {
      kind: "other",
      sessionId,
      zone: "other",
      label: "Claude Code",
    },
    phase,
    attention,
    title: command && name === "PermissionRequest" ? `Claude Code asks: ${command}` : title,
    detail: text(input.tool_name) ? `Tool: ${input.tool_name}` : undefined,
    fields,
  };
  if (reasons.length > 0) event.risk = { level: "high", reasons };
  if (name === "PermissionRequest") {
    event.actions = [
      { id: "allow_once", label: "允许一次", style: "primary", reply: { behavior: "allow", scope: "once" } },
      { id: "allow_session", label: "本会话允许", style: "secondary", reply: { behavior: "allow", scope: "session" } },
      { id: "allow_always", label: "本机永远允许", style: "secondary", reply: { behavior: "allow", scope: "always" } },
      { id: "deny", label: "拒绝", style: "danger", reply: { behavior: "deny" } },
    ];
    event.deadline = now + APPROVAL_TIMEOUT_MS;
  }
  return event;
}

function toolInputUpdate(reply, input) {
  const raw = text(reply.updatedInput);
  if (!raw) return null;
  const original = isObject(input.tool_input) ? input.tool_input : {};
  let parsed = null;
  try {
    parsed = JSON.parse(raw);
  } catch {
    parsed = null;
  }
  if (isObject(parsed)) return { ...original, ...parsed };
  if (input.tool_name === "Bash" || input.tool_name === "PowerShell") return { ...original, command: raw };
  return null;
}

function permissionUpdates(decision, input) {
  const scope = decision.reply.scope;
  if (scope !== "session" && scope !== "always") return undefined;
  if (scope === "always") {
    const rules = permanentRules(input.tool_name, input.tool_input);
    if (rules.length === 0) return undefined;
    return [{ type: "addRules", rules, behavior: "allow", destination: "localSettings" }];
  }
  const destination = "session";
  const suggestions = Array.isArray(input.permission_suggestions) ? input.permission_suggestions : [];
  if (suggestions.some(isObject)) {
    return suggestions.filter(isObject).map((entry) => ({ ...entry, destination }));
  }
  const toolName = text(input.tool_name) ?? "*";
  const toolInput = isObject(input.tool_input) ? input.tool_input : {};
  const ruleContent = text(toolInput.command) ?? text(toolInput.file_path) ?? text(toolInput.path);
  const rule = { toolName, ...(ruleContent ? { ruleContent } : {}) };
  return [{ type: "addRules", rules: [rule], behavior: "allow", destination }];
}

/** Returns null for every failure path so Claude Code falls back to its own prompt. */
export function decisionToHookOutput(decision, input) {
  if (!isObject(decision) || decision.outcome !== "decided" || !isObject(decision.reply)) return null;
  const reply = decision.reply;
  let result;
  if (reply.behavior === "allow") {
    result = { behavior: "allow" };
    const updatedInput = toolInputUpdate(reply, input ?? {});
    if (updatedInput) result.updatedInput = updatedInput;
    const updatedPermissions = permissionUpdates(decision, input ?? {});
    if (updatedPermissions) result.updatedPermissions = updatedPermissions;
  } else if (reply.behavior === "deny") {
    result = {
      behavior: "deny",
      message: text(reply.message) ?? text(decision.reason) ?? "Floating island denied this request",
    };
    if (reply.interrupt === true) result.interrupt = true;
  } else if (reply.behavior === "modify") {
    const updatedInput = toolInputUpdate(reply, input ?? {});
    if (!updatedInput) return null;
    result = { behavior: "allow", updatedInput };
  } else {
    return null;
  }
  return { hookSpecificOutput: { hookEventName: "PermissionRequest", decision: result } };
}
