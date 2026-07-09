//! junji — thin supervisor that runs a junji project's phases through a coding
//! agent (over ACP), verifying each on disk.
//!
//! Three subcommands:
//!   `init`   — a config **wizard**: write the driver's per-project config
//!              (`.junji/config.yml`, and `anubis.yml` when the flow is anubis) plus
//!              a `CONTEXT.md` stub for the `begin` skill to fill (ADR-0007). Lays no
//!              skeleton — that's `/junji begin`.
//!   `run`    — drive the phases. Defaults to a ratatui TUI; `--headless` (or no TTY)
//!              streams plain text instead (for CI / logging).
//!   `doctor` — preflight the environment (tools, git, working folder, gate, config,
//!              auth) before spending an agent turn; `--probe` confirms auth live.
//!
//! Settings layer flag > `.junji/config.yml` > built-in default (`config::resolve`).
//! Per-run choices (`--once`, `--headless`, `--allow-gated`) are flags only.

mod anubis_flow;
mod config;
mod domain;
mod gate;
mod init;
mod ledger;
mod mascot;
mod preflight;
mod recovery;
mod sessions;
mod supervisor;
mod tui;
mod vcs;
mod worklog;

use acp_connector::{AgentConnector, NativeAcpConnector, PermissionMode, ProgressEvent};
use anyhow::Result;
use clap::{Args, Parser, Subcommand, ValueEnum};
use config::RunConfig;
use preflight::Level;
use std::io::IsTerminal;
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
    /// Config wizard: write .junji/config.yml (+ a CONTEXT stub) for `/junji begin`.
    Init(InitArgs),
    /// Run a junji project's phases through a coding agent.
    Run(RunArgs),
    /// Check the environment is ready before running (tools, auth, files, config).
    Doctor(DoctorArgs),
}

#[derive(Args, Debug)]
struct InitArgs {
    /// Junji working folder to create (default: .junji).
    #[arg(long, default_value = ".junji")]
    working_folder: PathBuf,

    /// Repo the project lives in (for the git-repo hint).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Skip the wizard; write the resolved values silently (CI / scripting). No TTY
    /// implies this automatically, so an unattended `init` never hangs.
    #[arg(long)]
    yes: bool,

    /// Pre-set the agent (claude | cursor) instead of asking.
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
    /// Pre-set anubis's max iterations (only when flow is anubis).
    #[arg(long)]
    anubis_max_iters: Option<u32>,
}

/// Where a junji project lives. `agent` is optional here so `config.yml` can supply
/// it; `config::resolve` applies the `claude` default last.
#[derive(Args, Debug, Clone)]
struct Target {
    /// Junji working folder (default: .junji).
    #[arg(long, default_value = ".junji")]
    working_folder: PathBuf,

    /// Git repo the agent works in (defaults to current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Agent to drive (claude | cursor). Omit to use config.yml (else claude).
    #[arg(long)]
    agent: Option<String>,
}

#[derive(Args, Debug)]
struct RunArgs {
    #[command(flatten)]
    target: Target,

    /// Model the agent should run (opaque id, e.g. `opus`). Overrides config.yml.
    #[arg(long)]
    model: Option<String>,

    /// Effort/reasoning level (opaque, e.g. `high`). Overrides config.yml.
    #[arg(long)]
    effort: Option<String>,

    /// Per-phase flow (single-turn | anubis). Overrides config.yml; the no-config
    /// fallback is single-turn.
    #[arg(long, value_enum)]
    flow: Option<FlowArg>,

    /// Proceed through 🔒 gated phases instead of halting at each one — the human
    /// go-ahead for an unattended run, given once up front. Launch flag, never config.
    #[arg(long)]
    allow_gated: bool,

    /// Run exactly one phase, then exit (instead of looping until a halt).
    #[arg(long)]
    once: bool,

    /// Run-wide cost ceiling in US dollars: halt before a phase's turn once the
    /// run has spent this much (summed from the ledger, agent-reported). Omit for
    /// unbounded. The preferred meter; pairs with --max-tokens as the fallback.
    #[arg(long)]
    max_cost: Option<f64>,

    /// Run-wide token ceiling: halt before a phase's turn once the run has spent
    /// this many tokens (summed from the ledger). Omit for unbounded. The fallback
    /// meter when the agent doesn't report cost.
    #[arg(long)]
    max_tokens: Option<u64>,

    /// Stream plain text instead of the TUI (also implied when stdout isn't a TTY).
    #[arg(long)]
    headless: bool,

    /// How much the agent may do without a human. Overrides config.yml.
    #[arg(long, value_enum)]
    permission: Option<PermissionArg>,

    /// Max anubis correction iterations (only when the flow is anubis). Overrides
    /// anubis.yml.
    #[arg(long)]
    anubis_max_iters: Option<u32>,

