//! Local JSONL audit trail for approvals the island decided on behalf of a tool.
//!
//! One file per UTC day. Files older than the retention window are removed on
//! append and can be pruned explicitly by `island-audit prune`.

use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use floating_protocol::{DecisionEnvelope, IslandEvent, ReplyBehavior, ReplyScope};
use serde::{Deserialize, Serialize};

pub const DEFAULT_RETENTION_DAYS: u32 = 30;
const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    /// RFC3339 UTC timestamp derived from `ts`.
    pub time: String,
    pub ts: i64,
    /// Protocol source kind, e.g. `other` for Claude Code.
    pub source: String,
    pub source_label: Option<String>,
    pub session: String,
    pub event_id: String,
    /// Raw command or target from the approval card.
    pub command: String,
    /// Rule that made the request blocking.
    pub rule: String,
    pub decision: String,
    pub scope: Option<String>,
    pub elapsed_ms: i64,
    /// True when a person clicked the island, false for test auto-approval.
    pub human: bool,
    /// Only populated with an explicit opt-in.
    pub prompt: Option<String>,
}

impl AuditRecord {
    pub fn from_decision(
        event: &IslandEvent,
        decision: &DecisionEnvelope,
        human: bool,
        capture_prompt: bool,
    ) -> Self {
        let ts = decision.decided_at;
        let fields = event.fields.as_deref().unwrap_or(&[]);
        let find = |key: &str| {
            fields
                .iter()
                .find(|field| field.k == key && !field.v.is_empty())
                .map(|field| field.v.as_str())
        };
        let command = ["command", "file_path", "path", "url"]
            .into_iter()
            .find_map(find)
            .or(event.detail.as_deref())
            .unwrap_or(&event.title)
            .to_string();
        let rule = find("rule")
            .map(str::to_string)
            .or_else(|| {
                event
                    .risk
                    .as_ref()
                    .and_then(|risk| risk.reasons.as_ref())
                    .and_then(|reasons| reasons.first().cloned())
            })
            .unwrap_or_else(|| "unknown".to_string());
        let decision_name = match decision.reply.as_ref().map(|reply| reply.behavior) {
            Some(ReplyBehavior::Allow) => "allow",
            Some(ReplyBehavior::Deny) => "deny",
            Some(ReplyBehavior::Modify) => "modify",
            Some(ReplyBehavior::None) | None => "none",
        };
        let scope = decision.reply.as_ref().and_then(|reply| reply.scope).map(|scope| match scope {
            ReplyScope::Once => "once",
            ReplyScope::Session => "session",
            ReplyScope::Always => "always",
        });
        Self {
            time: rfc3339(ts),
            ts,
            source: source_kind(event),
            source_label: event.source.label.clone(),
            session: event.source.session_id.clone(),
            event_id: event.id.clone(),
            command,
            rule,
            decision: decision_name.to_string(),
            scope: scope.map(str::to_string),
            elapsed_ms: ts.saturating_sub(event.ts).max(0),
            human,
            prompt: if capture_prompt { find("prompt").map(str::to_string) } else { None },
        }
    }
}

fn source_kind(event: &IslandEvent) -> String {
    format!("{:?}", event.source.kind).to_lowercase()
}

pub struct AuditLog {
    dir: PathBuf,
    retention_days: u32,
}

