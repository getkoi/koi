//! mugen — product CLI for project setup.
//!
//!   `init`   — config wizard: write `.mugen/run/config.yml` (+ CONTEXT stub) for `/junji begin`
//!   `doctor` — preflight the environment before spending an agent turn
//!
//! The fail-fast phase runner is the separate `yokai` binary.

mod init;

use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use tori::PermissionMode;
use yokai::config::{self, Flow, PermissionChoice, RunConfig, DEFAULT_WORKING_FOLDER};
use yokai::preflight::{self, Level};

#[derive(Parser, Debug)]
#[command(
    name = "mugen",
    version,
    about = "Set up and check a mugen / junji project"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Config wizard: write .mugen/run/config.yml (+ a CONTEXT stub) for `/junji begin`.
    Init(InitArgs),
    /// Check the environment is ready before running (tools, auth, files, config).
    Doctor(DoctorArgs),
}

#[derive(Args, Debug)]
struct InitArgs {
    /// Working folder to create (default: .mugen/run).
    #[arg(long, default_value = DEFAULT_WORKING_FOLDER)]
    working_folder: PathBuf,

    /// Repo the project lives in (for the git-repo hint).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Skip the wizard; write the resolved values silently (CI / scripting). No TTY
    /// implies this automatically, so an unattended `init` never hangs.
    #[arg(long)]
    yes: bool,

    /// Pre-set the agent (claude | cursor | opencode) instead of asking.
    #[arg(long)]
    agent: Option<String>,
    /// Pre-set the model (opaque id) instead of asking.
    #[arg(long)]
    model: Option<String>,
    /// Pre-set the effort/reasoning level (opaque) instead of asking.
    #[arg(long)]
    effort: Option<String>,
    /// Pre-set the flow instead of asking.
    #[arg(long, value_enum)]
    flow: Option<FlowArg>,
    /// Pre-set the permission posture instead of asking.
    #[arg(long, value_enum)]
    permission: Option<PermissionArg>,
    /// Pre-set tengu's max iterations (only when flow is tengu).
    #[arg(long)]
    tengu_max_iters: Option<u32>,
}

#[derive(Args, Debug)]
struct DoctorArgs {
    /// Working folder (default: .mugen/run).
    #[arg(long, default_value = DEFAULT_WORKING_FOLDER)]
    working_folder: PathBuf,

    /// Git repo the agent works in (defaults to current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Agent to drive (claude | cursor | opencode). Omit to use config.yml (else claude).
    #[arg(long)]
    agent: Option<String>,

    /// Also do a live auth round-trip through the agent (costs a fraction of a cent).
    #[arg(long)]
    probe: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum PermissionArg {
    ApproveAll,
    ApproveReads,
    DenyAll,
}

impl From<PermissionArg> for PermissionChoice {
    fn from(p: PermissionArg) -> Self {
        match p {
            PermissionArg::ApproveAll => PermissionChoice::ApproveAll,
            PermissionArg::ApproveReads => PermissionChoice::ApproveReads,
            PermissionArg::DenyAll => PermissionChoice::DenyAll,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum FlowArg {
    Oni,
    Tengu,
}

impl From<FlowArg> for Flow {
    fn from(f: FlowArg) -> Self {
        match f {
            FlowArg::Oni => Flow::Oni,
            FlowArg::Tengu => Flow::Tengu,
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Init(a) => {
            let opts = init::InitOptions {
                working_folder: a.working_folder,
                repo: a.repo,
                yes: a.yes,
                agent: a.agent,
                model: a.model,
                effort: a.effort,
                flow: a.flow.map(Into::into),
                permission: a.permission.map(Into::into),
                tengu_max_iters: a.tengu_max_iters,
            };
            init::run(opts).await
        }
        Command::Doctor(a) => {
            let cfg = config::resolve(config::Overrides {
                repo: a.repo,
                working_folder: a.working_folder,
                agent: a.agent,
                model: None,
                effort: None,
                flow: None,
                permission: Some(PermissionMode::ApproveAll),
                tengu_max_iters: None,
                allow_gated: true,
                run_once: false,
                max_cost: None,
                max_tokens: None,
                theme: None,
            })?;
            doctor(cfg, a.probe).await
        }
    }
}

async fn doctor(cfg: RunConfig, probe: bool) -> Result<()> {
    println!("mugen doctor — {}\n", cfg.working_folder.display());

    let mut checks = preflight::structural(&cfg).await;
    checks.push(preflight::auth_hint(&cfg));
    if probe {
        println!("running live auth probe (a tiny agent round-trip)…\n");
        checks.push(preflight::auth_probe(&cfg).await);
        let sandbox_checks = preflight::sandbox_probe(&cfg).await;
        if !sandbox_checks.is_empty() {
            println!("probing sandbox…\n");
            checks.extend(sandbox_checks);
        }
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
            "  auth is not verified end-to-end — run `mugen doctor --probe` to confirm a real login"
        );
        if cfg.sandbox.enabled {
            println!(
                "  sandbox in-VM checks are not probed — `mugen doctor --probe` verifies the sandbox image includes the agent"
            );
        }
    }
    Ok(())
}
