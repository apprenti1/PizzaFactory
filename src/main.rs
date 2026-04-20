#[path = "cli/cli.rs"]
mod cli;
#[path = "screen/screen.rs"]
mod screen;
#[path = "network/network.rs"]
mod network;
mod config;
mod core;

use clap::Parser;
use cli::{Cli, Command};

#[tokio::main]
async fn main() {
    let cli: Cli = Cli::parse();

    let result = match cli.command {
        None | Some(Command::None) => screen::run_tui(),
        Some(Command::Start(args)) => {
            cli::commands::run_start(args).await;
            Ok(())
        }
        Some(Command::StartTui) => screen::run_tui(),
        Some(Command::Client(args)) => {
            cli::commands::run_client(args).await;
            Ok(())
        }
        Some(Command::ListCapabilities) => {
            cli::commands::run_list_capabilities();
            Ok(())
        }
    };

    if let Err(e) = result {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}
