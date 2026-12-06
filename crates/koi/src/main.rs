//! `koi`: install, update and check koi, and read or advance a junji JSON board.
//!
//! `koi setup` installs the junji skill (and optionally the yokai helper skill and the yokai
//! driver) at this binary's version; `koi update` moves koi and yokai to a newer release and
//! re-syncs the skills; `koi doctor` reports what is installed; `koi board` is the board tool the
//! junji skill and yokai's turn prompts call (framework ADR-0015); `koi agents` installs ACP
//! agents from the public ACP registry, explicitly and checksum-verified (driver ADR-0073).

mod agents;
mod board;
mod doctor;
mod setup;
mod skills;
mod ui;
mod update;
mod yokai;

use clap::{Parser, Subcommand};
use std::io::IsTerminal;
use std::path::PathBuf;
use std::process::ExitCode;

/// This binary's version; skills and yokai are installed at exactly this version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Parser, Debug)]
#[command(
    name = "koi",
    version,
    about = "Install, update and check koi (the junji skill and the yokai driver), and drive a junji board",
    arg_required_else_help = true
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Install the junji skill for your coding agents, and optionally yokai.
    Setup(setup::Args),
    /// Update koi and yokai to the newest release, then re-sync installed skills.
    Update(update::Args),
    /// Report versions, installed skills per agent, PATH issues and yokai's project checks.
    Doctor,
    /// Inspect a JSON board or move its selected phase one step.
    Board(board::Args),
    /// List, install, update and remove ACP agents from the ACP registry.
    Agents(agents::Args),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if !matches!(cli.command, Command::Board(_)) && !matches!(cli.command, Command::Update(_)) {
        show_release_notice();
    }
    let result = match cli.command {
        Command::Board(args) => return board::run(&args),
        Command::Setup(args) => setup::run(&args),
        Command::Update(args) => update::run(&args),
        Command::Doctor => doctor::run(),
        Command::Agents(args) => agents::run(&args),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// "koi X available — run `koi update`", at most daily, only for a person at a terminal.
fn show_release_notice() {
    if koi_shared::notify::allowed(std::io::stderr().is_terminal()) {
        if let Some(line) = koi_shared::notify::notice(VERSION) {
            eprintln!("{line}");
        }
    }
}

/// The user's home, required by setup and doctor.
pub fn homes() -> anyhow::Result<koi_shared::agents::Homes> {
    koi_shared::agents::Homes::from_env().ok_or_else(|| anyhow::anyhow!("HOME is not set"))
}

/// The directory holding this executable, where the installer also puts yokai.
pub fn exe_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok())
        .and_then(|p| p.parent().map(PathBuf::from))
}

/// Whether NO_COLOR asks for plain output.
pub fn no_color() -> bool {
    std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty())
}
