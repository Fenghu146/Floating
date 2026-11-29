use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use clap::Parser;
use floating_bridge::send_and_wait;
use floating_protocol::{IslandEvent, SourceKind};
use floating_protocol::transport::socket_address;

#[derive(Parser)]
#[command(name = "island-bridge")]
struct Args {
    /// Source identifier; must match the event's source.kind.
    #[arg(long)]
    source: String,
    /// Event JSON file. Reads stdin when omitted.
    #[arg(long)]
    event: Option<PathBuf>,
    /// Hard timeout in milliseconds. The earlier of this and event.deadline wins.
    #[arg(long, default_value_t = 90_000)]
    timeout_ms: u64,
    /// Override the Core socket address.
    #[arg(long)]
    socket: Option<String>,
    /// Print measured round-trip microseconds to stderr.
    #[arg(long)]
    timing: bool,
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = Args::parse();
    let source = match parse_source(&args.source) {
        Some(source) => source,
        None => {
            eprintln!("island-bridge: unknown source {}", args.source);
            return ExitCode::from(2);
        }
    };
    let raw = match &args.event {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(error) => {
                eprintln!("island-bridge: cannot read event: {error}");
                return ExitCode::from(2);
            }
        },
        None => {
            let mut raw = String::new();
            if let Err(error) = std::io::stdin().read_to_string(&mut raw) {
                eprintln!("island-bridge: cannot read stdin: {error}");
                return ExitCode::from(2);
            }
            raw
        }
    };
    let event: IslandEvent = match serde_json::from_str(raw.trim()) {
        Ok(event) => event,
        Err(error) => {
            eprintln!("island-bridge: invalid event JSON: {error}");
            return ExitCode::from(2);
        }
    };
    if event.source.kind != source {
        eprintln!("island-bridge: --source does not match event.source.kind");
        return ExitCode::from(2);
    }

    let address = args.socket.unwrap_or_else(socket_address);
    let started = Instant::now();
    let sent_us = floating_bridge::now_us();
    let result = send_and_wait(&address, event, args.timeout_ms).await;
    let elapsed_us = started.elapsed().as_micros();
    if args.timing {
        eprintln!("elapsed_us={elapsed_us}");
        eprintln!("sent_us={sent_us}");
    }
    match result {
        Ok(Some(decision)) => {
            match serde_json::to_string(&decision) {
                Ok(json) => println!("{json}"),
                Err(_) => return ExitCode::from(2),
            }
            ExitCode::SUCCESS
        }
        Ok(None) => {
            eprintln!("FALLBACK: no decision; source must use its native prompt");
            ExitCode::from(2)
        }
        Err(error) => {
            eprintln!("FALLBACK: {error}; source must use its native prompt");
            ExitCode::from(2)
        }
    }
}

fn parse_source(value: &str) -> Option<SourceKind> {
    match value {
        "amp" => Some(SourceKind::Amp),
        "pi" => Some(SourceKind::Pi),
        "browser" => Some(SourceKind::Browser),
        "other" => Some(SourceKind::Other),
        _ => None,
    }
}
