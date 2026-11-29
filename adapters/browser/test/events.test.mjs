import test from "node:test";
import assert from "node:assert/strict";
import { translateDownload, translateReport } from "../src/events.mjs";

const NOW = 1_800_000_000_000;

function download(delta) {
  return {
    id: 42,
    filename: "browser-e2e.txt",
    url: "https://example.test/artifact.txt",
    bytesReceived: 3,
    totalBytes: 10,
    ...delta,
  };
}

test("download progress, completion and failure become read-only unified events", () => {
  const progress = translateDownload(download({ state: "in_progress" }), NOW);
  assert.equal(progress.v, 1);
  assert.equal(progress.source.kind, "browser");
  assert.equal(progress.source.zone, "browser");
  assert.equal(progress.source.sessionId, "browser-download-42");
  assert.equal(progress.phase, "working");
  assert.equal(progress.attention, "none");
  assert.equal(progress.actions, undefined);
  assert.equal(progress.fields.find((field) => field.k === "bytes").v, "3");
  assert.equal(progress.fields.find((field) => field.k === "total").v, "10");
  assert.equal(progress.fields.find((field) => field.k === "url").v, "https://example.test/artifact.txt");

  const complete = translateDownload(download({ state: "complete", bytesReceived: 10 }), NOW + 1);
  assert.equal(complete.phase, "completed");
  assert.equal(complete.attention, "notify");
  assert.equal(complete.actions, undefined);

  const failed = translateDownload(download({ state: "interrupted", error: { message: "NETWORK_FAILURE" } }), NOW + 2);
  assert.equal(failed.phase, "error");
  assert.equal(failed.attention, "notify");
  assert.equal(failed.fields.find((field) => field.k === "error").v, "NETWORK_FAILURE");
  assert.equal(failed.actions, undefined);

  const changed = translateDownload(download({ state: { current: "complete", previous: "in_progress" }, bytesReceived: 10 }), NOW + 3);
  assert.equal(changed.phase, "completed");
  assert.equal(changed.fields.find((field) => field.k === "state").v, "complete");
});

test("download filename is a basename even when Chrome reports a full path", () => {
  const event = translateDownload(download({ filename: "C:\\Temp\\browser-e2e.txt", state: "complete" }), NOW);
  assert.equal(event.fields.find((field) => field.k === "filename").v, "browser-e2e.txt");
  assert.equal(event.fields.find((field) => field.k === "path").v, "C:\\Temp\\browser-e2e.txt");
});

test("page report becomes a browser event and can never become an approval", () => {
  const event = translateReport(
    {
      version: 1,
      type: "floating:report",
      title: "BROWSER_E2E_REPORT",
      detail: "from page",
      origin: "https://example.test/page",
      phase: "working",
      attention: "blocking",
      fields: [{ k: "job", v: "42" }],
    },
    NOW,
  );
  assert.equal(event.source.kind, "browser");
  assert.equal(event.source.zone, "browser");
  assert.equal(event.source.label, "example.test");
  assert.equal(event.phase, "working");
  assert.equal(event.attention, "notify");
  assert.equal(event.actions, undefined);
  assert.equal(event.risk, undefined);
  assert.equal(event.title, "BROWSER_E2E_REPORT");
  assert.deepEqual(event.fields, [
    { k: "origin", v: "https://example.test/page" },
    { k: "job", v: "42" },
  ]);
});

test("invalid reports are skipped and oversized reports are capped", () => {
  const lines = [];
  const original = console.warn;
  console.warn = (line) => lines.push(line);
  try {
    assert.equal(translateReport({ version: 1, type: "floating:report", title: "" }, NOW), null);
    const long = translateReport({ version: 1, type: "floating:report", title: "x".repeat(500) }, NOW);
    assert.equal(long.title.length, 160);
    assert.equal(
      translateReport({ version: 1, type: "floating:report", title: "OK", fields: new Array(20).fill({ k: "k", v: "v" }) }, NOW).fields.length,
      6,
    );
  } finally {
    console.warn = original;
  }
  assert.ok(lines.some((line) => line.startsWith("SKIP ")), "skips print explicitly");
});
