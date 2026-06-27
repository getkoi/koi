//! junji — thin supervisor that runs a junji project's phases through a
//! coding agent (over ACP), verifying each on disk.
//!
//! Three subcommands:
//!   `init`   — scaffold a bare working folder (`.junji/` + a `CONTEXT.md` stub)
//!              for the `begin` skill to fill. Creates nothing else.
//!   `run`    — drive the phases. Defaults to a ratatui TUI; `--headless`
//!              streams plain text instead (for CI / logging).
//!   `doctor` — preflight the environment (tools, git, working folder, gate,
//!              auth) before spending an agent turn; `--probe` confirms auth live.

mod anubis_flow;
mod config;
mod domain;
mod gate;
mod init;
mod ledger;
mod preflight;
mod supervisor;
mod tui;
mod vcs;
mod worklog;

use acp_connector::{AgentConnector, NativeAcpConnector, PermissionMode, ProgressEvent};
use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use config::{AnubisConfig, RunConfig};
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
    /// Scaffold a bare working folder (.junji/) for the `begin` skill to fill.
    Init(InitArgs),
    /// Run a junji project's phases through a coding agent.
    Run(RunArgs),
    /// Check the environment is ready before running (tools, auth, files).
    Doctor(DoctorArgs),
}

#[derive(Args, Debug)]
struct InitArgs {
    /// Junji working folder to create (default: .junji).
    #[arg(long, default_value = ".junji")]
    working_folder: PathBuf,
}

/// Shared location of a junji project: which repo, which working folder, which agent.
#[derive(Args, Debug, Clone)]
struct Target {
    /// Junji working folder (default: .junji).
    #[arg(long, default_value = ".junji")]
    working_folder: PathBuf,

    /// Git repo the agent works in (defaults to current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Agent to drive (claude | cursor).
    #[arg(long, default_value = "claude")]
    agent: String,
}

#[derive(Args, Debug)]
struct RunArgs {
    #[command(flatten)]
    target: Target,

    /// Model the agent should run (opaque id, e.g. `opus`); omit for the agent's default.
    #[arg(long)]
    model: Option<String>,

    /// Proceed through 🔒 gated phases instead of halting at each one — the
    /// human go-ahead for an unattended run, given once up front.
    #[arg(long)]
    allow_gated: bool,

    /// Run exactly one phase, then exit (instead of looping until a halt).
    #[arg(long)]
    once: bool,

    /// Stream plain text instead of the TUI.
    #[arg(long)]
    headless: bool,

    /// How much the agent may do without a human.
    #[arg(long, value_enum, default_value_t = PermissionArg::ApproveAll)]
    permission: PermissionArg,

    /// Use the opt-in 3-act flow per phase: Plan (agent) → Build (anubis
    /// self-correction loop) → Seal (agent). Off by default.
    #[arg(long)]
    anubis: bool,

    /// Max anubis correction iterations for the Build act (only with --anubis).
    #[arg(long, default_value_t = 3)]
    anubis_max_iters: u32,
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

impl RunArgs {
    fn permission_mode(&self) -> PermissionMode {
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

    /// Also do a live auth round-trip through the agent (costs a fraction of a cent).
    #[arg(long)]
    probe: bool,
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Init(a) => init::run(&a.working_folder).await,
        Command::Run(a) => {
            let permission = a.permission_mode();
            let connector: Box<dyn AgentConnector> = Box::new(NativeAcpConnector);
            let cfg = RunConfig {
                repo: a.target.repo,
                working_folder: a.target.working_folder,
                agent: a.target.agent,
                model: a.model,
                allow_gated: a.allow_gated,
                run_once: a.once,
                permission,
                anubis: a.anubis.then_some(AnubisConfig {
                    max_iters: a.anubis_max_iters,
                }),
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
                model: None,
                allow_gated: false,
                run_once: false,
                // doctor's only agent call is --probe, which approves all.
                permission: PermissionMode::ApproveAll,
                anubis: None,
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
        println!("running live auth probe (a tiny agent round-trip)…\n");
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
            ProgressEvent::Model(m) => println!("  ⊙ model: {m}"),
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
    }
}
