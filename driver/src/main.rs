//! junji — thin supervisor that runs a junji project's phases through a
//! coding agent (via acpx), verifying each on disk.
//!
//! Two subcommands:
//!   `run`    — drive the phases. Defaults to a ratatui TUI; `--headless`
//!              streams plain text instead (for CI / logging).
//!   `doctor` — preflight the environment (tools, git, working folder, gate,
//!              auth) before spending an agent turn; `--probe` confirms auth live.

mod config;
mod connector;
mod domain;
mod gate;
mod ledger;
mod preflight;
mod supervisor;
mod tui;
mod vcs;
mod worklog;

use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use config::RunConfig;
use connector::{AcpxConnector, AgentConnector, NativeAcpConnector, PermissionMode, ProgressEvent};
use preflight::Level;
use std::path::PathBuf;
use supervisor::{Outcome, Supervisor, SupervisorEvent};
use tokio::sync::mpsc::unbounded_channel;

#[derive(Parser, Debug)]
#[command(name = "junji", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Run a junji project's phases through a coding agent.
    Run(RunArgs),
    /// Check the environment is ready before running (tools, auth, files).
    Doctor(DoctorArgs),
}

/// Shared location of a junji project: which repo, which working folder, which agent.
#[derive(Args, Debug, Clone)]
struct Target {
    /// Junji working folder (e.g. .junji/myproject).
    #[arg(long)]
    working_folder: PathBuf,

    /// Git repo the agent works in (defaults to current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Agent for acpx to drive (claude | codex | cursor | gemini | …).
    #[arg(long, default_value = "claude")]
    agent: String,
}

#[derive(Args, Debug)]
struct RunArgs {
    #[command(flatten)]
    target: Target,

    /// Start in auto mode (run until a halt condition). In the TUI you can
    /// toggle this at runtime; headless, it means loop vs run one phase.
    #[arg(long)]
    auto: bool,

    /// Stream plain text instead of the TUI.
    #[arg(long)]
    headless: bool,

    /// How much the agent may do without a human (overridden by --policy-file).
    #[arg(long, value_enum, default_value_t = PermissionArg::ApproveAll)]
    permission: PermissionArg,

    /// A fine-grained acpx permission policy JSON file (overrides --permission).
    #[arg(long)]
    policy_file: Option<PathBuf>,

    /// Which connector drives the agent: the native ACP client (default) or `acpx`.
    #[arg(long, value_enum, default_value_t = ConnectorArg::Native)]
    connector: ConnectorArg,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum PermissionArg {
    /// Auto-approve everything (default — unattended autonomy).
    ApproveAll,
    /// Auto-approve reads; deny writes.
    ApproveReads,
    /// Deny everything (dry run).
    DenyAll,
}

/// Which connector implementation drives the agent.
#[derive(Clone, Copy, Debug, ValueEnum)]
enum ConnectorArg {
    /// Drive through the acpx headless ACP client (fallback; see ADR-0001).
    Acpx,
    /// Speak ACP directly via the agent-client-protocol crate (default; see ADR-0002).
    Native,
}

impl RunArgs {
    fn permission_mode(&self) -> PermissionMode {
        if let Some(f) = &self.policy_file {
            return PermissionMode::Policy(f.clone());
        }
        match self.permission {
            PermissionArg::ApproveAll => PermissionMode::ApproveAll,
            PermissionArg::ApproveReads => PermissionMode::ApproveReads,
            PermissionArg::DenyAll => PermissionMode::DenyAll,
        }
    }
}

#[derive(Args, Debug)]
struct DoctorArgs {
    #[command(flatten)]
    target: Target,

    /// Also do a live auth round-trip through acpx (costs a fraction of a cent).
    #[arg(long)]
    probe: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Run(a) => {
            let permission = a.permission_mode();
            let connector = build_connector(a.connector);
            let cfg = RunConfig {
                repo: a.target.repo,
                working_folder: a.target.working_folder,
                agent: a.target.agent,
                auto: a.auto,
                permission,
            };
            if a.headless {
                run_headless(cfg, connector).await
            } else {
                tui::run(cfg, connector).await
            }
        }
        Command::Doctor(a) => {
            let cfg = RunConfig {
                repo: a.target.repo,
                working_folder: a.target.working_folder,
                agent: a.target.agent,
                auto: false,
                // doctor's only agent call is --probe, which approves all.
                permission: PermissionMode::ApproveAll,
            };
            doctor(cfg, a.probe).await
        }
    }
}

/// Render the preflight checklist and exit non-zero if anything required failed.
async fn doctor(cfg: RunConfig, probe: bool) -> Result<()> {
    println!("junji doctor — {}\n", cfg.working_folder.display());

    let mut checks = preflight::structural(&cfg).await;
    checks.push(preflight::auth_hint(&cfg));
    if probe {
        println!("running live auth probe (a tiny acpx round-trip)…\n");
        checks.push(preflight::auth_probe(&cfg).await);
    }

    for c in &checks {
        let sym = match c.level {
            Level::Ok => "✓",
            Level::Warn => "⚠",
            Level::Fail => "✗",
        };
        println!("{sym} {:<14} {}", c.label, c.detail);
    }
    println!();

    if checks.iter().any(|c| c.level == Level::Fail) {
        eprintln!("✗ not ready — fix the ✗ items above");
        std::process::exit(1);
    }
    if checks.iter().any(|c| c.level == Level::Warn) {
        println!("⚠ ready with warnings");
    } else {
        println!("✓ ready");
    }
    if !probe {
        println!(
            "  auth is not verified end-to-end — run `doctor --probe` to confirm a real login"
        );
    }
    Ok(())
}

/// Build the connector the supervisor will drive, per `--connector`.
fn build_connector(which: ConnectorArg) -> Box<dyn AgentConnector> {
    match which {
        ConnectorArg::Acpx => Box::new(AcpxConnector::default()),
        ConnectorArg::Native => Box::new(NativeAcpConnector),
    }
}

async fn run_headless(cfg: RunConfig, connector: Box<dyn AgentConnector>) -> Result<()> {
    let sup = Supervisor::new(cfg, connector);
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
        SupervisorEvent::PhaseVerified {
            id,
            gate_passed,
            advanced,
            commit_made,
            ..
        } => println!(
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
