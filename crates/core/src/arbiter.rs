use floating_protocol::Phase;

use crate::SessionState;

/// blocking > error > unread completion > waiting > working > idle.
pub fn rank(session: &SessionState) -> u8 {
    if session.event.attention == floating_protocol::Attention::Blocking {
        return 5;
    }
    match session.event.phase {
        Phase::Error => 4,
        Phase::Completed if session.unread => 3,
        Phase::Waiting => 2,
        Phase::Working => 1,
        _ => 0,
    }
}

pub fn ordered_sessions(sessions: &[SessionState]) -> Vec<&SessionState> {
    let mut ordered: Vec<&SessionState> = sessions.iter().collect();
    ordered.sort_by(|a, b| {
        rank(b)
            .cmp(&rank(a))
            .then(a.received_at.cmp(&b.received_at))
            .then(a.event.id.cmp(&b.event.id))
    });
    ordered
}

pub fn ordered_ids(sessions: &[SessionState]) -> Vec<String> {
    ordered_sessions(sessions).into_iter().map(|s| s.event.id.clone()).collect()
}
