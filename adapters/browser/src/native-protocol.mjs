export const MAX_FRAME_BYTES = 1024 * 1024;

export function createFrame(message) {
  const payload = Buffer.from(JSON.stringify(message), "utf8");
  if (payload.length > MAX_FRAME_BYTES) throw new Error(`native frame too large: ${payload.length}`);
  const header = Buffer.alloc(4);
  header.writeUInt32LE(payload.length, 0);
  return Buffer.concat([header, payload]);
}

export function createFrameReader({
  onMessage = () => {},
  onSkip = (reason) => console.log(`SKIP ${reason}`),
  maxBytes = MAX_FRAME_BYTES,
} = {}) {
  let buffer = Buffer.alloc(0);
  const reader = {
    messages: [],
    push(chunk) {
      buffer = Buffer.concat([buffer, chunk]);
      while (buffer.length >= 4) {
        const length = buffer.readUInt32LE(0);
        if (length > maxBytes) {
          onSkip(`native frame bytes=${length} exceeds ${maxBytes}`);
          buffer = Buffer.alloc(0);
          return;
        }
        if (buffer.length < 4 + length) return;
        const payload = buffer.subarray(4, 4 + length);
        buffer = buffer.subarray(4 + length);
        let message;
        try {
          message = JSON.parse(payload.toString("utf8"));
        } catch {
          onSkip("native frame JSON parse failed");
          continue;
        }
        reader.messages.push(message);
        onMessage(message);
      }
    },
  };
  return reader;
}
