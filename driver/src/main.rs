//! paced-driver — thin supervisor that runs a paced project's phases through a
//! coding agent (via acpx), verifying each on disk. Defaults to a ratatui TUI;
//! `--headless` streams plain text instead (for CI / logging).

mod config;
mod connector;
mod domain;
mod gate;
mod ledger;
mod supervisor;
mod tui;
mod vcs;
mod worklog;

use anyhow::Result;
use clap::Parser;
use config::RunConfig;
use connector::{AcpxConnector, ProgressEvent};
use std::path::PathBuf;
use supervisor::{Outcome, Supervisor, SupervisorEvent};
use tokio::sync::mpsc::unbounded_channel;

/// Run a paced project's phases through a coding agent.
#[derive(Parser, Debug)]
#[command(name = "paced-driver", version, about)]
struct Cli {
    /// Paced working folder (e.g. specs/myproject).
    #[arg(long)]
    working_folder: PathBuf,

    /// Git repo the agent works in (defaults to current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Agent for acpx to drive (claude | codex | cursor | gemini | …).
    #[arg(long, default_value = "claude")]
    agent: String,

    /// Start in auto mode (run until a halt condition). In the TUI you can
    /// toggle this at runtime; headless, it means loop vs run one phase.
    #[arg(long)]
    auto: bool,

    /// Stream plain text instead of the TUI.
    #[arg(long)]
    headless: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = RunConfig {
        repo: cli.repo,
        working_folder: cli.working_folder,
        agent: cli.agent,
        auto: cli.auto,
    };

    if cli.headless {
        run_headless(cfg).await
    } else {
        tui::run(cfg).await
    }
}

async fn run_headless(cfg: RunConfig) -> Result<()> {
    let sup = Supervisor::new(cfg, AcpxConnector::default());
    let (tx, mut rx) = unbounded_channel::<SupervisorEvent>();

    let printer = tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            print_event(ev);
        }
    });

    let outcome = sup.run(tx).await?;
    let _ = printer.await;

    match outcome {
        Outcome::Complete => println!("\n✓ complete — no pending phases"),
        Outcome::Advanced(id) => println!("\n✓ advanced phase {id}"),
        Outcome::Halt(reason) => {
            eprintln!("\n⚠ halt — {reason}");
            std::process::exit(2);
        }
    }
    Ok(())
}

fn print_event(ev: SupervisorEvent) {
    match ev {
        SupervisorEvent::Log(m) => println!("· {m}"),
        SupervisorEvent::PhaseStarted { id, title } => println!("\n▶ {id} — {title}"),
        SupervisorEvent::Progress(p) => match p {
            ProgressEvent::AgentText(t) => print!("{t}"),
            ProgressEvent::ToolCall { name, .. } => println!("  ⚙ {name}"),
            ProgressEvent::FileEdit { path } => println!("  ✎ {path}"),
            ProgressEvent::Notice(n) => println!("  … {n}"),
            ProgressEvent::Raw(r) => println!("  ? {r}"),
        },
        SupervisorEvent::PhaseVerified { id, gate_passed, advanced, commit_made, .. } => println!(
            "✔ {id} verified — advanced={advanced} commit={commit_made} gate={}",
            if gate_passed { "green" } else { "red" }
        ),
        SupervisorEvent::Halted(r) => eprintln!("⚠ {r}"),
        SupervisorEvent::Completed => println!("✓ all phases done"),
        // Interactive-only lifecycle events; irrelevant headless.
        SupervisorEvent::ModeChanged { .. }
        | SupervisorEvent::AwaitingAdvance
        | SupervisorEvent::AwaitingGated { .. } => {}
    }
}
