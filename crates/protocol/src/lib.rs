pub mod generated;
pub mod transport;

pub use generated::{
    Action, ActionStyle, Attention, CardSnapshot, DecisionEnvelope, DecisionOutcome, DetailLevel,
    DisplayState, EventSource, Field, IslandEvent, IslandSnapshot, LineSnapshot, Phase, Reply,
    ReplyBehavior, ReplyScope, Risk, RiskLevel, SourceKind, Zone, ZoneSnapshot, ZoneStatus,
};

/// Local socket payloads are one JSON value per line.
pub const PROTOCOL_VERSION: i64 = 1;

/// All failures that must fall back to the source tool's native prompt.
pub fn is_fallback(outcome: &DecisionOutcome) -> bool {
    !matches!(outcome, DecisionOutcome::Decided)
}
