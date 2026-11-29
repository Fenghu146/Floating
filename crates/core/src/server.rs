use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use floating_protocol::{
    DecisionEnvelope, DecisionOutcome, IslandEvent, IslandSnapshot, PROTOCOL_VERSION,
};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::sync::{broadcast, mpsc, oneshot, Mutex};

use crate::audit::{self, AuditLog, AuditRecord};
use crate::{CoreState, DecisionRequest, UiCommand};

pub fn now_millis() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64
}

pub fn now_us() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_micros() as i64
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ServerCommand {
    Ui(UiCommand),
    Decide(DecisionRequest),
}

#[derive(Clone)]
struct Context {
    state: Arc<Mutex<CoreState>>,
    snapshots: broadcast::Sender<IslandSnapshot>,
    pending: Arc<Mutex<HashMap<String, oneshot::Sender<DecisionEnvelope>>>>,
    last_snapshot: Arc<Mutex<String>>,
    last_tick_us: Arc<Mutex<i64>>,
    auto_approve_fake: bool,
    audit: Arc<Mutex<AuditLog>>,
    capture_prompt: bool,
}

#[derive(Clone)]
pub struct ServerHandle {
    state: Arc<Mutex<CoreState>>,
    commands: mpsc::Sender<ServerCommand>,
    snapshots: broadcast::Sender<IslandSnapshot>,
}

impl ServerHandle {
    pub async fn snapshot(&self) -> IslandSnapshot {
        self.state.lock().await.snapshot()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<IslandSnapshot> {
        self.snapshots.subscribe()
    }

    pub async fn send(&self, command: ServerCommand) -> Result<(), String> {
        self.commands.send(command).await.map_err(|error| error.to_string())
    }
}

pub struct CoreServer {
    context: Context,
    commands: mpsc::Sender<ServerCommand>,
    command_rx: Option<mpsc::Receiver<ServerCommand>>,
}

impl CoreServer {
    pub fn new(now: i64) -> Self {
        let (snapshots, _) = broadcast::channel(32);
        let (commands, command_rx) = mpsc::channel(64);
        Self {
            context: Context {
                state: Arc::new(Mutex::new(CoreState::new(now))),
                snapshots,
                pending: Arc::new(Mutex::new(HashMap::new())),
                last_snapshot: Arc::new(Mutex::new(String::new())),
                last_tick_us: Arc::new(Mutex::new(now_us())),
                auto_approve_fake: false,
                audit: Arc::new(Mutex::new(AuditLog::from_env())),
                capture_prompt: audit::capture_prompt_from_env(),
            },
            commands,
            command_rx: Some(command_rx),
        }
    }

    /// Test-only helper for the fake CLI. Never enabled by the desktop shell.
    pub fn auto_approve_fake(mut self, enabled: bool) -> Self {
        self.context.auto_approve_fake = enabled;
        self
    }

    pub fn audit_log(mut self, log: AuditLog) -> Self {
        self.context.audit = Arc::new(Mutex::new(log));
        self
    }

    pub fn command_sender(&self) -> mpsc::Sender<ServerCommand> {
        self.commands.clone()
    }

