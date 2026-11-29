#!/usr/bin/env node
// Daily-driver commands for Floating.
//   node scripts/floating.mjs adapters enable|disable|status [amp pi claude-code]
//   node scripts/floating.mjs autostart enable|disable|status|uninstall
//   node scripts/floating.mjs uninstall
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";
import { FINGERPRINT as CLAUDE_FINGERPRINT, HOOK_EVENTS } from "../adapters/claude-code/src/events.mjs";

const repo = path.resolve(import.meta.dirname, "..");
const home = process.env.FLOATING_HOME ? path.resolve(process.env.FLOATING_HOME) : homedir();
const manifestDir = path.join(home, ".floating", "adapters");
const fingerprints = {
  amp: "floating-adapter-v2-amp",
  pi: "floating-adapter-v2-pi",
  "claude-code": CLAUDE_FINGERPRINT,
};
const pluginTargets = {
  amp: path.join(home, ".config", "amp", "plugins", "floating-island.ts"),
  pi: path.join(home, ".pi", "agent", "extensions", "floating-island.ts"),
};
const claudeTarget = process.env.CLAUDE_SETTINGS_PATH
  ? path.resolve(process.env.CLAUDE_SETTINGS_PATH)
  : path.join(home, ".claude", "settings.json");
const allNames = ["amp", "pi", "claude-code"];

const sha = (bytes) => createHash("sha256").update(bytes).digest("hex");
const read = (target) => (existsSync(target) ? readFileSync(target) : null);
const manifestPath = (name) => path.join(manifestDir, `${name}.json`);
const upstreamClaudeManifest = () => path.join(path.dirname(claudeTarget), "floating-adapter-install.json");

function atomicWrite(target, bytes) {
  mkdirSync(path.dirname(target), { recursive: true });
  const temporary = path.join(path.dirname(target), `floating-cli-${process.pid}-${Date.now()}`);
  writeFileSync(temporary, bytes);
  renameSync(temporary, target);
}

function backupOf(target, bytes) {
  const stamp = new Date().toISOString().replaceAll(/[:.]/g, "-");
  const destination = `${target}.floating-backup-${stamp}-${sha(bytes).slice(0, 12)}`;
  copyFileSync(target, destination);
  return destination;
}

function readJson(target) {
  if (!existsSync(target)) return null;
  try {
    return JSON.parse(readFileSync(target, "utf8"));
  } catch {
    return null;
  }
}

function writeManifest(name, manifest) {
  mkdirSync(manifestDir, { recursive: true });
  atomicWrite(manifestPath(name), `${JSON.stringify(manifest, null, 2)}\n`);
}

function targetOf(name) {
  return name === "claude-code" ? claudeTarget : pluginTargets[name];
}

function pluginTemplate(name) {
  const file = path.join(repo, "scripts", "templates", `${name}-island.ts`);
  return readFileSync(file, "utf8").replaceAll("{{FINGERPRINT}}", fingerprints[name]);
}

function claudeEvents() {
  if (!existsSync(claudeTarget)) return 0;
  const settings = readJson(claudeTarget) ?? {};
  const hooks = settings.hooks && typeof settings.hooks === "object" ? settings.hooks : {};
  return HOOK_EVENTS.filter((event) => {
    const groups = hooks[event];
    return Array.isArray(groups) && groups.some((group) => JSON.stringify(group).includes(CLAUDE_FINGERPRINT));
  }).length;
}

function statusOf(name) {
  const target = targetOf(name);
  const current = read(target);
  const manifest = readJson(manifestPath(name));
  const fingerprint = fingerprints[name];
  const installed = name === "claude-code"
    ? claudeEvents() > 0
    : Boolean(current?.toString("utf8").includes(fingerprint));
  const fingerprintOk = name === "claude-code"
    ? claudeEvents() === HOOK_EVENTS.length
    : installed;
  const currentSha = current ? sha(current) : "ABSENT";
  const shaOk = Boolean(manifest && current && manifest.installed.sha256 === currentSha);
  const backup = manifest?.backupPath ?? "none";
  return {
    name,
    target,
    installed,
    fingerprintOk,
    shaOk,
    currentSha,
    bytes: current?.length ?? 0,
    backup,
    originalSha: manifest?.original?.sha256 ?? "ABSENT",
    manifest,
  };
}

function printStatus(name) {
  const status = statusOf(name);
  console.log(
    `ADAPTER ${status.name} target=${status.target} installed=${status.installed} ` +
      `fingerprint=${status.fingerprintOk ? "OK" : "BAD"} sha_match=${status.shaOk} ` +
      `bytes=${status.bytes} sha256=${status.currentSha} backup=${status.backup} original_sha=${status.originalSha}`,
  );
  return status;
}

