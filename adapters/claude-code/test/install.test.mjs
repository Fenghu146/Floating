import test from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { FINGERPRINT, hookCommand, installHooks, uninstallHooks } from "../src/install-hooks.mjs";
import { HOOK_EVENTS } from "../src/events.mjs";

const sha256 = (path) => createHash("sha256").update(readFileSync(path)).digest("hex");

function fixture() {
  const dir = mkdtempSync(join(tmpdir(), "floating-cc-hooks-"));
  const settingsPath = join(dir, "settings.json");
  const original = JSON.stringify(
    {
      model: "sonnet",
      hooks: {
        PermissionRequest: [
          { matcher: "*", hooks: [{ type: "command", command: "orca-hook", timeout: 10 }] },
        ],
      },
      statusLine: { type: "command", command: "orca-statusline" },
    },
    null,
    2,
  );
  writeFileSync(settingsPath, original, "utf8");
  return { dir, settingsPath, original, originalSha: sha256(settingsPath) };
}

test("install merges all eight events, keeps other hooks, and records a backup SHA", () => {
  const { dir, settingsPath, original, originalSha } = fixture();
  const result = installHooks({ settingsPath });
  assert.equal(result.status, "installed");
  const settings = JSON.parse(readFileSync(settingsPath, "utf8"));
  for (const event of HOOK_EVENTS) {
    const entries = settings.hooks[event];
    assert.ok(Array.isArray(entries) && entries.length > 0, `${event} entries`);
    assert.ok(JSON.stringify(entries).includes(FINGERPRINT), `${event} fingerprint`);
    assert.equal(entries.length, event === "PermissionRequest" ? 2 : 1);
  }
  assert.equal(settings.statusLine.command, "orca-statusline");
  assert.ok(settings.hooks.PermissionRequest.some((entry) => JSON.stringify(entry).includes("orca-hook")));
  const manifest = JSON.parse(readFileSync(join(dir, "floating-adapter-install.json"), "utf8"));
  assert.equal(manifest.originalSha256, originalSha);
  assert.equal(readFileSync(manifest.backupPath, "utf8"), original);
});

test("install is idempotent and does not overwrite the original SHA", () => {
  const { dir, settingsPath, originalSha } = fixture();
  installHooks({ settingsPath });
  const afterFirst = sha256(settingsPath);
  const second = installHooks({ settingsPath });
  assert.equal(second.status, "unchanged");
  assert.equal(sha256(settingsPath), afterFirst);
  assert.equal(JSON.parse(readFileSync(join(dir, "floating-adapter-install.json"), "utf8")).originalSha256, originalSha);
});

test("uninstall restores the exact original bytes and SHA", () => {
  const { settingsPath, originalSha } = fixture();
  installHooks({ settingsPath });
  assert.notEqual(sha256(settingsPath), originalSha);
  const result = uninstallHooks({ settingsPath });
  assert.equal(result.status, "restored");
  assert.equal(sha256(settingsPath), originalSha);
});

test("uninstall after user edits removes only our entries", () => {
  const { settingsPath } = fixture();
  installHooks({ settingsPath });
  const settings = JSON.parse(readFileSync(settingsPath, "utf8"));
  settings.model = "edited-by-user";
  writeFileSync(settingsPath, JSON.stringify(settings, null, 2), "utf8");
  const result = uninstallHooks({ settingsPath });
  assert.equal(result.status, "pruned");
  const after = JSON.parse(readFileSync(settingsPath, "utf8"));
  assert.equal(after.model, "edited-by-user");
  assert.equal(after.hooks.PermissionRequest.length, 1);
  assert.ok(JSON.stringify(after).includes("orca-hook"));
  assert.ok(!JSON.stringify(after).includes(FINGERPRINT));
});

test("hook command carries the fingerprint and points at hook.mjs", () => {
  const command = hookCommand();
  assert.ok(command.includes(FINGERPRINT));
  assert.ok(command.includes("hook.mjs"));
});
