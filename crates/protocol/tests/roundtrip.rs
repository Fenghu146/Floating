use floating_protocol::{DecisionEnvelope, DecisionOutcome, IslandEvent, ReplyBehavior};

const EVENT: &str = r#"{
  "v": 1,
  "id": "evt_7Q2",
  "ts": 1763452800123,
  "source": { "kind": "amp", "sessionId": "T-01a2", "zone": "amp", "label": "api-server refactor" },
  "phase": "waiting",
  "attention": "blocking",
  "title": "Allow npm run test:unit?",
  "detail": "~/work/api-server",
  "fields": [
    { "k": "command", "v": "npm run test:unit" },
    { "k": "rule", "v": "Bash(npm run *) -> ask" }
  ],
  "risk": { "level": "low", "reasons": [] },
  "actions": [
    { "id": "allow_once", "label": "Allow once", "style": "primary", "reply": { "behavior": "allow", "scope": "once" } },
    { "id": "deny", "label": "Deny", "style": "danger", "reply": { "behavior": "deny" } }
  ],
  "deadline": 1763452860123
}"#;

#[test]
fn event_envelope_roundtrips_through_generated_types() {
    let event: IslandEvent = serde_json::from_str(EVENT).unwrap();
    assert_eq!(event.source.session_id, "T-01a2");
    assert_eq!(event.actions.as_ref().unwrap()[0].reply.behavior, ReplyBehavior::Allow);
    let encoded = serde_json::to_string(&event).unwrap();
    let decoded: IslandEvent = serde_json::from_str(&encoded).unwrap();
    assert_eq!(decoded, event);
}

#[test]
fn fallback_decision_is_not_a_decided_envelope() {
    let decision = DecisionEnvelope {
        v: 1,
        event_id: "evt_7Q2".into(),
        session_id: "T-01a2".into(),
        outcome: DecisionOutcome::Timeout,
        action_id: None,
        reply: None,
        confirmed_high_risk: None,
        decided_at: 1763452860123,
        reason: Some("deadline".into()),
    };
    assert!(floating_protocol::is_fallback(&decision.outcome));
    let encoded = serde_json::to_value(&decision).unwrap();
    assert_eq!(encoded["outcome"], "timeout");
    assert!(encoded.get("reply").is_none());
}
