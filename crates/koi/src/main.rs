//! `koi`: install, update and check koi, and read or advance a junji JSON board.
//!
//! `koi setup` installs the junji skill (and optionally the yokai helper skill and the yokai
//! driver) at this binary's version; `koi update` moves koi and yokai to a newer release and
//! re-syncs the skills; `koi doctor` reports what is installed; `koi board` is the board tool the
//! junji skill and yokai's turn prompts call (framework ADR-0015); `koi agents` installs ACP
//! agents from the public ACP registry, explicitly and checksum-verified (driver ADR-0073);
//! `koi try` builds koi and yokai from a git ref and runs them in place of the installed release
//! (framework ADR-0021);
//! `koi baku` reads the sessions the baku skill keeps in `.baku/` (framework ADR-0022).

mod agents;
mod baku;
mod board;
mod doctor;
mod panel;
mod progress;
mod setup;
mod skills;
mod status;
mod tryout;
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
    long_about = "Install, update and check koi (the junji skill and the yokai driver), and drive a junji board.\n\nWith no command, in a terminal, koi shows what is installed and what to do next."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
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
    /// For contributors: build koi and yokai from a branch and run them in place of the release.
    Try(tryout::Args),
    /// Read baku sessions: their threads, runs and pending decisions.
    Baku(baku::Args),
}

fn main() -> ExitCode {
    run_the_tryout();
    let cli = Cli::parse();
    let Some(command) = cli.command else {
        return bare();
    };
    if !matches!(
        command,
        Command::Board(_) | Command::Update(_) | Command::Baku(_)
    ) {
        show_release_notice();
    }
    let result = match command {
        Command::Board(args) => return board::run(&args),
        Command::Setup(args) => setup::run(&args),
        Command::Update(args) => update::run(&args),
        Command::Doctor => doctor::run(),
        Command::Agents(args) => agents::run(&args),
        Command::Try(args) => tryout::run(&args),
        Command::Baku(args) => baku::run(&args),
    };
    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("Error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

/// While a tryout is active, every command runs the tryout's koi (framework ADR-0021), except
/// `try`, which ends it, and `update`, which is about the installed release. `koi board` is run
/// by agents and yokai, so it gets no notice.
fn run_the_tryout() {
    let first = std::env::args_os().nth(1);
    let first = first.as_deref().and_then(|a| a.to_str());
    if matches!(first, Some("try" | "update")) {
        return;
    }
    let notice = first != Some("board") && std::io::stderr().is_terminal();
    koi_shared::tryout::redirect("koi", notice);
}

/// `koi` with no command: the status panel for a person at a terminal (framework ADR-0017);
/// otherwise the help and exit 2, as a missing command always did.
fn bare() -> ExitCode {
    use clap::CommandFactory;
    if !std::io::stdout().is_terminal() {
        eprintln!("{}", Cli::command().render_long_help());
        return ExitCode::from(2);
    }
    match status::run() {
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