function commandStatus(names) {
  const statuses = names.map(printStatus);
  const count = (key) => statuses.filter((status) => status[key]).length;
  console.log(
    `SUMMARY installed=${count("installed")}/${names.length} ` +
      `fingerprint_ok=${count("fingerprintOk")}/${names.length} ` +
      `sha_ok=${count("shaOk")}/${names.length} ` +
      `backup_present=${statuses.filter((status) => status.backup !== "none" && existsSync(status.backup)).length}/${names.length}`,
  );
  return 0;
}

function enablePlugin(name) {
  const target = targetOf(name);
  const bytes = Buffer.from(pluginTemplate(name), "utf8");
  const current = read(target);
  const manifest = readJson(manifestPath(name));
  const currentSha = current ? sha(current) : "ABSENT";
  if (current?.toString("utf8").includes(fingerprints[name]) && manifest?.installed.sha256 === currentSha) {
    console.log(`SKIP already installed fingerprint=OK adapter=${name} target=${target} sha256=${currentSha}`);
    return 0;
  }
  if (current && !current.toString("utf8").includes(fingerprints[name])) {
    console.log(`REFUSE adapter=${name} target=${target} exists without our fingerprint; nothing was changed`);
    return 1;
  }
  const backupPath = current ? backupOf(target, current) : null;
  if (backupPath) {
    console.log(`BACKUP adapter=${name} path=${backupPath} bytes=${current.length} sha256=${currentSha}`);
  } else {
    console.log(`SKIP backup adapter=${name}: target absent, disable will restore absence target=${target}`);
  }
  atomicWrite(target, bytes);
  const installedSha = sha(bytes);
  writeManifest(name, {
    adapter: name,
    fingerprint: fingerprints[name],
    target,
    installed: { sha256: installedSha, bytes: bytes.length },
    original: { exists: Boolean(current), sha256: currentSha, bytes: current?.length ?? 0 },
    backupPath,
    installedAt: new Date().toISOString(),
  });
  console.log(`INSTALLED adapter=${name} target=${target} sha256=${installedSha}`);
  console.log(`MANIFEST adapter=${name} path=${manifestPath(name)} sha256=${sha(readFileSync(manifestPath(name)))}`);
  return 0;
}

function enableClaude() {
  const installer = path.join(repo, "adapters", "claude-code", "src", "install-hooks.mjs");
  const result = spawnSync(process.execPath, [installer, "install"], {
    cwd: repo,
    encoding: "utf8",
    env: { ...process.env, CLAUDE_SETTINGS_PATH: claudeTarget },
  });
  for (const line of (result.stdout ?? "").trim().split("\n").filter(Boolean)) console.log(line);
  if (result.status !== 0) {
    console.error((result.stderr ?? "").trim());
    return 1;
  }
  const upstream = readJson(upstreamClaudeManifest());
  if (!upstream) {
    console.log("REFUSE adapter=claude-code upstream manifest missing; nothing recorded");
    return 1;
  }
  writeManifest("claude-code", {
    adapter: "claude-code",
    fingerprint: CLAUDE_FINGERPRINT,
    target: claudeTarget,
    installed: { sha256: upstream.installedSha256, bytes: read(claudeTarget)?.length ?? 0 },
    original: { exists: upstream.originalSha256 !== "MISSING", sha256: upstream.originalSha256, bytes: upstream.originalBytes },
    backupPath: upstream.backupPath,
    installedAt: upstream.installedAt,
  });
  console.log(`MANIFEST adapter=claude-code path=${manifestPath("claude-code")} sha256=${sha(readFileSync(manifestPath("claude-code")))}`);
  return 0;
}

function commandEnable(names) {
  let failures = 0;
  for (const name of names) {
    failures += name === "claude-code" ? enableClaude() : enablePlugin(name);
  }
  return failures ? 1 : 0;
}

function restorePlugin(name) {
  const target = targetOf(name);
  const manifest = readJson(manifestPath(name));
  if (!manifest) {
    console.log(`SKIP no manifest adapter=${name}; nothing to restore`);
    return 0;
  }
  const current = read(target);
  const currentSha = current ? sha(current) : "ABSENT";
  if (current && currentSha !== manifest.installed.sha256) {
    console.log(`REFUSE drift adapter=${name} target=${target} current_sha=${currentSha} expected=${manifest.installed.sha256}`);
    return 1;
  }
  if (!current && manifest.original.exists) {
    console.log(`REFUSE missing adapter=${name} target=${target}; backup=${manifest.backupPath}`);
    return 1;
  }
  if (manifest.original.exists) {
    const backup = read(manifest.backupPath);
    if (!backup || sha(backup) !== manifest.original.sha256) {
      console.log(`REFUSE backup adapter=${name} path=${manifest.backupPath} sha mismatch expected=${manifest.original.sha256}`);
      return 1;
    }
    atomicWrite(target, backup);
  } else if (current) {
    rmSync(target, { force: true });
  } else {
    console.log(`SKIP already absent adapter=${name} target=${target}`);
  }
  const after = read(target);
  const afterSha = after ? sha(after) : "ABSENT";
  const expected = manifest.original.exists ? manifest.original.sha256 : "ABSENT";
  console.log(`RESTORED adapter=${name} target=${target} sha256=${afterSha} expected=${expected}`);
  console.log(`VERIFY adapter=${name} before_sha=${manifest.installed.sha256} after_sha=${afterSha} match=${afterSha === expected}`);
  if (manifest.backupPath && existsSync(manifest.backupPath)) rmSync(manifest.backupPath, { force: true });
  rmSync(manifestPath(name), { force: true });
  console.log(`MANIFEST_REMOVED adapter=${name} path=${manifestPath(name)}`);
  return afterSha === expected ? 0 : 1;
}

