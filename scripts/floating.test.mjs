import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";

const repo = path.resolve(import.meta.dirname, "..");
const cli = path.join(repo, "scripts", "floating.mjs");
const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");

function tempHome() {
  return mkdtempSync(path.join(tmpdir(), "floating-cli-test-"));
}

function targetPaths(home) {
  return {
    amp: path.join(home, ".config", "amp", "plugins", "floating-island.ts"),
    pi: path.join(home, ".pi", "agent", "extensions", "floating-island.ts"),
    claudeCode: path.join(home, ".claude", "settings.json"),
  };
}

function run(home, args) {
  return spawnSync(process.execPath, [cli, ...args], {
    cwd: repo,
    encoding: "utf8",
    env: {
      ...process.env,
      FLOATING_HOME: home,
      CLAUDE_SETTINGS_PATH: targetPaths(home).claudeCode,
    },
  });
}

function seedHome(home) {
  const targets = targetPaths(home);
  mkdirSync(path.dirname(targets.amp), { recursive: true });
  mkdirSync(path.dirname(targets.pi), { recursive: true });
  mkdirSync(path.dirname(targets.claudeCode), { recursive: true });
  const orca = path.join(path.dirname(targets.amp), "orca-agent-status.ts");
  writeFileSync(orca, "// unrelated user plugin\n", "utf8");
  writeFileSync(targets.claudeCode, '{"env":{},"model":"keep-me"}\n', "utf8");
  return {
    targets,
    orca,
    orcaSha: sha(readFileSync(orca)),
    claudeSha: sha(readFileSync(targets.claudeCode)),
  };
}

test("plugin templates register through the host-provided default export", () => {
  for (const name of ["amp", "pi"]) {
    const template = readFileSync(path.join(repo, "scripts", "templates", `${name}-island.ts`), "utf8");
    assert.match(template, /export default function/, `${name} must export a registration function`);
    assert.doesNotMatch(template, /declare const (amp|pi)/, `${name} must not rely on an undeclared global`);
  }
});

test("status reports all three adapters absent before enable", () => {
  const home = tempHome();
  try {
    const seeded = seedHome(home);
    const result = run(home, ["adapters", "status"]);
    assert.equal(result.status, 0, result.stderr + result.stdout);
    for (const name of ["amp", "pi", "claude-code"]) {
      assert.match(result.stdout, new RegExp(`ADAPTER ${name} .*installed=false`));
    }
    assert.equal(sha(readFileSync(seeded.targets.claudeCode)), seeded.claudeSha);
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

test("enable records fingerprints and backups; disable restores exact SHA", () => {
  const home = tempHome();
  try {
    const seeded = seedHome(home);
    const enable = run(home, ["adapters", "enable", "amp", "pi", "claude-code"]);
    assert.equal(enable.status, 0, enable.stderr + enable.stdout);
    assert.match(enable.stdout, /BACKUP .*sha256=[0-9a-f]{64}/);
    assert.match(enable.stdout, /INSTALLED events=8/);
    assert.match(enable.stdout, /MANIFEST adapter=amp /);
    assert.match(enable.stdout, /MANIFEST adapter=pi /);
    assert.match(enable.stdout, /MANIFEST adapter=claude-code /);
    assert.ok(existsSync(seeded.targets.amp));
    assert.ok(existsSync(seeded.targets.pi));
    assert.notEqual(sha(readFileSync(seeded.targets.claudeCode)), seeded.claudeSha);

    const status = run(home, ["adapters", "status"]);
    assert.equal(status.status, 0, status.stderr + status.stdout);
    for (const name of ["amp", "pi", "claude-code"]) {
      assert.match(status.stdout, new RegExp(`ADAPTER ${name} .*fingerprint=OK.*sha_match=true`), status.stdout);
      assert.match(status.stdout, new RegExp(`ADAPTER ${name} .*backup=`), status.stdout);
    }
    assert.match(status.stdout, /SUMMARY installed=3\/3 fingerprint_ok=3\/3 sha_ok=3\/3/);

    const disable = run(home, ["adapters", "disable", "amp", "pi", "claude-code"]);
    assert.equal(disable.status, 0, disable.stderr + disable.stdout);
    assert.match(disable.stdout, new RegExp(`RESTORED path=.*sha256=${seeded.claudeSha} expected=${seeded.claudeSha}`));
    assert.equal(sha(readFileSync(seeded.targets.claudeCode)), seeded.claudeSha);
    assert.equal(existsSync(seeded.targets.amp), false);
    assert.equal(existsSync(seeded.targets.pi), false);
    assert.equal(sha(readFileSync(seeded.orca)), seeded.orcaSha);

    const after = run(home, ["adapters", "status"]);
    assert.equal(after.status, 0, after.stderr + after.stdout);
    for (const name of ["amp", "pi", "claude-code"]) {
      assert.match(after.stdout, new RegExp(`ADAPTER ${name} .*installed=false`));
    }
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

test("second enable is idempotent and creates no extra backup", () => {
  const home = tempHome();
  try {
    const seeded = seedHome(home);
    const first = run(home, ["adapters", "enable", "amp", "pi", "claude-code"]);
    assert.equal(first.status, 0, first.stderr + first.stdout);
    const baselineSha = sha(readFileSync(seeded.targets.claudeCode));
    const second = run(home, ["adapters", "enable", "amp", "pi", "claude-code"]);
    assert.equal(second.status, 0, second.stderr + second.stdout);
    assert.equal((second.stdout.match(/BACKUP /g) ?? []).length, 0, second.stdout);
    assert.match(second.stdout, /SKIP already installed fingerprint=OK adapter=amp/);
    assert.equal(sha(readFileSync(seeded.targets.claudeCode)), baselineSha);
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

test("disable refuses drift instead of deleting edited plugin files", () => {
  const home = tempHome();
  try {
    const seeded = seedHome(home);
    assert.equal(run(home, ["adapters", "enable", "amp"]).status, 0);
    const installed = readFileSync(seeded.targets.amp);
    writeFileSync(seeded.targets.amp, `${installed.toString("utf8")}\n// user edit\n`, "utf8");

    const status = run(home, ["adapters", "status"]);
    assert.match(status.stdout, /ADAPTER amp .*sha_match=false/);

    const drifted = run(home, ["adapters", "disable", "amp"]);
    assert.notEqual(drifted.status, 0);
    assert.match(drifted.stdout, /REFUSE drift adapter=amp/);
    assert.ok(existsSync(seeded.targets.amp));

    writeFileSync(seeded.targets.amp, installed);
    const clean = run(home, ["adapters", "disable", "amp"]);
    assert.equal(clean.status, 0, clean.stderr + clean.stdout);
    assert.equal(existsSync(seeded.targets.amp), false);
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});

test("status detects a replaced fingerprint", () => {
  const home = tempHome();
  try {
    const seeded = seedHome(home);
    assert.equal(run(home, ["adapters", "enable", "amp"]).status, 0);
    const content = readFileSync(seeded.targets.amp, "utf8");
    assert.match(content, /floating-adapter-v2-amp/);
    writeFileSync(seeded.targets.amp, content.replaceAll("floating-adapter-v2-amp", "someone-else"), "utf8");
    const status = run(home, ["adapters", "status", "amp"]);
    assert.match(status.stdout, /ADAPTER amp .*fingerprint=BAD/);
    assert.match(status.stdout, /SUMMARY installed=0\/1 fingerprint_ok=0\/1/);
  } finally {
    rmSync(home, { recursive: true, force: true });
  }
});
