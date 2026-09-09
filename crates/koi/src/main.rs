//! koi — product CLI for project setup.
//!
//!   `setup`  — scaffold the durable project home `.koi/` (once per repo)
//!   `init`   — config wizard: write `.koi/run/config.yml` (+ CONTEXT stub) for `/junji begin`
//!   `doctor` — preflight the environment before spending an agent turn
//!
//! The fail-fast phase runner is the separate `yokai` binary.

mod init;
mod setup;
mod wizard;

use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use tori::PermissionMode;
use yokai::config::{
    self, PermissionChoice, RunConfig, SandboxBackend, DEFAULT_PROJECT_HOME, DEFAULT_WORKING_FOLDER,
};
use yokai::preflight::{self, Level};

#[derive(Parser, Debug)]
#[command(
    name = "koi",
    version,
    about = "Set up and check a koi / junji project"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Scaffold the durable project home .koi/ — sensors/, sandbox.yml, Dockerfile —
    /// once per repo. Does not start a run.
    Setup(SetupArgs),
    /// Config wizard: write .koi/run/config.yml (+ a CONTEXT stub) for `/junji begin`.
    Init(InitArgs),
    /// Check the environment is ready before running (tools, auth, files, config).
    Doctor(DoctorArgs),
}

#[derive(Args, Debug)]
struct SetupArgs {
    /// Project home to scaffold (default: .koi).
    #[arg(long, default_value = DEFAULT_PROJECT_HOME)]
    project_home: PathBuf,

    /// Repo the project lives in (for the .gitignore block and image-tag suggestion).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Skip the wizard; write the resolved values silently (CI / scripting). No TTY
    /// implies this automatically, so an unattended `setup` never hangs.
    #[arg(long)]
    yes: bool,

    /// Pre-set whether yokai runs inside a sandbox VM instead of asking.
    #[arg(long, value_enum)]
    sandbox: Option<SandboxToggle>,
    /// Pre-set the sandbox backend instead of asking.
    #[arg(long, value_enum)]
    backend: Option<BackendArg>,
    /// Pre-set the sandbox OCI image tag instead of asking.
    #[arg(long)]
    image: Option<String>,
    /// Agent(s) the Dockerfile scaffold targets (claude | cursor | opencode | codex).
    /// Repeatable for a multi-agent union bake (ADR-0038). Omit to read
    /// `.koi/run/config.yml` default + roles (else claude). Not written anywhere.
    #[arg(long)]
    agent: Vec<String>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum SandboxToggle {
    On,
    Off,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum BackendArg {
    Docker,
    Apple,
}

impl From<BackendArg> for SandboxBackend {
    fn from(b: BackendArg) -> Self {
        match b {
            BackendArg::Docker => SandboxBackend::Docker,
            BackendArg::Apple => SandboxBackend::Apple,
        }
    }
}

#[derive(Args, Debug)]
struct InitArgs {
    /// Working folder to create (default: .koi/run).
    #[arg(long, default_value = DEFAULT_WORKING_FOLDER)]
    working_folder: PathBuf,

    /// Repo the project lives in (for the git-repo hint).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Skip the wizard; write the resolved values silently (CI / scripting). No TTY
    /// implies this automatically, so an unattended `init` never hangs.
    #[arg(long)]
    yes: bool,

    /// Pre-set the agent (claude | cursor | opencode | codex) instead of asking.
    #[arg(long)]
    agent: Option<String>,
    /// Pre-set the model (opaque id) instead of asking.
    #[arg(long)]
    model: Option<String>,
    /// Pre-set the effort/reasoning level (opaque) instead of asking.
    #[arg(long)]
    effort: Option<String>,
    /// Pre-set the permission posture instead of asking.
    #[arg(long, value_enum)]
    permission: Option<PermissionArg>,
    /// Pre-set Build max iterations (`None` / omitted = unlimited).
    #[arg(long)]
    max_iters: Option<u32>,
}

#[derive(Args, Debug)]
struct DoctorArgs {
    /// Working folder (default: .koi/run).
    #[arg(long, default_value = DEFAULT_WORKING_FOLDER)]
    working_folder: PathBuf,

    /// Git repo the agent works in (defaults to current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Agent to drive (claude | cursor | opencode | codex). Omit to use config.yml (else claude).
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

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Setup(a) => {
            let opts = setup::SetupOptions {
                project_home: a.project_home,
                repo: a.repo,
                yes: a.yes,
                sandbox: a.sandbox.map(|s| matches!(s, SandboxToggle::On)),
                backend: a.backend.map(Into::into),
                image: a.image,
                agents: a.agent,
            };
            setup::run(opts).await
        }
        Command::Init(a) => {
            let opts = init::InitOptions {
                working_folder: a.working_folder,
                repo: a.repo,
                yes: a.yes,
                agent: a.agent,
                model: a.model,
                effort: a.effort,
                permission: a.permission.map(Into::into),
                max_iters: a.max_iters,
            };
            init::run(opts).await
        }
        Command::Doctor(a) => {
            let cfg = config::resolve(config::Overrides {
                token_savings: false,
                repo: a.repo,
                working_folder: a.working_folder,
                agent: a.agent,
                model: None,
                effort: None,
                permission: Some(PermissionMode::ApproveAll),
                max_iters: None,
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
    println!("koi doctor — {}\n", cfg.working_folder.display());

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
            "  auth is not verified end-to-end — run `koi doctor --probe` to confirm a real login"
        );
        if cfg.sandbox.enabled {
            println!(
                "  sandbox in-VM checks are not probed — `koi doctor --probe` verifies the sandbox image includes the agent"
            );
        }
    }
    Ok(())
}
