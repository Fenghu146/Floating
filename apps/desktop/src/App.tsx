import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { CardSnapshot, IslandEvent, IslandSnapshot, Zone, ZoneSnapshot } from "./generated";

declare global {
  interface Window {
    __FLOATING_MOCK__?: IslandSnapshot;
    __TAURI_INTERNALS__?: unknown;
  }
}

const ZONE_LABEL: Record<Zone, string> = {
  browser: "浏览器",
  amp: "Amp",
  pi: "Pi",
  other: "其他",
};
const ZONE_ORDER: Zone[] = ["browser", "amp", "pi", "other"];
const STATUS_LABEL: Record<string, string> = {
  idle: "空闲",
  working: "运行中",
  waiting: "等待你",
  completed: "已完成",
  error: "出错",
};

function emptySnapshot(): IslandSnapshot {
  return {
    v: 1,
    ts: Date.now(),
    display: "collapsed",
    detailLevel: "l0",
    zones: ZONE_ORDER.map((zone) => ({ zone, status: "idle", count: 0, lines: [], hiddenCount: 0 })),
    active: undefined,
    visibleZoneCount: 3,
    hiddenZoneCount: 0,
    suppressed: false,
  };
}

function age(ms: number): string {
  if (ms < 1000) return "刚刚";
  if (ms < 60_000) return `${Math.floor(ms / 1000)}s`;
  return `${Math.floor(ms / 60_000)}m`;
}

function HoldButton({ onConfirm }: { onConfirm: () => void }) {
  const [progress, setProgress] = useState(0);
  const timer = useRef<ReturnType<typeof setInterval> | null>(null);

  const stop = useCallback(() => {
    if (timer.current) clearInterval(timer.current);
    timer.current = null;
    setProgress(0);
  }, []);

  useEffect(() => stop, [stop]);

  const start = () => {
    stop();
    const started = Date.now();
    timer.current = setInterval(() => {
      const value = Math.min(100, ((Date.now() - started) / 800) * 100);
      setProgress(value);
      if (value >= 100) {
        stop();
        onConfirm();
      }
    }, 30);
  };

  return (
    <button
      type="button"
      className="action hold"
      onPointerDown={start}
      onPointerUp={stop}
      onPointerLeave={stop}
      data-testid="hold-confirm"
    >
      <span className="hold-fill" style={{ width: `${progress}%` }} />
      按住 800ms 确认
    </button>
  );
}

function ZoneChip({ zone, expanded }: { zone: ZoneSnapshot; expanded: boolean }) {
  const lines = expanded ? zone.lines.slice(0, 2) : [];
  const idleDot = !expanded && zone.count === 0;
  return (
    <div className={`zone ${zone.status} ${expanded ? "expanded" : "compact"} ${idleDot ? "idle-dot" : ""}`} data-zone={zone.zone} title={`${ZONE_LABEL[zone.zone]} · ${STATUS_LABEL[zone.status]}`}>
      <div className="zone-head">
        <span className="status-dot" />
        {!idleDot && <span className="zone-name">{ZONE_LABEL[zone.zone]}</span>}
        {zone.count > 0 && <span className="count">{zone.count}</span>}
      </div>
      {expanded && (
        <div className="zone-lines">
          {lines.length === 0 && <div className="zone-empty">空闲</div>}
          {lines.map((line) => (
            <div className="zone-line" key={line.id} title={line.summary}>
              <span className="line-label">{line.label}</span>
              <span className="line-summary">{line.summary}</span>
              <span className="line-age">{age(line.ageMs)}</span>
            </div>
          ))}
          {zone.hiddenCount > 0 && <div className="zone-more">+{zone.hiddenCount} 条</div>}
        </div>
      )}
    </div>
  );
}

