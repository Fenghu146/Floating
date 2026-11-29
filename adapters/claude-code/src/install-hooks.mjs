import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { HOOK_EVENTS, FINGERPRINT } from "./events.mjs";

export { FINGERPRINT };

const HOOK_TIMEOUT_SECONDS = 100;
const MANIFEST_NAME = "floating-adapter-install.json";

export function defaultSettingsPath() {
  return process.env.CLAUDE_SETTINGS_PATH
    ? path.resolve(process.env.CLAUDE_SETTINGS_PATH)
    : path.join(homedir(), ".claude", "settings.json");
}

export function hookCommand() {
  const hookPath = fileURLToPath(new URL("./hook.mjs", import.meta.url)).replaceAll("\\", "/");
  return `node "${hookPath}" --fingerprint ${FINGERPRINT}`;
}

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const hasFingerprint = (entry) => JSON.stringify(entry).includes(FINGERPRINT);
const log = (logger, line) => logger(line);

function manifestPath(settingsPath) {
  return path.join(path.dirname(settingsPath), MANIFEST_NAME);
}

function readManifest(settingsPath) {
  const file = manifestPath(settingsPath);
  if (!existsSync(file)) return null;
  try {
    return JSON.parse(readFileSync(file, "utf8"));
  } catch {
    return null;
  }
}

function writeAtomic(target, bytes) {
  mkdirSync(path.dirname(target), { recursive: true });
  const temporary = path.join(tmpdir(), `floating-settings-${process.pid}-${Date.now()}`);
  writeFileSync(temporary, bytes);
  try {
    renameSync(temporary, target);
  } catch (error) {
    throw new Error(`cannot replace ${target}: ${error.message}`);
  }
}

function backup(originalBytes, settingsPath, originalSha) {
  const destination = `${settingsPath}.floating-backup-${new Date().toISOString().replaceAll(/[:.]/g, "-")}-${originalSha.slice(0, 12)}`;
  copyFileSync(settingsPath, destination);
  return destination;
}

export function installHooks({ settingsPath = defaultSettingsPath(), logger = () => {} } = {}) {
  const originalBytes = existsSync(settingsPath) ? readFileSync(settingsPath) : Buffer.from("{}\n");
  let settings;
  try {
    settings = JSON.parse(originalBytes.toString("utf8"));
  } catch (error) {
    throw new Error(`cannot parse ${settingsPath}: ${error.message}`);
  }
  const hooks = settings.hooks && typeof settings.hooks === "object" ? settings.hooks : {};
  const already = HOOK_EVENTS.every((event) => Array.isArray(hooks[event]) && hooks[event].some(hasFingerprint));
  if (already) {
    log(logger, `SKIP already installed fingerprint=${FINGERPRINT} settings=${settingsPath}`);
    return { status: "unchanged", settingsPath };
  }

  const originalSha = existsSync(settingsPath) ? sha256(originalBytes) : "MISSING";
  const backupPath = existsSync(settingsPath) ? backup(originalBytes, settingsPath, originalSha) : null;
  if (backupPath) {
    log(logger, `BACKUP path=${backupPath} bytes=${originalBytes.length} sha256=${originalSha}`);
  } else {
    log(logger, `SKIP backup: settings file absent path=${settingsPath}`);
  }

  for (const event of HOOK_EVENTS) {
    if (!Array.isArray(hooks[event])) hooks[event] = [];
    if (hooks[event].some(hasFingerprint)) continue;
    hooks[event].push({
      matcher: "*",
      hooks: [{ type: "command", command: hookCommand(), timeout: HOOK_TIMEOUT_SECONDS }],
    });
  }
  settings.hooks = hooks;
  const installedBytes = Buffer.from(`${JSON.stringify(settings, null, 2)}\n`, "utf8");
  writeAtomic(settingsPath, installedBytes);
  const installedSha = sha256(installedBytes);
  writeFileSync(
    manifestPath(settingsPath),
    `${JSON.stringify(
      {
        fingerprint: FINGERPRINT,
        settingsPath,
        backupPath,
        originalSha256: originalSha,
        originalBytes: originalBytes.length,
        installedSha256: installedSha,
        installedAt: new Date().toISOString(),
      },
      null,
      2,
    )}\n`,
    "utf8",
  );
  log(logger, `INSTALLED events=${HOOK_EVENTS.length} settings=${settingsPath} sha256=${installedSha}`);
  return { status: "installed", backupPath, originalSha256: originalSha, installedSha256: installedSha };
}