    pub fn handle(&self) -> ServerHandle {
        ServerHandle {
            state: self.context.state.clone(),
            commands: self.commands.clone(),
            snapshots: self.context.snapshots.clone(),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<IslandSnapshot> {
        self.context.snapshots.subscribe()
    }

    pub async fn snapshot_now(&self) -> IslandSnapshot {
        self.context.state.lock().await.snapshot()
    }

    pub async fn run(mut self) -> io::Result<()> {
        let rx = self.command_rx.take().expect("CoreServer::run called twice");
        publish_if_changed(&self.context, true).await;

        let context = self.context.clone();
        tokio::spawn(command_loop(context, rx));
        let context = self.context.clone();
        tokio::spawn(tick_loop(context));

        #[cfg(unix)]
        {
            let path = floating_protocol::transport::socket_path();
            if path.exists() {
                let _ = std::fs::remove_file(&path);
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let listener = tokio::net::UnixListener::bind(&path)?;
            loop {
                let (stream, _) = listener.accept().await?;
                let context = self.context.clone();
                tokio::spawn(async move {
                    if let Err(error) = handle_connection(stream, context).await {
                        eprintln!("island-core: connection error: {error}");
                    }
                });
            }
        }

        #[cfg(windows)]
        {
            let address = floating_protocol::transport::socket_address();
            let mut server = tokio::net::windows::named_pipe::ServerOptions::new()
                .first_pipe_instance(true)
                .create(&address)?;
            loop {
                server.connect().await?;
                let connected = server;
                server = tokio::net::windows::named_pipe::ServerOptions::new().create(&address)?;
                let context = self.context.clone();
                tokio::spawn(async move {
                    if let Err(error) = handle_connection(connected, context).await {
                        eprintln!("island-core: connection error: {error}");
                    }
                });
            }
        }

        #[cfg(not(any(unix, windows)))]
        {
            Err(io::Error::new(io::ErrorKind::Unsupported, "no local socket transport"))
        }
    }
}

async fn command_loop(context: Context, mut rx: mpsc::Receiver<ServerCommand>) {
    while let Some(command) = rx.recv().await {
        match command {
            ServerCommand::Ui(ui) => {
                context.state.lock().await.apply(ui);
                publish_if_changed(&context, false).await;
            }
            ServerCommand::Decide(request) => {
                let (decision, event) = {
                    let mut state = context.state.lock().await;
                    let event = state.event_by_id(&request.event_id);
                    let decision = state.decide(&request.event_id, &request.action_id, request.confirmed_high_risk);
                    (decision, event)
                };
                match decision {
                    Ok(decision) => {
                        if let Some(event) = event {
                            let record = AuditRecord::from_decision(
                                &event,
                                &decision,
                                !context.auto_approve_fake,
                                context.capture_prompt,
                            );
                            let audit = context.audit.lock().await;
                            if let Err(error) = audit.append(&record) {
                                eprintln!("island-core: audit append failed: {error}");
                            }
                        }
                        let event_id = decision.event_id.clone();
                        if let Some(sender) = context.pending.lock().await.remove(&event_id) {
                            let _ = sender.send(decision);
                        }
                    }
                    Err(error) => eprintln!("island-core: rejected decision: {error:?}"),
                }
                publish_if_changed(&context, false).await;
            }
        }
    }
}

async fn tick_loop(context: Context) {
    let mut ticker = tokio::time::interval(Duration::from_millis(200));
    loop {
        ticker.tick().await;
        *context.last_tick_us.lock().await = now_us();
        context.state.lock().await.tick(now_millis());
        publish_if_changed(&context, false).await;
    }
}

async fn publish_if_changed(context: &Context, force: bool) {
    let snapshot = context.state.lock().await.snapshot();
    let encoded = serde_json::to_string(&snapshot).unwrap_or_default();
    let mut last = context.last_snapshot.lock().await;
    if force || *last != encoded {
        *last = encoded;
        let _ = context.snapshots.send(snapshot);
    }
}

async fn handle_connection<S>(stream: S, context: Context) -> io::Result<()>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let (reader, mut writer) = tokio::io::split(stream);
    let mut lines = BufReader::new(reader).lines();
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let received_us = now_us();
        let event: IslandEvent = match serde_json::from_str(&line) {
            Ok(event) => event,
            Err(error) => {
                eprintln!("island-core: invalid event envelope: {error}");
                write_decision(&mut writer, fallback(DecisionOutcome::Invalid, "", "parse_failed")).await?;
                continue;
            }
        };
        let event_id = event.id.clone();
        let session_id = event.source.session_id.clone();
        let source_ts = event.ts;
        let is_blocking = event.attention == floating_protocol::Attention::Blocking;
        let mut immediate: Option<DecisionEnvelope> = None;
        let mut receiver = None;

        {
            let mut state = context.state.lock().await;
            if let Err(error) = state.ingest(event.clone()) {
                immediate = Some(fallback(DecisionOutcome::Invalid, &event_id, &format!("{error:?}")));
            } else if context.auto_approve_fake
                && event.source.kind == floating_protocol::SourceKind::Other
                && session_id.starts_with("fake-")
                && is_blocking
            {
                let action = event
                    .actions
                    .as_ref()
                    .and_then(|actions| actions.iter().find(|a| a.reply.behavior == floating_protocol::ReplyBehavior::Allow))
                    .cloned();
                if let Some(action) = action {
                    immediate = state.decide(&event_id, &action.id, false).ok();
                }
            } else if is_blocking {
                let (sender, rx) = oneshot::channel();
                context.pending.lock().await.insert(event_id.clone(), sender);
                receiver = Some(rx);
            } else {
                immediate = Some(fallback(DecisionOutcome::NoDecision, &event_id, "not_an_approval"));
            }
        }
        let timing = std::env::var_os("FLOATING_TIMING_LOG").is_some();
        publish_if_changed(&context, timing).await;
        if timing {
            let published_us = now_us();
            let tick_age_us = received_us.saturating_sub(*context.last_tick_us.lock().await);
            eprintln!("core_received_us={received_us}");
            eprintln!("snapshot_published_us={published_us}");
            eprintln!("ingest_to_snapshot_us={}", published_us.saturating_sub(received_us));
            eprintln!("source_ts_to_snapshot_us={}", (now_millis() - source_ts).saturating_mul(1000));
            eprintln!("publish_trigger=ingest snapshot_push_interval_ms=200 last_tick_age_us={tick_age_us}");
        }

        let decision = if let Some(decision) = immediate {
            decision
        } else if let Some(rx) = receiver {
            let limit = event.deadline.unwrap_or_else(|| now_millis() + 90_000);
            let wait_ms = (limit - now_millis()).max(0) as u64;
            match tokio::time::timeout(Duration::from_millis(wait_ms), rx).await {
                Ok(Ok(decision)) => decision,
                Ok(Err(_)) | Err(_) => {
                    context.pending.lock().await.remove(&event_id);
                    fallback(DecisionOutcome::Timeout, &event_id, "no_decision_before_deadline")
                }
            }
        } else {
            fallback(DecisionOutcome::Unavailable, &event_id, "internal_error")
        };
        write_decision(&mut writer, decision).await?;
    }
    Ok(())
}

fn fallback(outcome: DecisionOutcome, event_id: &str, reason: &str) -> DecisionEnvelope {
    DecisionEnvelope {
        v: PROTOCOL_VERSION,
        event_id: event_id.to_string(),
        session_id: String::new(),
        outcome,
        action_id: None,
        reply: None,
        confirmed_high_risk: None,
        decided_at: now_millis(),
        reason: Some(reason.to_string()),
    }
}

async fn write_decision<W: AsyncWriteExt + Unpin>(writer: &mut W, decision: DecisionEnvelope) -> io::Result<()> {
    let mut line = serde_json::to_string(&decision).unwrap_or_default();
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;
    writer.flush().await
}
