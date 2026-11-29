use std::fmt;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use floating_protocol::{DecisionEnvelope, DecisionOutcome, IslandEvent, PROTOCOL_VERSION};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

#[derive(Debug)]
pub enum BridgeError {
    Transport(std::io::Error),
    InvalidEvent(&'static str),
}

impl fmt::Display for BridgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Transport(error) => write!(f, "transport error: {error}"),
            Self::InvalidEvent(reason) => write!(f, "invalid event: {reason}"),
        }
    }
}

impl std::error::Error for BridgeError {}

pub fn now_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

pub fn now_us() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_micros() as i64
}

/// Sends one NDJSON event and waits for exactly one decision envelope.
/// Any failure maps to `None`: the adapter must then return nothing so the
/// source tool falls back to its own native prompt.
pub async fn exchange_stream<S>(
    stream: S,
    event: IslandEvent,
    timeout_ms: u64,
) -> Result<Option<DecisionEnvelope>, BridgeError>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    if event.v != PROTOCOL_VERSION || event.id.is_empty() || event.source.session_id.is_empty() {
        return Err(BridgeError::InvalidEvent("version, id or sessionId"));
    }

    let (reader, mut writer) = tokio::io::split(stream);
    let mut line = serde_json::to_string(&event).map_err(|_| BridgeError::InvalidEvent("serialize"))?;
    line.push('\n');
    writer.write_all(line.as_bytes()).await.map_err(BridgeError::Transport)?;
    writer.flush().await.map_err(BridgeError::Transport)?;

    let absolute_deadline = event.deadline.unwrap_or_else(|| now_millis() + timeout_ms as i64);
    let wait_ms = absolute_deadline.saturating_sub(now_millis()).min(timeout_ms as i64).max(0) as u64;
    let mut lines = BufReader::new(reader).lines();
    let response = match tokio::time::timeout(Duration::from_millis(wait_ms), lines.next_line()).await {
        Ok(Ok(Some(response))) => response,
        Ok(Ok(None)) | Ok(Err(_)) | Err(_) => return Ok(None),
    };
    let decision: DecisionEnvelope = match serde_json::from_str(&response) {
        Ok(decision) => decision,
        Err(_) => return Ok(None),
    };
    if decision.outcome != DecisionOutcome::Decided || decision.reply.is_none() {
        return Ok(None);
    }
    Ok(Some(decision))
}

#[cfg(unix)]
pub async fn send_and_wait(
    address: &str,
    event: IslandEvent,
    timeout_ms: u64,
) -> Result<Option<DecisionEnvelope>, BridgeError> {
    let stream = tokio::net::UnixStream::connect(address)
        .await
        .map_err(BridgeError::Transport)?;
    exchange_stream(stream, event, timeout_ms).await
}

#[cfg(windows)]
pub async fn send_and_wait(
    address: &str,
    event: IslandEvent,
    timeout_ms: u64,
) -> Result<Option<DecisionEnvelope>, BridgeError> {
    let stream = tokio::net::windows::named_pipe::ClientOptions::new()
        .open(address)
        .map_err(BridgeError::Transport)?;
    exchange_stream(stream, event, timeout_ms).await
}

#[cfg(not(any(unix, windows)))]
pub async fn send_and_wait(
    _address: &str,
    _event: IslandEvent,
    _timeout_ms: u64,
) -> Result<Option<DecisionEnvelope>, BridgeError> {
    Err(BridgeError::InvalidEvent("unsupported platform"))
}
