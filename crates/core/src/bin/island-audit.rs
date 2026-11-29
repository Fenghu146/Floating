use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use floating_core::audit::{default_dir, parse_day_ms, retention_days_from_env, AuditLog};

#[derive(Parser)]
#[command(name = "island-audit")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Export audit records as JSONL, oldest first.
    Export {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long, help = "Inclusive UTC day, YYYY-MM-DD")]
        since: Option<String>,
        #[arg(long, help = "Inclusive UTC day, YYYY-MM-DD")]
        until: Option<String>,
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Delete day files outside the retention window.
    Prune {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long)]
        retention_days: Option<u32>,
    },
}

fn main() {
    let args = Args::parse();
    let result = match args.command {
        Command::Export { dir, since, until, out } => {
            let since_ms = since.as_deref().map(parse_day_ms).transpose();
            let until_ms = until.as_deref().map(parse_day_ms).transpose();
            let (since_ms, until_ms) = match (since_ms, until_ms) {
                (Ok(since), Ok(until)) => (since, until),
                (Err(error), _) | (_, Err(error)) => {
                    eprintln!("island-audit: {error}");
                    std::process::exit(2);
                }
            };
            let dir = dir.unwrap_or_else(default_dir);
            let log = AuditLog::with_retention_days(dir.clone(), retention_days_from_env());
            match log.export(since_ms, until_ms) {
                Ok(records) => {
                    let write_result = match out {
                        Some(path) => {
                            let file = File::create(&path).and_then(|file| Ok(BufWriter::new(file)));
                            match file {
                                Ok(mut writer) => write_all(&mut writer, &records, &path.to_string_lossy()),
                                Err(error) => Err(error),
                            }
                        }
                        None => write_all(&mut io::stdout().lock(), &records, "stdout"),
                    };
                    match write_result {
                        Ok(()) => {
                            eprintln!("EXPORTED n={} dir={} retention_days={}", records.len(), dir.display(), log.retention_days());
                            Ok(())
                        }
                        Err(error) => Err(error),
                    }
                }
                Err(error) => Err(error),
            }
        }
        Command::Prune { dir, retention_days } => {
            let dir = dir.unwrap_or_else(default_dir);
            let days = retention_days.unwrap_or_else(retention_days_from_env);
            let log = AuditLog::with_retention_days(dir.clone(), days);
            log.prune(floating_core::server::now_millis()).map(|removed| {
                eprintln!("PRUNED n={removed} dir={} retention_days={days}", dir.display());
            })
        }
    };
    if let Err(error) = result {
        eprintln!("island-audit: {error}");
        std::process::exit(1);
    }
}

fn write_all<W: Write>(writer: &mut W, records: &[floating_core::audit::AuditRecord], target: &str) -> io::Result<()> {
    for record in records {
        let mut line = serde_json::to_string(record)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        line.push('\n');
        writer.write_all(line.as_bytes())?;
    }
    writer.flush()?;
    let _ = target;
    Ok(())
}
