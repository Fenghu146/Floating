//! Tray icon state derived from Core snapshots. Core still owns arbitration;
//! this module only picks one of six embedded icons and the menu labels.

use floating_protocol::{Attention, DisplayState, IslandSnapshot, ZoneStatus};

pub const ID_SHOW: &str = "show";
pub const ID_RESUME: &str = "resume";
pub const ID_AUTOSTART: &str = "autostart";
pub const ID_QUIT: &str = "quit";

pub const LABEL_SHOW: &str = "显示 / 隐藏";
pub const LABEL_PAUSE: &str = "暂停提醒";
pub const LABEL_RESUME: &str = "恢复提醒";
pub const LABEL_AUTOSTART: &str = "开机自启";
pub const LABEL_QUIT: &str = "退出";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayState {
    Idle,
    Unread,
    Approval,
    PausedIdle,
    PausedUnread,
    PausedApproval,
}

impl TrayState {
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Idle => include_bytes!("../icons/tray/tray-idle.png"),
            Self::Unread => include_bytes!("../icons/tray/tray-unread.png"),
            Self::Approval => include_bytes!("../icons/tray/tray-approval.png"),
            Self::PausedIdle => include_bytes!("../icons/tray/tray-paused-idle.png"),
            Self::PausedUnread => include_bytes!("../icons/tray/tray-paused-unread.png"),
            Self::PausedApproval => include_bytes!("../icons/tray/tray-paused-approval.png"),
        }
    }

    pub fn icon(self) -> tauri::image::Image<'static> {
        tauri::image::Image::from_bytes(self.bytes()).expect("embedded tray icon")
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Unread => "有未读",
            Self::Approval => "等审批",
            Self::PausedIdle => "空闲（已暂停）",
            Self::PausedUnread => "有未读（已暂停）",
            Self::PausedApproval => "等审批（已暂停）",
        }
    }
}

pub fn tray_state(snapshot: &IslandSnapshot, paused: bool) -> TrayState {
    let approval = snapshot.display == DisplayState::Blocking
        || snapshot
            .active
            .as_ref()
            .is_some_and(|card| card.event.attention == Attention::Blocking);
    let unread = approval
        || snapshot.active.is_some()
        || snapshot.zones.iter().any(|zone| {
            zone.count > 0 && matches!(zone.status, ZoneStatus::Completed | ZoneStatus::Error)
        });
    match (paused, approval, unread) {
        (true, true, _) => TrayState::PausedApproval,
        (true, false, true) => TrayState::PausedUnread,
        (true, false, false) => TrayState::PausedIdle,
        (false, true, _) => TrayState::Approval,
        (false, false, true) => TrayState::Unread,
        (false, false, false) => TrayState::Idle,
    }
}

pub fn pause_id(minutes: u32) -> String {
    format!("pause_{minutes}")
}

pub fn pause_label(minutes: u32) -> String {
    format!("暂停 {minutes} 分钟")
}

#[cfg(test)]
mod tests {
    use floating_protocol::{DisplayState, IslandSnapshot};
    use serde_json::json;

    fn snapshot(display: &str, zone_status: &str, attention: Option<&str>) -> IslandSnapshot {
        let mut value = json!({
            "v": 1,
            "ts": 1,
            "display": display,
            "detailLevel": "l0",
            "zones": [{
                "zone": "amp",
                "status": zone_status,
                "count": 1,
                "lines": [],
                "hiddenCount": 0
            }]
        });
        if let Some(attention) = attention {
            value["active"] = json!({
                "event": {
                    "v": 1,
                    "id": "evt-1",
                    "ts": 1,
                    "source": { "kind": "amp", "sessionId": "s1", "zone": "amp" },
                    "phase": "waiting",
                    "attention": attention,
                    "title": "tool.call"
                },
                "highRisk": false,
                "remainingMs": 1000
            });
        }
        serde_json::from_value(value).expect("valid snapshot fixture")
    }

    #[test]
    fn idle_snapshot_uses_idle_icon() {
        let snapshot = snapshot("collapsed", "idle", None);
        assert_eq!(super::tray_state(&snapshot, false), super::TrayState::Idle);
    }

    #[test]
    fn unread_completion_uses_unread_icon() {
        let snapshot = snapshot("transient", "completed", Some("none"));
        assert_eq!(super::tray_state(&snapshot, false), super::TrayState::Unread);
    }

    #[test]
    fn blocking_approval_wins_over_unread() {
        let snapshot = snapshot("blocking", "completed", Some("blocking"));
        assert_eq!(super::tray_state(&snapshot, false), super::TrayState::Approval);
    }

    #[test]
    fn paused_keeps_the_underlying_state() {
        let unread = snapshot("transient", "completed", Some("none"));
        assert_eq!(super::tray_state(&unread, true), super::TrayState::PausedUnread);
        let approval = snapshot("blocking", "waiting", Some("blocking"));
        assert_eq!(super::tray_state(&approval, true), super::TrayState::PausedApproval);
    }

    #[test]
    fn non_blocking_card_does_not_claim_approval() {
        let snapshot = snapshot("transient", "completed", Some("notify"));
        assert_eq!(super::tray_state(&snapshot, false), super::TrayState::Unread);
        assert_eq!(snapshot.display, DisplayState::Transient);
    }
}
