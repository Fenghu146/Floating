import { appendFileSync, mkdirSync } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";
import { sendAndWait } from "@floating/protocol-client";
import { decisionToHookOutput, permanentRules, translateHook } from "./events.mjs";

const APPROVAL_WAIT_MS = 95_000;
const OBSERVE_WAIT_MS = 1_500;

function log(line) {
  const file = process.env.FLOATING_CLAUDE_LOG
    ? path.resolve(process.env.FLOATING_CLAUDE_LOG)
    : path.join(homedir(), ".floating", "claude-code-adapter.log");
  try {
    mkdirSync(path.dirname(file), { recursive: true });
    appendFileSync(file, `${new Date().toISOString()} ${line}\n`, "utf8");
  } catch {
    // A failed log write must never become a decision or block the tool.
  }
}

async function readStdin() {
  const chunks = [];
  for await (const chunk of process.stdin) chunks.push(chunk);
  return Buffer.concat(chunks);
}

async function main() {
  const raw = await readStdin();
  let input;
  try {
    input = JSON.parse(raw.toString("utf8"));
  } catch (error) {
    log(`PARSE_FAILED bytes=${raw.length} error=${error.message}`);
    return;
  }
  const event = translateHook(input);
  if (!event) {
    log(`SKIP unsupported hook=${String(input?.hook_event_name)}`);
    return;
  }
  const blocking = event.attention === "blocking";
  log(
    `PENDING event=${event.id} hook=${input.hook_event_name} session=${event.source.sessionId} blocking=${blocking} command=${event.fields.find((field) => field.k === "command")?.v ?? "-"}`,
  );
  const started = Date.now();
  let decision = null;
  try {
    decision = await sendAndWait(event, { timeoutMs: blocking ? APPROVAL_WAIT_MS : OBSERVE_WAIT_MS });
  } catch (error) {
    log(`TRANSPORT_FAILED event=${event.id} error=${error.message}`);
  }
  const elapsedMs = Date.now() - started;
  log(
    `HOOK event=${event.id} hook=${input.hook_event_name} session=${event.source.sessionId} blocking=${blocking} elapsed_ms=${elapsedMs} outcome=${decision?.outcome ?? "no_decision"} behavior=${decision?.reply?.behavior ?? "none"}`,
  );
  if (!blocking) return;
  if (decision?.reply?.scope === "always") {
    const rules = permanentRules(input.tool_name, input.tool_input);
    log(
      rules.length > 0
        ? `PERMANENT rules=${rules.length} destination=localSettings command=${rules.map((rule) => rule.ruleContent).join(" | ")}`
        : "SKIP permanent rule: no safe specifier in tool_input",
    );
  }
  const output = decisionToHookOutput(decision, input);
  if (output) process.stdout.write(`${JSON.stringify(output)}\n`);
}

main()
  .catch((error) => log(`HOOK_FAILED error=${error.message}`))
  .finally(() => {
    // No exit code is a decision: every failure leaves Claude Code's own prompt in charge.
    process.exitCode = 0;
  });