function disableClaude() {
  const manifest = readJson(manifestPath("claude-code"));
  if (!manifest) {
    console.log(`SKIP no manifest adapter=claude-code; nothing to restore`);
    return 0;
  }
  const current = read(claudeTarget);
  const currentSha = current ? sha(current) : "ABSENT";
  if (currentSha !== manifest.installed.sha256) {
    console.log(
      `REFUSE drift adapter=claude-code target=${claudeTarget} current_sha=${currentSha} expected=${manifest.installed.sha256}`,
    );
    return 1;
  }
  const installer = path.join(repo, "adapters", "claude-code", "src", "install-hooks.mjs");
  const result = spawnSync(process.execPath, [installer, "uninstall"], {
    cwd: repo,
    encoding: "utf8",
    env: { ...process.env, CLAUDE_SETTINGS_PATH: claudeTarget },
  });
  for (const line of (result.stdout ?? "").trim().split("\n").filter(Boolean)) console.log(line);
  if (result.status !== 0) {
    console.error((result.stderr ?? "").trim());
    return 1;
  }
  const after = read(claudeTarget);
  const afterSha = after ? sha(after) : "ABSENT";
  const expected = manifest.original.exists ? manifest.original.sha256 : "ABSENT";
  console.log(`VERIFY adapter=claude-code before_sha=${currentSha} after_sha=${afterSha} expected=${expected} match=${afterSha === expected}`);
  for (const leftover of [upstreamClaudeManifest(), manifest.backupPath]) {
    if (leftover && existsSync(leftover)) rmSync(leftover, { force: true });
  }
  rmSync(manifestPath("claude-code"), { force: true });
  console.log(`MANIFEST_REMOVED adapter=claude-code path=${manifestPath("claude-code")}`);
  return afterSha === expected ? 0 : 1;
}

function commandDisable(names) {
  let failures = 0;
  for (const name of names) {
    failures += name === "claude-code" ? disableClaude() : restorePlugin(name);
  }
  return failures ? 1 : 0;
}

function autostartBinary() {
  if (process.env.FLOATING_AUTOSTART_BIN) return process.env.FLOATING_AUTOSTART_BIN;
  const name = process.platform === "win32" ? "island-autostart.exe" : "island-autostart";
  const candidates = [
    path.join(repo, "target", "release", name),
    path.join(repo, "target", "debug", name),
  ];
  return candidates.find(existsSync) ?? null;
}

function commandAutostart(args) {
  const action = args[0] ?? "status";
  const binary = autostartBinary();
  if (!binary) {
    console.log(`SKIP autostart binary not found; set FLOATING_AUTOSTART_BIN (looked for island-autostart in target/release and target/debug)`);
    return 0;
  }
  const extra = args.includes("--exe") ? args.slice(args.indexOf("--exe")) : [];
  const result = spawnSync(binary, [action, ...extra], { encoding: "utf8" });
  process.stdout.write(result.stdout ?? "");
  process.stderr.write(result.stderr ?? "");
  return result.status ?? 1;
}

function commandUninstall() {
  const adapterFailures = commandDisable(allNames);
  const autostartFailures = commandAutostart(["uninstall"]);
  return adapterFailures || autostartFailures ? 1 : 0;
}

function main(args) {
  const [group, action, ...rest] = args;
  if (group === "adapters") {
    const names = rest.length ? rest : allNames;
    const unknown = names.filter((name) => !allNames.includes(name));
    if (unknown.length) {
      console.error(`unknown adapter: ${unknown.join(", ")} (expected: ${allNames.join(" ")})`);
      return 2;
    }
    if (action === "enable") return commandEnable(names);
    if (action === "disable") return commandDisable(names);
    if (action === "status" || !action) return commandStatus(names);
    console.error(`unknown adapters action: ${action}`);
    return 2;
  }
  if (group === "autostart") return commandAutostart([action ?? "status", ...rest]);
  if (group === "uninstall") return commandUninstall();
  console.error(
    "USAGE floating.mjs adapters enable|disable|status [amp pi claude-code] | autostart enable|disable|status|uninstall | uninstall",
  );
  return 2;
}

try {
  process.exitCode = main(process.argv.slice(2));
} catch (error) {
  console.error(`floating: ${error.message}`);
  process.exitCode = 1;
}