function removeOurs(settings) {
  let changed = false;
  if (!settings.hooks || typeof settings.hooks !== "object") return changed;
  for (const event of Object.keys(settings.hooks)) {
    const groups = settings.hooks[event];
    if (!Array.isArray(groups)) continue;
    const kept = [];
    for (const group of groups) {
      if (!group || typeof group !== "object" || hasFingerprint(group)) {
        changed = true;
        continue;
      }
      if (Array.isArray(group.hooks)) {
        const handlers = group.hooks.filter((handler) => !hasFingerprint(handler));
        if (handlers.length !== group.hooks.length) {
          changed = true;
          group.hooks = handlers;
        }
        if (group.hooks.length === 0) {
          changed = true;
          continue;
        }
      }
      kept.push(group);
    }
    if (kept.length === 0) {
      delete settings.hooks[event];
    } else {
      settings.hooks[event] = kept;
    }
  }
  if (Object.keys(settings.hooks).length === 0) delete settings.hooks;
  return changed;
}

export function uninstallHooks({ settingsPath = defaultSettingsPath(), logger = () => {} } = {}) {
  if (!existsSync(settingsPath)) {
    log(logger, `SKIP settings missing=${settingsPath}`);
    return { status: "missing", settingsPath };
  }
  const bytes = readFileSync(settingsPath);
  const currentSha = sha256(bytes);
  const manifest = readManifest(settingsPath);
  const settings = JSON.parse(bytes.toString("utf8"));
  const changed = removeOurs(settings);
  const canRestore = manifest && currentSha === manifest.installedSha256 && manifest.backupPath && existsSync(manifest.backupPath);
  if (canRestore) {
    const original = readFileSync(manifest.backupPath);
    const restoredSha = sha256(original);
    writeAtomic(settingsPath, original);
    log(logger, `RESTORED path=${settingsPath} bytes=${original.length} sha256=${restoredSha} expected=${manifest.originalSha256}`);
    if (restoredSha !== manifest.originalSha256) {
      log(logger, `WARN restored SHA differs from recorded original; inspect ${manifest.backupPath}`);
    }
    return { status: "restored", originalSha256: restoredSha, settingsPath };
  }
  if (!changed) {
    log(logger, `SKIP no fingerprint entries settings=${settingsPath}`);
    return { status: "unchanged", settingsPath };
  }
  if (manifest && currentSha !== manifest.installedSha256) {
    log(logger, `WARN settings changed since install; pruning only our entries settings=${settingsPath}`);
  }
  const pruned = Buffer.from(`${JSON.stringify(settings, null, 2)}\n`, "utf8");
  writeAtomic(settingsPath, pruned);
  log(logger, `PRUNED settings=${settingsPath} sha256=${sha256(pruned)}`);
  return { status: "pruned", settingsPath };
}

const invokedPath = process.argv[1] ? path.resolve(process.argv[1]) : "";
if (invokedPath === fileURLToPath(import.meta.url)) {
  const action = process.argv[2] ?? "status";
  try {
    if (action === "install") {
      installHooks({ logger: console.log });
    } else if (action === "uninstall") {
      uninstallHooks({ logger: console.log });
    } else if (action === "status") {
      const settingsPath = defaultSettingsPath();
      const manifest = readManifest(settingsPath);
      const present = existsSync(settingsPath)
        ? HOOK_EVENTS.filter((event) => {
            const hooks = JSON.parse(readFileSync(settingsPath, "utf8")).hooks?.[event];
            return Array.isArray(hooks) && hooks.some(hasFingerprint);
          })
        : [];
      console.log(`STATUS fingerprint=${FINGERPRINT} events=${present.length}/${HOOK_EVENTS.length} manifest=${manifest ? manifest.originalSha256 : "none"}`);
    } else {
      console.error(`unknown action: ${action}`);
      process.exitCode = 2;
    }
  } catch (error) {
    console.error(`floating-claude-code: ${error.message}`);
    process.exitCode = 1;
  }
}
