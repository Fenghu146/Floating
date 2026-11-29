use floating_core::{arbiter, ingest, zones, CoreState, DecisionError, SessionState, UiCommand};
use floating_protocol::{
    Action, ActionStyle, Attention, EventSource, Field, IslandEvent, Phase, Reply, ReplyBehavior,
    ReplyScope, Risk, RiskLevel, SourceKind, Zone,
};

fn kind_for(zone: Zone) -> SourceKind {
    match zone {
        Zone::Browser => SourceKind::Browser,
        Zone::Amp => SourceKind::Amp,
        Zone::Pi => SourceKind::Pi,
        Zone::Other => SourceKind::Other,
    }
}

fn event(id: &str, session: &str, zone: Zone, phase: Phase, attention: Attention, ts: i64) -> IslandEvent {
    IslandEvent {
        v: 1,
        id: id.to_string(),
        ts,
        source: EventSource {
            kind: kind_for(zone),
            session_id: session.to_string(),
            zone,
            label: Some(format!("{session} label")),
        },
        phase,
        attention,
        title: format!("{id} title"),
        detail: None,
        fields: None,
        risk: None,
        actions: Some(vec![
            Action {
                id: "allow_once".to_string(),
                label: "Allow once".to_string(),
                style: ActionStyle::Primary,
                reply: Reply {
                    behavior: ReplyBehavior::Allow,
                    scope: Some(ReplyScope::Once),
                    updated_input: None,
                    confirm_high_risk: None,
                    message: None,
                    interrupt: None,
                },
            },
            Action {
                id: "deny".to_string(),
                label: "Deny".to_string(),
                style: ActionStyle::Danger,
                reply: Reply {
                    behavior: ReplyBehavior::Deny,
                    scope: None,
                    updated_input: None,
                    confirm_high_risk: None,
                    message: None,
                    interrupt: None,
                },
            },
        ]),
        deadline: None,
    }
}

#[test]
fn same_priority_orders_longest_waiting_first() {
    let older = SessionState::new(event("evt_old", "s-old", Zone::Amp, Phase::Working, Attention::None, 1000), 1000);
    let newer = SessionState::new(event("evt_new", "s-new", Zone::Amp, Phase::Working, Attention::None, 2000), 2000);
    assert_eq!(arbiter::ordered_ids(&[newer, older]), vec!["evt_old", "evt_new"]);
}

#[test]
fn same_session_event_replaces_previous_event() {
    let mut core = CoreState::new(1000);
    core.ingest(event("evt_1", "shared", Zone::Amp, Phase::Working, Attention::None, 1000)).unwrap();
    core.ingest(event("evt_2", "shared", Zone::Amp, Phase::Completed, Attention::Notify, 1100)).unwrap();
    let sessions = core.sessions();
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].event.id, "evt_2");
    assert_eq!(sessions[0].event.phase, Phase::Completed);
}

#[test]
fn limited_width_degrades_instead_of_growing() {
    let mut core = CoreState::new(1000);
    for (index, zone) in [Zone::Browser, Zone::Amp, Zone::Pi, Zone::Other].into_iter().enumerate() {
        core.ingest(event(&format!("evt_{index}"), &format!("s-{index}"), zone, Phase::Working, Attention::None, 1000 + index as i64)).unwrap();
    }
    for index in 0..3 {
        core.ingest(event(&format!("extra_{index}"), &format!("extra-{index}"), Zone::Amp, Phase::Working, Attention::None, 2000 + index)).unwrap();
    }
    let snapshot = core.snapshot();
    assert_eq!(snapshot.visible_zone_count, Some(3));
    assert_eq!(snapshot.hidden_zone_count, Some(1));
    assert_eq!(snapshot.detail_level, floating_protocol::DetailLevel::L0);
    let other = snapshot.zones.iter().find(|z| z.zone == Zone::Other).unwrap();
    assert!(other.lines.is_empty());

    let sessions = core.sessions();
    let expanded = zones::build(&sessions, 3000, true);
    let amp = expanded.iter().find(|z| z.zone == Zone::Amp).unwrap();
    assert_eq!(amp.lines.len(), 2);
    assert_eq!(amp.hidden_count, 2);
}

#[test]
fn approval_card_is_not_covered_by_transient_events() {
    let mut core = CoreState::new(1000);
    core.ingest(event("approval", "s-approval", Zone::Amp, Phase::Waiting, Attention::Blocking, 1000)).unwrap();
    core.ingest(event("done", "s-done", Zone::Pi, Phase::Completed, Attention::Notify, 1100)).unwrap();
    assert_eq!(core.snapshot().display, floating_protocol::DisplayState::Blocking);
    assert_eq!(core.snapshot().active.unwrap().event.id, "approval");

    core.tick(20_000);
    assert_eq!(core.snapshot().display, floating_protocol::DisplayState::Blocking);
    assert_eq!(core.snapshot().active.unwrap().event.id, "approval");
}

#[test]
fn high_risk_approval_requires_hold_confirmation() {
    let mut risky = event("risk", "s-risk", Zone::Amp, Phase::Waiting, Attention::Blocking, 1000);
    risky.risk = Some(Risk { level: RiskLevel::High, reasons: Some(vec!["rm -rf".to_string()]) });
    let mut core = CoreState::new(1000);
    core.ingest(risky).unwrap();
    assert_eq!(core.decide("risk", "allow_once", false), Err(DecisionError::HighRiskBlocked));
    assert_eq!(core.snapshot().display, floating_protocol::DisplayState::Blocking);

    let decision = core.decide("risk", "allow_once", true).unwrap();
    assert_eq!(decision.outcome, floating_protocol::DecisionOutcome::Decided);
    assert_eq!(decision.action_id.as_deref(), Some("allow_once"));
    assert_eq!(core.snapshot().display, floating_protocol::DisplayState::Collapsed);
}

#[test]
fn suppression_keeps_only_status_dots() {
    let mut core = CoreState::new(1000);
    core.ingest(event("done", "s-done", Zone::Pi, Phase::Completed, Attention::Notify, 1000)).unwrap();
    core.apply(UiCommand::Suppress(true));
    let snapshot = core.snapshot();
    assert_eq!(snapshot.display, floating_protocol::DisplayState::Collapsed);
    assert!(snapshot.active.is_none());
    assert_eq!(snapshot.suppressed, Some(true));
    assert!(snapshot.zones.iter().any(|z| z.zone == Zone::Pi && z.count == 1));
}

#[test]
fn invalid_events_are_rejected_at_ingest() {
    let mut bad = event("bad", "s-bad", Zone::Amp, Phase::Working, Attention::None, 1000);
    bad.v = 2;
    assert_eq!(ingest::validate(&bad), Err(ingest::IngestError::UnsupportedVersion));
    bad.v = 1;
    bad.id.clear();
    assert_eq!(ingest::validate(&bad), Err(ingest::IngestError::EmptyId));
}

#[test]
fn high_risk_patterns_are_detected_from_payload() {
    let mut risky = event("rm", "s-rm", Zone::Amp, Phase::Waiting, Attention::Blocking, 1000);
    risky.fields = Some(vec![Field { k: "command".to_string(), v: "rm -rf ./build".to_string() }]);
    assert!(floating_core::approval::is_high_risk(&risky));

    let safe = event("test", "s-test", Zone::Amp, Phase::Waiting, Attention::Blocking, 1000);
    assert!(!floating_core::approval::is_high_risk(&safe));
}