    /// Cockpit hour: ember (night) or iris (day). Overrides `JUNJI_THEME` and
    /// terminal auto-detect (ADR-0011).
    #[arg(long, value_enum, env = "JUNJI_THEME")]
    theme: Option<ThemeArg>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ThemeArg {
    Ember,
    Iris,
}

impl From<ThemeArg> for config::ThemeHour {
    fn from(t: ThemeArg) -> Self {
        match t {
            ThemeArg::Ember => config::ThemeHour::Ember,
            ThemeArg::Iris => config::ThemeHour::Iris,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum PermissionArg {
    /// Auto-approve everything (unattended autonomy).
    ApproveAll,
    /// Auto-approve reads; deny writes.
    ApproveReads,
    /// Deny everything (dry run).
    DenyAll,
}

impl From<PermissionArg> for PermissionMode {
    fn from(p: PermissionArg) -> Self {
        match p {
            PermissionArg::ApproveAll => PermissionMode::ApproveAll,
            PermissionArg::ApproveReads => PermissionMode::ApproveReads,
            PermissionArg::DenyAll => PermissionMode::DenyAll,
        }
    }
}

impl From<PermissionArg> for config::PermissionChoice {
    fn from(p: PermissionArg) -> Self {
        match p {
            PermissionArg::ApproveAll => config::PermissionChoice::ApproveAll,
            PermissionArg::ApproveReads => config::PermissionChoice::ApproveReads,
            PermissionArg::DenyAll => config::PermissionChoice::DenyAll,
        }
    }
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum FlowArg {
    SingleTurn,
    Anubis,
}

impl From<FlowArg> for config::Flow {
    fn from(f: FlowArg) -> Self {
        match f {
            FlowArg::SingleTurn => config::Flow::SingleTurn,
            FlowArg::Anubis => config::Flow::Anubis,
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
                anubis_max_iters: a.anubis_max_iters,
            };
            init::run(opts).await
        }
        Command::Run(a) => {
            let headless = a.headless || !std::io::stdout().is_terminal();
            let cfg = config::resolve(config::Overrides {
                repo: a.target.repo,
                working_folder: a.target.working_folder,
                agent: a.target.agent,
                model: a.model,
                effort: a.effort,
                flow: a.flow.map(Into::into),
                permission: a.permission.map(Into::into),
                anubis_max_iters: a.anubis_max_iters,
                allow_gated: a.allow_gated,
                run_once: a.once,
                max_cost: a.max_cost,
                max_tokens: a.max_tokens,
                theme: a.theme.map(Into::into),
            })?;
            let connector: Box<dyn AgentConnector> = Box::new(NativeAcpConnector);
            if headless {
                run_headless(cfg, connector).await
            } else {
                tui::run(cfg, connector).await
            }
        }
        Command::Doctor(a) => {
            // doctor reads agent/flow from config.yml; its only agent call is
            // --probe, which approves all regardless of the configured permission.
            let cfg = config::resolve(config::Overrides {
                repo: a.target.repo,
                working_folder: a.target.working_folder,
                agent: a.target.agent,
                model: None,
                effort: None,
                flow: None,
                permission: Some(PermissionMode::ApproveAll),
                anubis_max_iters: None,
                allow_gated: false,
                run_once: false,
                max_cost: None,
                max_tokens: None,
                theme: None,
            })?;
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
        SupervisorEvent::ActStarted { act } => println!("\n── {} ──", act.label()),
        SupervisorEvent::IterationStarted { n, max } => println!("  ↻ iteration {n}/{max}"),
        SupervisorEvent::SensorResult { name, passed } => {
            println!("  {} sensor {name}", if passed { "✓" } else { "✗" })
        }
        SupervisorEvent::JudgeReviewed { blocking, nits } => {
            println!("  ⚖ judge: {blocking} blocking, {nits} nit(s)")
        }
        SupervisorEvent::SessionRecorded(r) => {
            let label = r.turn_label();
            let what = if label.is_empty() {
                r.phase.clone()
            } else {
                format!("{} · {label}", r.phase)
            };
            let model = r.model.as_deref().unwrap_or("—");
            let toks = r
                .tokens
                .map(|t| format!("{t} tok"))
                .unwrap_or_else(|| "—".into());
            println!("  ◆ session {what} · {model} · {toks}");
        }
        SupervisorEvent::Progress(p) => match p {
            ProgressEvent::AgentText(t) => print!("{t}"),
            ProgressEvent::Thought(t) => print!("{t}"),
            ProgressEvent::ToolCall { name, .. } => println!("  ⚙ {name}"),
            ProgressEvent::FileEdit { path } => println!("  ✎ {path}"),
            ProgressEvent::Model(m) => println!("  ⊙ model: {m}"),
            ProgressEvent::Usage { used, size } => println!("  ▒ context {used}/{size} tok"),
            ProgressEvent::ContextWindow { size } => println!("  ▒ context window {size} tok"),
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
        SupervisorEvent::Recovering { phase, mode } => {
            println!("\n↻ recovering {phase} — {} mode", mode.as_str())
        }
        SupervisorEvent::Halted(r) => eprintln!("⚠ {r}"),
        SupervisorEvent::Completed => println!("✓ all phases done"),
    }
}
