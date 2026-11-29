const PHASES = new Set(["idle", "working", "waiting", "completed", "error"]);
const ATTENTIONS = new Set(["none", "notify"]);
const MAX_FIELDS = 6;

const isObject = (value) => value !== null && typeof value === "object" && !Array.isArray(value);
const text = (value) => (typeof value === "string" && value.length > 0 ? value : null);

function truncate(value, limit) {
  const clean = String(value).trim();
  return clean.length > limit ? `${clean.slice(0, limit - 1)}…` : clean;
}

function source(sessionId, label) {
  return { kind: "browser", sessionId, zone: "browser", label };
}

export function translateDownload(delta, now = Date.now(), id = globalThis.crypto?.randomUUID?.() ?? "unknown") {
  if (!isObject(delta)) {
    console.warn("SKIP download: invalid delta");
    return null;
  }
  const downloadId = delta.id ?? "unknown";
  const state = text(delta.state) ?? text(delta.state?.current) ?? "in_progress";
  const rawFilename = text(delta.filename) ?? `download-${downloadId}`;
  const filename = truncate(rawFilename.split(/[\\/]/).pop() || rawFilename, 200);
  const phase = state === "complete" ? "completed" : state === "interrupted" ? "error" : "working";
  const fields = [
    { k: "download_id", v: String(downloadId) },
    { k: "filename", v: filename },
  ];
  if (rawFilename !== filename) fields.push({ k: "path", v: truncate(rawFilename, 300) });
  const url = text(delta.url);
  if (url) fields.push({ k: "url", v: truncate(url, 300) });
  fields.push({ k: "state", v: state });
  fields.push({ k: "bytes", v: String(delta.bytesReceived ?? 0) });
  if (delta.totalBytes !== undefined) fields.push({ k: "total", v: String(delta.totalBytes) });
  const error = text(delta.error?.message);
  if (error) fields.push({ k: "error", v: truncate(error, 200) });

  const event = {
    v: 1,
    id: `browser-download-${downloadId}-${state}-${id}`,
    ts: now,
    source: source(`browser-download-${downloadId}`, "Chrome"),
    phase,
    attention: phase === "working" ? "none" : "notify",
    title: `${phase === "completed" ? "下载完成" : phase === "error" ? "下载失败" : "下载中"}：${filename}`,
    fields,
  };
  if (phase === "error") event.risk = { level: "low", reasons: ["download interrupted"] };
  return event;
}

export function translateReport(message, now = Date.now(), id = globalThis.crypto?.randomUUID?.() ?? "unknown") {
  if (
    !isObject(message) ||
    message.version !== 1 ||
    message.type !== "floating:report" ||
    typeof message.title !== "string" ||
    message.title.trim().length === 0
  ) {
    console.warn("SKIP report: invalid envelope");
    return null;
  }
  if (message.title.length > 160) console.warn("SKIP report title: truncated to 160 chars");
  if (message.attention === "blocking") console.warn("SKIP report attention: blocking coerced to notify");
  const origin = text(message.origin) ?? "unknown";
  let label = "web page";
  try {
    label = new URL(origin).hostname || "web page";
  } catch {
    // An unparseable origin still gets an event, just without a useful label.
  }
  const fields = [{ k: "origin", v: truncate(origin, 300) }];
  if (Array.isArray(message.fields)) {
    for (const field of message.fields) {
      if (fields.length >= MAX_FIELDS) break;
      if (!isObject(field) || typeof field.k !== "string" || typeof field.v !== "string") continue;
      fields.push({ k: truncate(field.k, 40), v: truncate(field.v, 200) });
    }
  }
  const phase = PHASES.has(message.phase) ? message.phase : "completed";
  const attention = ATTENTIONS.has(message.attention) ? message.attention : "notify";
  return {
    v: 1,
    id: `browser-report-${id}`,
    ts: now,
    source: source(`browser-report-${label}`, label),
    phase,
    attention,
    title: truncate(message.title, 160),
    detail: text(message.detail) ? truncate(message.detail, 240) : undefined,
    fields,
  };
}
