use clap::Parser;
use floating_core::server::{now_millis, CoreServer};

#[derive(Parser)]
#[command(name = "island-core")]
struct Args {
    /// Override the local socket address (also accepts FLOATING_SOCKET).
    #[arg(long)]
    socket: Option<String>,
    /// Test-only: immediately approve blocking fake-* sessions.
    #[arg(long)]
    auto_approve_fake: bool,
}

#[tokio::main]
async fn main() {
    let args = Args::parse();
    if let Some(socket) = args.socket {
        std::env::set_var("FLOATING_SOCKET", socket);
    }
    let server = CoreServer::new(now_millis()).auto_approve_fake(args.auto_approve_fake);
    if let Err(error) = server.run().await {
        eprintln!("island-core: {error}");
        std::process::exit(1);
    }
}
