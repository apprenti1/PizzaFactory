#[path = "commands.rs"]
pub mod commands;
#[path = "parsers.rs"]
mod parsers;

use clap::{Args, Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use self::parsers::{parse_duration, parse_gossip_rate};

#[derive(Debug, Parser)]
#[command(
    name = env!("CARGO_PKG_NAME"),
    version = env!("CARGO_PKG_VERSION"),
    about = env!("CARGO_PKG_DESCRIPTION")
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    #[command(hide = true)]
    None,
    /// Start the node with the given options
    #[command(name = "start")]
    Start(StartArgs),
    /// Start the TUI (compatibility alias)
    #[command(name = "start-tui")]
    StartTui,
    /// Run a client command against a node
    #[command(name = "client")]
    Client(ClientArgs),
    /// List all capabilities of the node
    #[command(name = "list-capabilities")]
    ListCapabilities,
}

// ─── start ────────────────────────────────────────────────────────────────────

#[derive(Debug, Args)]
pub struct StartArgs {
    #[arg(long, default_value = "127.0.0.1:8000")]
    pub host: SocketAddr,
    #[arg(long, value_delimiter = ',', num_args = 1..)]
    pub capabilities: Vec<String>,
    #[arg(long, value_name = "FILE")]
    pub recipes_file: Option<PathBuf>,
    #[arg(long, value_name = "ADDR")]
    pub peer: Vec<SocketAddr>,
    #[arg(long, default_value = "2s", value_parser = parse_duration)]
    pub gossip_interval: Duration,
    #[arg(long, default_value = "1.0", value_parser = parse_gossip_rate)]
    pub gossip_rate: f64,
    #[arg(long, alias = "refresh_delay", default_value = "1s", value_parser = parse_duration)]
    pub refresh_delay: Duration,
    #[arg(long, alias = "refresh_timeout", default_value = "10s", value_parser = parse_duration)]
    pub refresh_timeout: Duration,
}

// ─── client ───────────────────────────────────────────────────────────────────

#[derive(Debug, Args)]
pub struct ClientArgs {
    #[arg(long, value_name = "ADDR")]
    pub peer: SocketAddr,
    #[command(subcommand)]
    pub action: ClientAction,
}

#[derive(Debug, Subcommand)]
pub enum ClientAction {
    ListRecipes,

    GetRecipe {
        name: String,
    },

    Order {
        recipe: String,
    },
}
