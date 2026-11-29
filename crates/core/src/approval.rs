use floating_protocol::{IslandEvent, ReplyBehavior, RiskLevel};

const HIGH_RISK_PATTERNS: [&str; 9] = [
    "rm -rf",
    "sudo ",
    "git push --force",
    "--force-with-lease",
    "curl ",
    "wget ",
    "| sh",
    "| bash",
    "dd if=",
];

/// Conservative, local-only classifier. False positives are acceptable; silent
/// passes are not. The source tool still gets its native prompt on any fallback.
pub fn is_high_risk(event: &IslandEvent) -> bool {
    if event.risk.as_ref().is_some_and(|risk| risk.level == RiskLevel::High) {
        return true;
    }

    let mut haystack = event.title.to_lowercase();
    haystack.push(' ');
    haystack.push_str(&event.detail.clone().unwrap_or_default().to_lowercase());
    if let Some(fields) = &event.fields {
        for field in fields {
            haystack.push(' ');
            haystack.push_str(&field.v.to_lowercase());
            let key = field.k.to_lowercase();
            if ["path", "file", "target", "write"].contains(&key.as_str())
                && (field.v.starts_with('/') || is_windows_absolute(&field.v))
            {
                return true;
            }
            if key == "url" && (field.v.starts_with("http://") || field.v.starts_with("https://")) {
                return true;
            }
        }
    }
    if HIGH_RISK_PATTERNS.iter().any(|pattern| haystack.contains(pattern)) {
        return true;
    }
    haystack.contains("http://") || haystack.contains("https://")
}

fn is_windows_absolute(value: &str) -> bool {
    let bytes = value.as_bytes();
    bytes.len() >= 3 && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/')
}

pub fn requires_hold(event: &IslandEvent, behavior: ReplyBehavior) -> bool {
    matches!(behavior, ReplyBehavior::Allow | ReplyBehavior::Modify) && is_high_risk(event)
}
