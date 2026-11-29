import test from "node:test";
import assert from "node:assert/strict";
import { createFrame, createFrameReader } from "../src/native-protocol.mjs";

test("native messaging frames roundtrip JSON in both directions", () => {
  const message = { kind: "floating:report", payload: { title: "中文" } };
  const frame = createFrame(message);
  assert.equal(frame.readUInt32LE(0), frame.length - 4);
  const reader = createFrameReader();
  reader.push(frame);
  assert.deepEqual(reader.messages, [message]);
});

test("a frame split across chunks is still read once", () => {
  const reader = createFrameReader();
  const frame = createFrame({ seq: 1 });
  reader.push(frame.subarray(0, 2));
  reader.push(frame.subarray(2, 5));
  reader.push(frame.subarray(5));
  assert.deepEqual(reader.messages, [{ seq: 1 }]);
});

test("oversized frames print SKIP and do not become events", () => {
  const lines = [];
  const original = console.log;
  console.log = (line) => lines.push(line);
  try {
    const header = Buffer.alloc(4);
    header.writeUInt32LE(2_000_000, 0);
    const reader = createFrameReader();
    reader.push(header);
    assert.deepEqual(reader.messages, []);
  } finally {
    console.log = original;
  }
  assert.ok(lines.some((line) => line.startsWith("SKIP ")), "skip is explicit");
});
