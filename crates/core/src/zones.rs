use floating_protocol::{IslandEvent, LineSnapshot, Phase, Zone, ZoneSnapshot, ZoneStatus};

use crate::arbiter::ordered_sessions;
use crate::SessionState;

pub const ZONE_ORDER: [Zone; 4] = [Zone::Browser, Zone::Amp, Zone::Pi, Zone::Other];
pub const MAX_VISIBLE_ZONES: usize = 3;
pub const MAX_LINES_PER_ZONE: usize = 2;
const MAX_LINE_CHARS: usize = 80;

pub fn build(sessions: &[SessionState], now: i64, expanded: bool) -> Vec<ZoneSnapshot> {
    ZONE_ORDER
        .iter()
        .map(|zone| build_zone(*zone, sessions, now, expanded))
        .collect()
}

fn build_zone(zone: Zone, sessions: &[SessionState], now: i64, expanded: bool) -> ZoneSnapshot {
    let zone_sessions: Vec<SessionState> = sessions
        .iter()
        .filter(|s| s.event.source.zone == zone)
        .cloned()
        .collect();
    let members: Vec<&SessionState> = ordered_sessions(&zone_sessions);
    let lines = if expanded {
        members
            .iter()
            .take(MAX_LINES_PER_ZONE)
            .map(|session| line(session, now))
            .collect()
    } else {
        Vec::new()
    };
    ZoneSnapshot {
        zone,
        status: aggregate_status(&members),
        count: members.len() as i64,
        lines,
        hidden_count: members.len().saturating_sub(MAX_LINES_PER_ZONE) as i64,
    }
}

fn aggregate_status(members: &[&SessionState]) -> ZoneStatus {
    let mut status = ZoneStatus::Idle;
    for session in members {
        let candidate = match session.event.phase {
            Phase::Error => ZoneStatus::Error,
            Phase::Waiting => ZoneStatus::Waiting,
            Phase::Working => ZoneStatus::Working,
            Phase::Completed => ZoneStatus::Completed,
            Phase::Idle => ZoneStatus::Idle,
        };
        if status_rank(candidate) > status_rank(status) {
            status = candidate;
        }
    }
    status
}

fn status_rank(status: ZoneStatus) -> u8 {
    match status {
        ZoneStatus::Idle => 0,
        ZoneStatus::Completed => 1,
        ZoneStatus::Working => 2,
        ZoneStatus::Waiting => 3,
        ZoneStatus::Error => 4,
    }
}

fn line(session: &SessionState, now: i64) -> LineSnapshot {
    let event: &IslandEvent = &session.event;
    let summary = event.detail.clone().unwrap_or_else(|| event.title.clone());
    let summary: String = summary.chars().take(MAX_LINE_CHARS).collect();
    LineSnapshot {
        id: event.id.clone(),
        session_id: event.source.session_id.clone(),
        label: event.source.label.clone().unwrap_or_else(|| event.source.session_id.clone()),
        summary,
        phase: event.phase,
        risk_level: event.risk.as_ref().map(|risk| risk.level).unwrap_or(floating_protocol::RiskLevel::None),
        age_ms: now.saturating_sub(session.received_at),
    }
}
