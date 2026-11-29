import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

export const HOST = "com.floating.island";
const KEY = `HKCU\\Software\\Google\\Chrome\\NativeMessagingHosts\\${HOST}`;

export function extensionIdForPath(directory) {
  const absolute = path.resolve(directory);
  const input = process.platform === "win32" ? absolute : absolute.replaceAll("\\", "/");
  const digest = createHash("sha256").update(input, process.platform === "win32" ? "utf16le" : "utf8").digest();
  let id = "";
  for (const byte of digest.subarray(0, 16)) id += String.fromCharCode(97 + (byte >> 4), 97 + (byte & 15));
  return id;
}

function paths(extensionDir) {
  const base = process.env.LOCALAPPDATA ?? path.join(os.homedir(), "AppData", "Local");
  const directory = path.join(base, "Floating");
  return {
    directory,
    manifest: path.join(directory, `${HOST}.json`),
    wrapper: path.join(directory, `${HOST}.cmd`),
    state: path.join(directory, `${HOST}-install.json`),
  };
}

function regQuery() {
  const result = spawnSync("reg.exe", ["query", KEY, "/ve"], { encoding: "utf8" });
  if (result.status !== 0) return null;
  const line = result.stdout.split(/\r?\n/).find((entry) => entry.includes("REG_SZ"));
  return line ? line.split("REG_SZ").pop().trim() : null;
}

function regSet(value) {
  const result = spawnSync("reg.exe", ["add", KEY, "/ve", "/d", value, "/f"], { encoding: "utf8" });
  if (result.status !== 0) throw new Error(`registry write failed: ${result.stderr.trim()}`);
}

function regDelete() {
  const result = spawnSync("reg.exe", ["delete", KEY, "/f"], { encoding: "utf8" });
  if (result.status !== 0) throw new Error(`registry delete failed: ${result.stderr.trim()}`);
}

export function installHost({ extensionDir = path.resolve(fileURLToPath(new URL("..", import.meta.url))) } = {}) {
  if (process.platform !== "win32") {
    console.log("SKIP install: native messaging host installer supports Windows only");
    return { status: "skipped" };
  }
  const target = paths(extensionDir);
  const current = regQuery();
  if (current && existsSync(target.state)) {
    const state = JSON.parse(readFileSync(target.state, "utf8"));
    if (current === target.manifest) {
      console.log(`SKIP already installed host=${HOST} manifest=${target.manifest}`);
      return { status: "unchanged" };
    }
  }
  const id = extensionIdForPath(extensionDir);
  const wrapper = `@echo off\r\n"${process.execPath}" "${path.join(extensionDir, "src", "native-host.mjs")}" %*\r\n`;
  const manifest = {
    name: HOST,
    description: "Floating read-only browser event host",
    path: target.wrapper,
    type: "stdio",
    allowed_origins: [`chrome-extension://${id}/`],
  };
  const bytes = Buffer.from(`${JSON.stringify(manifest, null, 2)}\n`, "utf8");
  mkdirSync(target.directory, { recursive: true });
  writeFileSync(target.wrapper, wrapper, "utf8");
  writeFileSync(target.manifest, bytes);
  writeFileSync(
    target.state,
    `${JSON.stringify({ host: HOST, previous: current, manifest: target.manifest, extensionDir, id }, null, 2)}\n`,
    "utf8",
  );
  regSet(target.manifest);
  console.log(
    `INSTALLED host=${HOST} id=${id} manifest=${target.manifest} bytes=${bytes.length} sha256=${createHash("sha256").update(bytes).digest("hex")} previous=${current ?? "none"}`,
  );
  return { status: "installed", id, manifest: target.manifest };
}

export function uninstallHost({ extensionDir = path.resolve(fileURLToPath(new URL("..", import.meta.url))) } = {}) {
  if (process.platform !== "win32") {
    console.log("SKIP uninstall: native messaging host installer supports Windows only");
    return { status: "skipped" };
  }
  const target = paths(extensionDir);
  if (!existsSync(target.state)) {
    console.log(`SKIP no install state ${target.state}`);
    return { status: "unchanged" };
  }
  const state = JSON.parse(readFileSync(target.state, "utf8"));
  const current = regQuery();
  if (current && current !== target.manifest) {
    console.log(`WARN registry changed to ${current}; leaving it alone`);
    unlinkSync(target.state);
    return { status: "warn" };
  }
  if (state.previous) regSet(state.previous);
  else regDelete();
  if (existsSync(target.manifest)) unlinkSync(target.manifest);
  if (existsSync(target.wrapper)) unlinkSync(target.wrapper);
  unlinkSync(target.state);
  console.log(`RESTORED host=${HOST} previous=${state.previous ?? "none"} removed=${target.manifest}`);
  return { status: "restored" };
}

const invoked = process.argv[1] ? path.resolve(process.argv[1]) : "";
if (invoked === fileURLToPath(import.meta.url)) {
  const action = process.argv[2] ?? "status";
  const extensionDir = process.argv.includes("--extension-dir")
    ? process.argv[process.argv.indexOf("--extension-dir") + 1]
    : undefined;
  try {
    if (action === "install") installHost(extensionDir ? { extensionDir } : {});
    else if (action === "uninstall") uninstallHost(extensionDir ? { extensionDir } : {});
    else if (action === "id") console.log(`EXTENSION_ID ${extensionIdForPath(extensionDir ?? path.resolve(fileURLToPath(new URL("..", import.meta.url))))}`);
    else if (action === "status") console.log(`STATUS host=${HOST} registry=${regQuery() ?? "none"}`);
    else {
      console.error(`unknown action: ${action}`);
      process.exitCode = 2;
    }
  } catch (error) {
    console.error(`floating-browser: ${error.message}`);
    process.exitCode = 1;
  }
}
