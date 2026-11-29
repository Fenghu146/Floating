#!/usr/bin/env node
// Cross-platform test file discovery: Windows cmd.exe does not expand globs,
// and Node 24 no longer searches a directory passed to `--test`.
import { spawnSync } from "node:child_process";
import { readdirSync } from "node:fs";
import path from "node:path";

const files = process.argv.slice(2).flatMap((directory) => {
  const absolute = path.resolve(directory);
  return readdirSync(absolute)
    .filter((name) => /\.test\.(mjs|js)$/.test(name))
    .map((name) => path.join(absolute, name));
});

if (files.length === 0) {
  console.error(`No test files found in: ${process.argv.slice(2).join(", ")}`);
  process.exit(1);
}

const result = spawnSync(process.execPath, ["--test", ...files], { stdio: "inherit" });
process.exit(result.status ?? 1);
