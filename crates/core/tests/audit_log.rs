use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use floating_core::audit::{day_stamp, file_for_day, AuditLog, AuditRecord};
use floating_protocol::{
    Action, ActionStyle, Attention, DecisionEnvelope, DecisionOutcome, EventSource, Field,
    IslandEvent, Phase, Reply, ReplyBehavior, ReplyScope, Zone,
};

const DAY_MS: i64 = 86_400_000;
const NOW: i64 = 1_800_000_000_000;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn tempdir() -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("floating-audit-{nanos}-{id}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn record(ts: i64, command: &str) -> AuditRecord {
    AuditRecord {
        time: format!("ts-{ts}"),
        ts,
        source: "other".to_string(),
        source_label: Some("Claude Code".to_string()),
        session: "session-1".to_string(),
        event_id: format!("evt-{ts}"),
        command: command.to_string(),
        rule: "PermissionRequest(Bash) → ask".to_string(),
        decision: "allow".to_string(),
        scope: Some("once".to_string()),
        elapsed_ms: 321,
        human: true,
        prompt: None,
    }
}

fn event() -> IslandEvent {
    IslandEvent {
        v: 1,
        id: "evt-audit".to_string(),
        ts: NOW - 1_000,
        source: EventSource {
            kind: floating_protocol::SourceKind::Other,
            session_id: "session-1".to_string(),
            zone: Zone::Other,
            label: Some("Claude Code".to_string()),
        },
        phase: Phase::Waiting,
        attention: Attention::Blocking,
        title: "Claude Code asks: Bash".to_string(),
        detail: None,
        fields: Some(vec![
            Field { k: "command".to_string(), v: "echo AUDIT_OK".to_string() },
            Field { k: "rule".to_string(), v: "Bash(echo *) → ask".to_string() },
            Field { k: "prompt".to_string(), v: "SECRET_PROMPT".to_string() },
        ]),
        risk: None,
        actions: Some(vec![Action {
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
        }]),
        deadline: None,
    }
}

fn decision() -> DecisionEnvelope {
    DecisionEnvelope {
        v: 1,
        event_id: "evt-audit".to_string(),
        session_id: "session-1".to_string(),
        outcome: DecisionOutcome::Decided,
        action_id: Some("allow_once".to_string()),
        reply: Some(Reply {
            behavior: ReplyBehavior::Allow,
            scope: Some(ReplyScope::Once),
            updated_input: None,
            confirm_high_risk: None,
            message: None,
            interrupt: None,
        }),
        confirmed_high_risk: None,
        decided_at: NOW,
        reason: None,
    }
}

fn write_day_file(dir: &Path, ts: i64, line: &str) {
    let mut file = File::create(file_for_day(dir, ts)).unwrap();
    writeln!(file, "{line}").unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut entries: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    entries.sort();
    entries
}

#[test]
fn daily_rotation_writes_one_jsonl_file_per_day() {
    let dir = tempdir();
    let log = AuditLog::new(&dir);
    log.append(&record(NOW, "day0")).unwrap();
    log.append(&record(NOW + DAY_MS, "day1")).unwrap();
    assert_eq!(
        names(&dir),
        vec![
            format!("audit-{}.jsonl", day_stamp(NOW)),
            format!("audit-{}.jsonl", day_stamp(NOW + DAY_MS)),
        ]
    );
    assert_eq!(fs::read_to_string(file_for_day(&dir, NOW)).unwrap().lines().count(), 1);
    assert_eq!(fs::read_to_string(file_for_day(&dir, NOW + DAY_MS)).unwrap().lines().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn small_retention_threshold_prunes_expired_files() {
    let dir = tempdir();
    let log = AuditLog::with_retention_days(&dir, 2);
    for offset in [-5, -2, -1, 0] {
        write_day_file(&dir, NOW + offset * DAY_MS, "{}");
    }
    let removed = log.prune(NOW).unwrap();
    assert_eq!(removed, 2);
    assert_eq!(
        names(&dir),
        vec![
            format!("audit-{}.jsonl", day_stamp(NOW - DAY_MS)),
            format!("audit-{}.jsonl", day_stamp(NOW)),
        ]
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn append_applies_retention_cleanup() {
    let dir = tempdir();
    let log = AuditLog::with_retention_days(&dir, 1);
    write_day_file(&dir, NOW - 3 * DAY_MS, "{}");
    log.append(&record(NOW, "today")).unwrap();
    assert_eq!(names(&dir), vec![format!("audit-{}.jsonl", day_stamp(NOW))]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn export_filters_by_time_range() {
    let dir = tempdir();
    let log = AuditLog::new(&dir);
    log.append(&record(NOW - 3 * DAY_MS, "old")).unwrap();
    log.append(&record(NOW, "today")).unwrap();
    let exported = log.export(Some(NOW - DAY_MS), Some(NOW + DAY_MS)).unwrap();
    assert_eq!(exported.len(), 1);
    assert_eq!(exported[0].command, "today");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn decision_record_captures_command_rule_elapsed_and_human() {
    let audit = AuditRecord::from_decision(&event(), &decision(), true, false);
    assert_eq!(audit.ts, NOW);
    assert_eq!(audit.source, "other");
    assert_eq!(audit.source_label.as_deref(), Some("Claude Code"));
    assert_eq!(audit.session, "session-1");
    assert_eq!(audit.event_id, "evt-audit");
    assert_eq!(audit.command, "echo AUDIT_OK");
    assert_eq!(audit.rule, "Bash(echo *) → ask");
    assert_eq!(audit.decision, "allow");
    assert_eq!(audit.scope.as_deref(), Some("once"));
    assert_eq!(audit.elapsed_ms, 1_000);
    assert!(audit.human);
    assert_eq!(audit.prompt, None);
}

#[test]
fn prompt_is_recorded_only_with_explicit_opt_in() {
    let audit = AuditRecord::from_decision(&event(), &decision(), false, true);
    assert_eq!(audit.prompt.as_deref(), Some("SECRET_PROMPT"));
    assert!(!audit.human);
}
