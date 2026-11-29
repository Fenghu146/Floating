//! Rust Core: the only owner of normalization, arbitration and display state.

pub mod approval;
pub mod arbiter;
pub mod audit;
pub mod ingest;
pub mod server;
pub mod zones;

use std::collections::{HashMap, VecDeque};

use floating_protocol::{
    Attention, CardSnapshot, DecisionEnvelope, DecisionOutcome, DetailLevel, DisplayState,
    IslandEvent, IslandSnapshot, Phase, Reply, RiskLevel, Zone,
};

use crate::arbiter::ordered_sessions;

const COMPLETED_TTL_MS: i64 = 5_000;
const ERROR_TTL_MS: i64 = 12_000;

#[derive(Clone, Debug)]
pub struct SessionState {
    pub event: IslandEvent,
    pub received_at: i64,
    pub updated_at: i64,
    pub unread: bool,
}

impl SessionState {
    pub fn new(event: IslandEvent, now: i64) -> Self {
        let unread = matches!(event.phase, Phase::Completed | Phase::Error)
            || event.attention != Attention::None;
        Self { event, received_at: now, updated_at: now, unread }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ManualMode {
    Peek,
    List,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiCommand {
    Peek,
    EndPeek,
    Expand,
    Collapse,
    Suppress(bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecisionError {
    NotFound,
    NotBlocking,
    InvalidAction,
    HighRiskBlocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecisionRequest {
    pub event_id: String,
    pub action_id: String,
    pub confirmed_high_risk: bool,
}

#[derive(Default)]
pub struct CoreState {
    now: i64,
    sessions: HashMap<(Zone, String), SessionState>,
    blocking_ids: VecDeque<String>,
    transient_id: Option<String>,
    manual: Option<ManualMode>,
    suppressed: bool,
}

impl CoreState {
    pub fn new(now: i64) -> Self {
        Self { now, ..Self::default() }
    }

    pub fn ingest(&mut self, event: IslandEvent) -> Result<(), ingest::IngestError> {
        ingest::validate(&event)?;
        let key = (event.source.zone, event.source.session_id.clone());
        let received_at = self.sessions.get(&key).map_or(event.ts, |old| old.received_at);
        let mut session = SessionState::new(event, self.now);
        session.received_at = received_at;
        session.unread = session.unread
            || matches!(session.event.phase, Phase::Completed | Phase::Error)
            || session.event.attention == Attention::Blocking;

        if session.event.attention == Attention::Blocking {
            if !self.blocking_ids.contains(&session.event.id) {
                self.blocking_ids.push_back(session.event.id.clone());
            }
            self.transient_id = None;
        } else if matches!(session.event.phase, Phase::Completed | Phase::Error)
            && self.blocking_ids.is_empty()
            && self.transient_id.is_none()
        {
            self.transient_id = Some(session.event.id.clone());
        }
        self.sessions.insert(key, session);
        Ok(())
    }

    pub fn sessions(&self) -> Vec<SessionState> {
        let all: Vec<SessionState> = self.sessions.values().cloned().collect();
        ordered_sessions(&all).into_iter().cloned().collect()
    }

    pub fn tick(&mut self, now: i64) {
        self.now = now;
        let mut expired = Vec::new();
        for session in self.sessions.values_mut() {
            let ttl = if session.event.phase == Phase::Error { ERROR_TTL_MS } else { COMPLETED_TTL_MS };
            if matches!(session.event.phase, Phase::Completed | Phase::Error)
                && session.unread
                && now.saturating_sub(session.updated_at) >= ttl
            {
                session.unread = false;
                expired.push(session.event.id.clone());
            }
        }
        if self.transient_id.as_ref().is_some_and(|id| expired.contains(id)) {
            self.select_transient();
        }
    }

    pub fn apply(&mut self, command: UiCommand) {
        match command {
            UiCommand::Peek => self.manual = Some(ManualMode::Peek),
            UiCommand::EndPeek => {
                if self.manual == Some(ManualMode::Peek) {
                    self.manual = None;
                }
            }
            UiCommand::Expand => self.manual = Some(ManualMode::List),
            UiCommand::Collapse => self.manual = None,
            UiCommand::Suppress(true) => {
                self.suppressed = true;
                self.manual = None;
                self.transient_id = None;
            }
            UiCommand::Suppress(false) => {
                self.suppressed = false;
                self.select_transient();
            }
        }
    }

    pub fn snapshot(&self) -> IslandSnapshot {
        let sessions = self.sessions();
        let zones = zones::build(&sessions, self.now, self.manual == Some(ManualMode::List));
        let active_zones = zones.iter().filter(|zone| zone.count > 0).count();
        let visible = active_zones.min(zones::MAX_VISIBLE_ZONES);

        let blocking = self.blocking_event().cloned();
        let transient = if blocking.is_none() { self.transient_event().cloned() } else { None };
        let transient_present = transient.is_some();
        let card_event = if self.suppressed {
            None
        } else if let Some(event) = blocking.or(transient) {
            Some(event)
        } else if self.manual == Some(ManualMode::Peek) {
            sessions.first().map(|session| session.event.clone())
        } else {
            None
        };

        let display = if self.suppressed {
            DisplayState::Collapsed
        } else if !self.blocking_ids.is_empty() {
            DisplayState::Blocking
        } else if self.manual == Some(ManualMode::List) {
            DisplayState::List
        } else if transient_present {
            DisplayState::Transient
        } else if self.manual == Some(ManualMode::Peek) {
            DisplayState::Peek
        } else {
            DisplayState::Collapsed
        };

        let detail_level = if card_event.is_some() {
            DetailLevel::L2
        } else if display == DisplayState::List {
            DetailLevel::L1
        } else {
            DetailLevel::L0
        };

        let active = card_event.map(|event| CardSnapshot {
            high_risk: approval::is_high_risk(&event),
            remaining_ms: event.deadline.map_or(-1, |deadline| deadline.saturating_sub(self.now)),
            event,
        });

        IslandSnapshot {
            v: floating_protocol::PROTOCOL_VERSION,
            ts: self.now,
            display,
            detail_level,
            zones,
            active,
            visible_zone_count: Some(visible as i64),
            hidden_zone_count: Some((active_zones - visible) as i64),
            suppressed: Some(self.suppressed),
        }
    }

    pub fn decide(
        &mut self,
        event_id: &str,
        action_id: &str,
        confirmed_high_risk: bool,
    ) -> Result<DecisionEnvelope, DecisionError> {
        if !self.blocking_ids.iter().any(|id| id == event_id) {
            return Err(DecisionError::NotFound);
        }
        let event = self
            .sessions
            .values()
            .find(|s| s.event.id == event_id)
            .cloned()
            .ok_or(DecisionError::NotFound)?;
        let action = event
            .event
            .actions
            .as_ref()
            .and_then(|actions| actions.iter().find(|action| action.id == action_id))
            .cloned()
            .ok_or(DecisionError::InvalidAction)?;
        let behavior = action.reply.behavior;
        if approval::requires_hold(&event.event, behavior) && !confirmed_high_risk {
            return Err(DecisionError::HighRiskBlocked);
        }

        self.blocking_ids.retain(|id| id != event_id);
        let key = (event.event.source.zone, event.event.source.session_id.clone());
        if let Some(session) = self.sessions.get_mut(&key) {
            session.event.phase = Phase::Completed;
            session.event.attention = Attention::None;
            session.unread = false;
            session.updated_at = self.now;
        }
        self.select_transient();

        let mut reply: Reply = action.reply.clone();
        if confirmed_high_risk {
            reply.confirm_high_risk = Some(true);
        }
        Ok(DecisionEnvelope {
            v: floating_protocol::PROTOCOL_VERSION,
            event_id: event_id.to_string(),
            session_id: event.event.source.session_id.clone(),
            outcome: DecisionOutcome::Decided,
            action_id: Some(action_id.to_string()),
            reply: Some(reply),
            confirmed_high_risk: Some(confirmed_high_risk),
            decided_at: self.now,
            reason: None,
        })
    }

    pub fn blocking_event(&self) -> Option<&IslandEvent> {
        self.blocking_ids
            .front()
            .and_then(|id| self.sessions.values().find(|s| &s.event.id == id))
            .map(|session| &session.event)
    }

    pub fn transient_event(&self) -> Option<&IslandEvent> {
        self.transient_id
            .as_ref()
            .and_then(|id| self.sessions.values().find(|s| &s.event.id == id))
            .map(|session| &session.event)
    }

    pub fn phase_of(&self, session_id: &str) -> Option<Phase> {
        self.sessions.values().find(|s| s.event.source.session_id == session_id).map(|s| s.event.phase)
    }

    pub fn zone_of(&self, session_id: &str) -> Option<Zone> {
        self.sessions.values().find(|s| s.event.source.session_id == session_id).map(|s| s.event.source.zone)
    }

    pub fn now(&self) -> i64 {
        self.now
    }

    pub fn event_by_id(&self, event_id: &str) -> Option<IslandEvent> {
        self.sessions.values().find(|s| s.event.id == event_id).map(|s| s.event.clone())
    }

    pub fn risk_level_of(&self, event_id: &str) -> Option<RiskLevel> {
        self.sessions
            .values()
            .find(|s| s.event.id == event_id)
            .and_then(|s| s.event.risk.as_ref())
            .map(|risk| risk.level)
    }

    fn select_transient(&mut self) {
        let candidate = if self.blocking_ids.is_empty() {
            self.sessions
                .values()
                .filter(|s| s.unread && matches!(s.event.phase, Phase::Completed | Phase::Error))
                .min_by_key(|s| s.received_at)
                .map(|s| s.event.id.clone())
        } else {
            None
        };
        self.transient_id = candidate;
    }
}