impl AuditLog {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self::with_retention_days(dir, DEFAULT_RETENTION_DAYS)
    }

    pub fn with_retention_days(dir: impl Into<PathBuf>, retention_days: u32) -> Self {
        Self { dir: dir.into(), retention_days }
    }

    pub fn from_env() -> Self {
        Self::with_retention_days(default_dir(), retention_days_from_env())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn retention_days(&self) -> u32 {
        self.retention_days
    }

    /// Appends one JSON line to the file for the record's UTC day, then prunes.
    pub fn append(&self, record: &AuditRecord) -> io::Result<PathBuf> {
        fs::create_dir_all(&self.dir)?;
        self.prune(record.ts)?;
        let path = file_for_day(&self.dir, record.ts);
        let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
        let mut line = serde_json::to_string(record)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        line.push('\n');
        file.write_all(line.as_bytes())?;
        file.flush()?;
        Ok(path)
    }

    /// Removes day files before the retention cutoff. Returns the number removed.
    pub fn prune(&self, now_ms: i64) -> io::Result<usize> {
        let window = self.retention_days.saturating_sub(1) as i64;
        let cutoff = day_stamp(now_ms.saturating_sub(window.saturating_mul(DAY_MS)));
        let mut removed = 0;
        for path in self.files()? {
            let Some(day) = day_from_file(&path) else { continue };
            if day.as_str() < cutoff.as_str() {
                fs::remove_file(path)?;
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// Sorted day files, oldest first.
    pub fn files(&self) -> io::Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        if !self.dir.exists() {
            return Ok(paths);
        }
        for entry in fs::read_dir(&self.dir)? {
            let path = entry?.path();
            if path.is_file() && day_from_file(&path).is_some() {
                paths.push(path);
            }
        }
        paths.sort();
        Ok(paths)
    }

    /// Returns records in the inclusive epoch-millisecond range, oldest first.
    pub fn export(&self, since_ms: Option<i64>, until_ms: Option<i64>) -> io::Result<Vec<AuditRecord>> {
        let mut records = Vec::new();
        for path in self.files()? {
            let file = File::open(path)?;
            for line in BufReader::new(file).lines() {
                let line = line?;
                if line.trim().is_empty() {
                    continue;
                }
                let record: AuditRecord = match serde_json::from_str(&line) {
                    Ok(record) => record,
                    Err(error) => {
                        eprintln!("island-audit: skipping malformed line: {error}");
                        continue;
                    }
                };
                if since_ms.is_some_and(|since| record.ts < since)
                    || until_ms.is_some_and(|until| record.ts > until)
                {
                    continue;
                }
                records.push(record);
            }
        }
        records.sort_by_key(|record| record.ts);
        Ok(records)
    }
}

pub fn default_dir() -> PathBuf {
    if let Ok(dir) = env::var("FLOATING_AUDIT_DIR") {
        return PathBuf::from(dir);
    }
    let home = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME"));
    home.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(".")).join(".floating").join("audit")
}

pub fn retention_days_from_env() -> u32 {
    env::var("FLOATING_AUDIT_RETENTION_DAYS")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(DEFAULT_RETENTION_DAYS)
}

pub fn capture_prompt_from_env() -> bool {
    env::var("FLOATING_AUDIT_CAPTURE_PROMPT").is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"))
}

pub fn file_for_day(dir: &Path, ts_ms: i64) -> PathBuf {
    dir.join(format!("audit-{}.jsonl", day_stamp(ts_ms)))
}

fn day_from_file(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy();
    let stem = name.strip_prefix("audit-")?.strip_suffix(".jsonl")?;
    (stem.len() == 10 && stem.chars().enumerate().all(|(i, c)| if i == 4 || i == 7 { c == '-' } else { c.is_ascii_digit() }))
        .then(|| stem.to_string())
}

/// UTC calendar day as `YYYY-MM-DD` (days since 1970-01-01).
pub fn day_stamp(ts_ms: i64) -> String {
    let (year, month, day) = civil_from_days(ts_ms.div_euclid(DAY_MS));
    format!("{year:04}-{month:02}-{day:02}")
}

fn rfc3339(ts_ms: i64) -> String {
    let days = ts_ms.div_euclid(DAY_MS);
    let seconds = ts_ms.rem_euclid(DAY_MS) / 1000;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        seconds / 3600,
        (seconds % 3600) / 60,
        seconds % 60
    )
}

/// Parse `YYYY-MM-DD` as the first instant of that UTC day.
pub fn parse_day_ms(value: &str) -> Result<i64, String> {
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 3 {
        return Err(format!("invalid day: {value}"));
    }
    let year: i64 = parts[0].parse().map_err(|_| format!("invalid day: {value}"))?;
    let month: i64 = parts[1].parse().map_err(|_| format!("invalid day: {value}"))?;
    let day: i64 = parts[2].parse().map_err(|_| format!("invalid day: {value}"))?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err(format!("invalid day: {value}"));
    }
    Ok(days_from_civil(year, month, day).saturating_mul(DAY_MS))
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = mp + if mp < 10 { 3 } else { -9 };
    if month <= 2 {
        year += 1;
    }
    (year, month, day)
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = year - if month <= 2 { 1 } else { 0 };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
