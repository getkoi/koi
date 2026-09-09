//! yokai — fail-fast runner for a junji project's phases.
//!
//! No setup: `koi setup` / `koi init` / `koi doctor` own onboarding. Bare `yokai` drives
//! phases with `[gated]` phases pre-authorized; `yokai --guarded` halts at each
//! gated phase. Defaults to a ratatui TUI; `--headless` (or no TTY) streams plain
//! text. Settings layer: flag > `.koi/run/config.yml` + `.koi/sandbox.yml` > built-in default.

use anyhow::{bail, Result};
use clap::{Parser, ValueEnum};
use std::io::IsTerminal;
use std::path::PathBuf;
use tokio::sync::mpsc::channel;
use tori::{
    AgentConnector, NativeAcpConnector, PermissionMode, ProgressEvent, PROGRESS_CHANNEL_CAP,
};
use yokai::config::{self, DEFAULT_WORKING_FOLDER};
use yokai::preflight;
use yokai::supervisor::{Outcome, Supervisor, SupervisorEvent};
use yokai::tui;

#[derive(Parser, Debug)]
#[command(
    name = "yokai",
    version,
    about = "Drive a junji project's phases (fail-fast runner)"
)]
struct Cli {
    /// Working folder (default: .koi/run).
    #[arg(long, default_value = DEFAULT_WORKING_FOLDER)]
    working_folder: PathBuf,

    /// Git repo the agent works in (defaults to current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// Agent to drive (claude | cursor | opencode | codex). Omit to use config.yml (else claude).
    #[arg(long)]
    agent: Option<String>,

    /// Model the agent should run (opaque id, e.g. `opus`). Overrides config.yml.
    #[arg(long)]
    model: Option<String>,

    /// Effort/reasoning level (opaque, e.g. `high`). Overrides config.yml.
    #[arg(long)]
    effort: Option<String>,

    /// Halt at each [gated] phase instead of proceeding (default: proceed).
    #[arg(long)]
    guarded: bool,

    /// Run exactly one phase, then exit (instead of looping until a halt).
    #[arg(long)]
    once: bool,

    /// Reuse planning/implementation/seal and review sessions; disable swarms.
    #[arg(long)]
    token_savings: bool,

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

    /// Max Build correction iterations. Overrides config.yml `build.max_iters`.
    /// Omit both the flag and the YAML key for unlimited.
    #[arg(long)]
    max_iters: Option<u32>,

    /// Cockpit theme: terminal (default) / yoru / yoi / asa / hiru. Overrides `YOKAI_THEME`.
    #[arg(long, value_enum, env = "YOKAI_THEME")]
    theme: Option<ThemeArg>,

    /// Force the local supervisor even when `sandbox.enabled` is true (ADR-0024 / ADR-0027).
    /// Launch-only — never written to config.yml.
    #[arg(long)]
    host: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ThemeArg {
    Terminal,
    Yoru,
    Yoi,
    Asa,
    Hiru,
}

impl From<ThemeArg> for config::ThemeHour {
    fn from(t: ThemeArg) -> Self {
        match t {
            ThemeArg::Terminal => config::ThemeHour::Terminal,
            ThemeArg::Yoru => config::ThemeHour::Yoru,
            ThemeArg::Yoi => config::ThemeHour::Yoi,
            ThemeArg::Asa => config::ThemeHour::Asa,
            ThemeArg::Hiru => config::ThemeHour::Hiru,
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

#[tokio::main]
async fn main() -> Result<()> {
    let a = Cli::parse();
    let headless = a.headless || !std::io::stdout().is_terminal();
    let cfg = config::resolve(config::Overrides {
        token_savings: a.token_savings,
        repo: a.repo.clone(),
        working_folder: a.working_folder.clone(),
        agent: a.agent.clone(),
        model: a.model.clone(),
        effort: a.effort.clone(),
        permission: a.permission.map(Into::into),
        max_iters: a.max_iters,
        // Bare `yokai` allows gated phases; `--guarded` restores the old halt.
        allow_gated: !a.guarded,
        run_once: a.once,
        max_cost: a.max_cost,
        max_tokens: a.max_tokens,
        theme: a.theme.map(Into::into),
    })?;

    if yokai::sandbox::should_launch_sandbox(
        cfg.sandbox.enabled,
        a.host,
        yokai::sandbox::is_inner(),
    ) {
        let argv: Vec<String> = std::env::args().collect();
        return yokai::sandbox::launch(&cfg, &argv);
    }

    let fails = preflight::fail_fast(&cfg).await;
    if !fails.is_empty() {
        eprintln!("yokai: not ready — fix these before running:\n");
        for c in &fails {
            eprintln!("  ✗ {:<14} {}", c.label, c.detail);
        }
        eprintln!(
            "\n  setup:  koi setup + koi init\n  scaffold: /junji begin\n  check:  koi doctor --probe"
        );
        bail!("preflight failed");
    }

    let connector: Box<dyn AgentConnector> = Box::new(NativeAcpConnector);
    if headless {
        run_headless(cfg, connector).await
    } else {
        tui::run(cfg, connector).await
    }
}

async fn run_headless(cfg: config::RunConfig, connector: Box<dyn AgentConnector>) -> Result<()> {
    let sup = Supervisor::new(cfg, connector);
    let (tx, mut rx) = channel(PROGRESS_CHANNEL_CAP);

    let printer = tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            print_event(ev);
        }
    });