function ApprovalCard({ card, onDecide, onOpen }: {
  card: CardSnapshot;
  onDecide: (eventId: string, actionId: string, confirmed?: boolean) => void;
  onOpen: (source: string) => void;
}) {
  const event: IslandEvent = card.event;
  const allFields = event.fields ?? [];
  const rule = allFields.find((field) => field.k === "rule" || field.k === "命中规则");
  const fields = allFields.filter((field) => field.k !== "rule" && field.k !== "命中规则").slice(0, 6);
  return (
    <section
      className={`approval-card ${card.highRisk ? "high-risk" : ""}`}
      data-testid={card.highRisk ? "high-risk-card" : "approval-card"}
    >
      <header className="card-header">
        <span className="card-source">{ZONE_LABEL[event.source.zone]} · {event.source.label ?? event.source.sessionId}</span>
        <span className="card-detail-level">{card.highRisk ? "高风险" : "详情"}</span>
      </header>
      <h2>{event.title}</h2>
      {event.detail && <p className="card-detail">{event.detail}</p>}
      <dl className="card-fields">
        {fields.map((field, index) => (
          <div key={`${field.k}-${index}`}>
            <dt>{field.k}</dt>
            <dd className={field.k === "command" || field.k === "命令" ? "full-value" : undefined} title={field.v}>
              {field.v}
            </dd>
          </div>
        ))}
      </dl>
      {rule && <p className="matched-rule">命中规则：{rule.v}</p>}
      {card.highRisk && (
        <p className="risk-warning">高风险操作不能在岛上单击通过；请到源窗口处理，或按住确认。</p>
      )}
      <footer className="card-actions">
        {card.highRisk ? (
          <>
            <button type="button" className="action primary" onClick={() => onOpen(event.source.kind)} data-testid="open-source">
              跳到源窗口处理
            </button>
            <HoldButton onConfirm={() => onDecide(event.id, "allow_once", true)} />
          </>
        ) : (
          <>
            {(event.actions ?? []).slice(0, 3).map((action) => (
              <button
                type="button"
                key={action.id}
                className={`action ${action.style}`}
                onClick={() => onDecide(event.id, action.id)}
                data-testid={`decide-${action.id}`}
              >
                {action.label}
              </button>
            ))}
            <button type="button" className="action link" onClick={() => onOpen(event.source.kind)}>
              打开源窗口
            </button>
          </>
        )}
      </footer>
    </section>
  );
}

export default function App() {
  const [snapshot, setSnapshot] = useState<IslandSnapshot>(() => window.__FLOATING_MOCK__ ?? emptySnapshot());
  const inTauri = typeof window.__TAURI_INTERNALS__ !== "undefined";

  useEffect(() => {
    if (!inTauri) return;
    let disposed = false;
    invoke<IslandSnapshot>("get_snapshot").then((value) => !disposed && setSnapshot(value)).catch(() => {});
    let unlisten: (() => void) | undefined;
    listen<IslandSnapshot>("snapshot", (event) => setSnapshot(event.payload))
      .then((callback) => {
        if (disposed) callback();
        else unlisten = callback;
      })
      .catch(() => {});
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, [inTauri]);

  const command = useCallback((name: string, args?: Record<string, unknown>) => {
    if (inTauri) void invoke(name, args).catch(() => {});
  }, [inTauri]);

  const onDecide = useCallback((eventId: string, actionId: string, confirmedHighRisk = false) => {
    if (inTauri) {
      command("decide", { eventId, actionId, confirmedHighRisk });
      return;
    }
    setSnapshot((current) => ({
      ...current,
      display: "collapsed",
      detailLevel: "l0",
      active: undefined,
    }));
  }, [command, inTauri]);

  const onToggle = useCallback(() => {
    if (inTauri) {
      command(snapshot.display === "list" ? "collapse" : "expand");
      return;
    }
    setSnapshot((current) => current.display === "list"
      ? { ...current, display: "collapsed", detailLevel: "l0" }
      : { ...current, display: "list", detailLevel: "l1" });
  }, [command, inTauri, snapshot.display]);

  const onOpen = useCallback((source: string) => command("open_source", { source }), [command]);
  const expanded = snapshot.display === "list";
  const visibleZones = snapshot.zones.slice(0, snapshot.visibleZoneCount ?? 3);
  const hidden = snapshot.hiddenZoneCount ?? 0;
  const hasActivity = snapshot.zones.some((zone) => zone.count > 0 || zone.status !== "idle");
  const showCard = Boolean(snapshot.active) && !snapshot.suppressed && snapshot.display !== "list";

  return (
    <main className={`island ${snapshot.display}`} data-detail={snapshot.detailLevel} onMouseEnter={() => command("hover")} onMouseLeave={() => command("leave")}>
      <div className="pill">
        <button
          type="button"
          className="brand"
          onClick={onToggle}
          aria-label={expanded ? "收起列表" : "展开列表"}
          data-testid="toggle-list"
        >
          <span className={`brand-dot ${hasActivity ? "active" : ""}`} />
          <span className="brand-name">岛</span>
        </button>
        <div className="zones">
          {visibleZones.map((zone) => <ZoneChip key={zone.zone} zone={zone} expanded={expanded} />)}
          {hidden > 0 && <span className="hidden-badge">+{hidden}</span>}
        </div>
        {(expanded || snapshot.display === "blocking" || snapshot.suppressed) && (
          <span className="state-label">
            {snapshot.suppressed ? "免打扰" : expanded ? "列表" : "待批"}
          </span>
        )}
      </div>
      {expanded && (
        <div className="list-hint">L1 · 点“岛”收起，卡片显示详情</div>
      )}
      {showCard && snapshot.active && <ApprovalCard card={snapshot.active} onDecide={onDecide} onOpen={onOpen} />}
    </main>
  );
}
