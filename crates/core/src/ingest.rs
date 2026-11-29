use floating_protocol::{IslandEvent, PROTOCOL_VERSION};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IngestError {
    UnsupportedVersion,
    EmptyId,
    EmptySession,
    EmptyTitle,
    InvalidDeadline,
}

impl fmt::Display for IngestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::UnsupportedVersion => "unsupported protocol version",
            Self::EmptyId => "event id is empty",
            Self::EmptySession => "session id is empty",
            Self::EmptyTitle => "title is empty",
            Self::InvalidDeadline => "deadline precedes event timestamp",
        };
        f.write_str(message)
    }
}

impl std::error::Error for IngestError {}

pub fn validate(event: &IslandEvent) -> Result<(), IngestError> {
    if event.v != PROTOCOL_VERSION {
        return Err(IngestError::UnsupportedVersion);
    }
    if event.id.is_empty() {
        return Err(IngestError::EmptyId);
    }
    if event.source.session_id.is_empty() {
        return Err(IngestError::EmptySession);
    }
    if event.title.is_empty() {
        return Err(IngestError::EmptyTitle);
    }
    if event.deadline.is_some_and(|deadline| deadline < event.ts) {
        return Err(IngestError::InvalidDeadline);
    }
    Ok(())
}