    let outcome = sup.run(tx).await?;
    let _ = printer.await;

    match outcome {
        Outcome::Complete => println!("\n✓ complete — no runnable phases"),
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
        SupervisorEvent::IterationStarted { n, max } => {
            println!(
                "  ↻ iteration {n}/{}",
                max.map(|m| m.to_string()).unwrap_or_else(|| "∞".into())
            )
        }
        SupervisorEvent::SensorResult { name, passed } => {
            println!("  {} sensor {name}", if passed { "✓" } else { "✗" })
        }
        SupervisorEvent::JudgeStarted => println!("  ⚖ judge starting"),
        SupervisorEvent::JudgeSkipped => println!("  ⚖ judge skipped"),
        SupervisorEvent::JudgeReviewed { blocking, nits } => {
            println!("  ⚖ judge: {blocking} blocking, {nits} nit(s)")
        }
        SupervisorEvent::SplitStarted { kind } => {
            println!("  ▦ split ({})", kind.dir_name())
        }
        SupervisorEvent::WorkersStarted { kind, items } => {
            println!("  ▦ {} workers ({})", items.len(), kind.dir_name())
        }
        SupervisorEvent::WorkersEnded { kind } => {
            println!("  ▦ workers ended ({})", kind.dir_name())
        }
        SupervisorEvent::MergeStarted { kind } => {
            println!("  ▦ merge ({})", kind.dir_name())
        }
        SupervisorEvent::CoderStarted => println!("  ▦ coder (single item)"),
        SupervisorEvent::GateStarted => println!("  ▣ gate"),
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
        SupervisorEvent::Progress { worker, event } => {
            print!("{}", format_progress(worker.as_deref(), &event));
        }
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
        SupervisorEvent::Stopped(r) => eprintln!("⚠ stopped — {r}"),
        SupervisorEvent::Completed => println!("✓ all phases done"),
    }
}

/// Headless progress line. Worker fan-out prefixes `[id]` (ADR-0046).
fn format_progress(worker: Option<&str>, p: &ProgressEvent) -> String {
    let pfx = worker.map(|id| format!("[{id}] ")).unwrap_or_default();
    match p {
        ProgressEvent::SessionOpened {
            agent,
            session_id,
            resumed,
        } => format!(
            "{pfx}  ◆ {agent} session {session_id} ({})\n",
            if *resumed { "resumed" } else { "new" }
        ),
        ProgressEvent::AgentText(t) => format!("{pfx}{t}"),
        ProgressEvent::Thought(t) => format!("{pfx}{t}"),
        ProgressEvent::ToolCall { name, .. } => format!("{pfx}  ⚙ {name}\n"),
        ProgressEvent::FileEdit { path } => format!("{pfx}  ✎ {path}\n"),
        ProgressEvent::Model(m) => format!("{pfx}  ⊙ model: {m}\n"),
        ProgressEvent::Usage { used, size } => format!("{pfx}  ▒ context {used}/{size} tok\n"),
        ProgressEvent::ContextWindow { size } => format!("{pfx}  ▒ context window {size} tok\n"),
        ProgressEvent::Notice(n) => format!("{pfx}  … {n}\n"),
        ProgressEvent::Raw(r) => format!("{pfx}  ? {r}\n"),
        ProgressEvent::TurnRestarted => {
            format!("{pfx}  ↻ replacing session; discarding partial output\n")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_savings_cli_is_opt_in() {
        assert!(!Cli::try_parse_from(["yokai"]).unwrap().token_savings);
        assert!(
            Cli::try_parse_from(["yokai", "--token-savings"])
                .unwrap()
                .token_savings
        );
    }

    #[test]
    fn format_progress_prefixes_worker_id() {
        let line = format_progress(
            Some("auth-routes"),
            &ProgressEvent::ToolCall {
                name: "Read".into(),
                detail: String::new(),
            },
        );
        assert!(line.starts_with("[auth-routes]"), "{line}");
        assert!(line.contains("Read"), "{line}");
    }

    #[test]
    fn format_progress_untagged_has_no_bracket_prefix() {
        let line = format_progress(
            None,
            &ProgressEvent::ToolCall {
                name: "Read".into(),
                detail: String::new(),
            },
        );
        assert!(!line.starts_with('['), "{line}");
    }
}
