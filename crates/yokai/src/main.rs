//! Yokai prepares and drives Junji projects; headless startup is read-only.

mod assessment_setup;
mod guidance;
mod init;
mod onboarding;
mod sensor_setup;
mod setup;
mod wizard;

use anyhow::{bail, Result};
use clap::{Parser, Subcommand, ValueEnum};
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
    #[command(subcommand)]
    command: Option<Command>,
    /// Working folder (default: .koi/run).
    #[arg(global = true, long, default_value = DEFAULT_WORKING_FOLDER)]
    working_folder: PathBuf,

    /// Git repo the agent works in (defaults to current dir).
    #[arg(global = true, long, default_value = ".")]
    repo: PathBuf,

    /// Agent to drive (claude | cursor | opencode | codex). Omit to use yokai.yml (else claude).
    #[arg(global = true, long)]
    agent: Option<String>,

    /// Model the agent should run (opaque id, e.g. `opus`). Overrides yokai.yml.
    #[arg(global = true, long)]
    model: Option<String>,

    /// Effort/reasoning level (opaque, e.g. `high`). Overrides yokai.yml.
    #[arg(global = true, long)]
    effort: Option<String>,

    /// Halt at each [gated] phase (the default; retained for existing invocations).
    #[arg(global = true, long)]
    guarded: bool,

    /// Explicitly authorize gated phases for this invocation; standing directives still apply.
    #[arg(global = true, long, conflicts_with = "guarded")]
    allow_gated: bool,

    /// Run exactly one phase, then exit (instead of looping until a halt).
    #[arg(global = true, long)]
    once: bool,

    /// Reuse planning/implementation/seal and review sessions; disable swarms.
    #[arg(global = true, long)]
    token_savings: bool,

    /// Disable saved token savings for this invocation.
    #[arg(global = true, long, conflicts_with = "token_savings")]
    no_token_savings: bool,

    /// Run-wide cost ceiling in US dollars: halt before a phase's turn once the
    /// run has spent this much (summed from the ledger, agent-reported). Omit for
    /// unbounded. The preferred meter; pairs with --max-tokens as the fallback.
    #[arg(global = true, long)]
    max_cost: Option<f64>,

    /// Run-wide token ceiling: halt before a phase's turn once the run has spent
    /// this many tokens (summed from the ledger). Omit for unbounded. The fallback
    /// meter when the agent doesn't report cost.
    #[arg(global = true, long)]
    max_tokens: Option<u64>,

    /// Stream plain text instead of the TUI (also implied when stdout isn't a TTY).
    #[arg(global = true, long)]
    headless: bool,

    /// How much the agent may do without a human. Overrides yokai.yml.
    #[arg(global = true, long, value_enum)]
    permission: Option<PermissionArg>,

    /// Max Build correction iterations. Overrides yokai.yml `build.max_iters`.
    /// Omit both the flag and the YAML key for unlimited.
    #[arg(global = true, long)]
    max_iters: Option<u32>,

    /// Cockpit theme: terminal (default) / yoru / hiru. yoi and asa alias to yoru. Overrides `YOKAI_THEME`.
    #[arg(global = true, long, value_enum, env = "YOKAI_THEME")]
    theme: Option<ThemeArg>,

    /// Force the local supervisor even when `sandbox.enabled` is true (ADR-0024 / ADR-0027).
    /// Launch-only — never written to yokai.yml.
    #[arg(global = true, long)]
    host: bool,

    /// Internal readiness pass, including the sensors, without starting a phase.
    #[arg(global = true, long, hide = true)]
    check_gate: bool,

    #[arg(global = true, long, hide = true)]
    smoke_sensors: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print bundled helper guidance without project setup or installed skills.
    Guidance {
        #[arg(value_enum)]
        operation: guidance::Operation,
    },
    /// Propose, smoke-test and review sensors (interactive terminal required).
    Sensors,
    /// Assess phase tiers and strategies in effort YAML (interactive terminal required).
    Assess,
    /// Edit reusable runtime and sandbox settings (interactive terminal required).
    Configure,
    /// Check tools, prepared files and gate review without changing setup.
    Doctor {
        /// Also probe authentication through the configured agents.
        #[arg(long)]
        probe: bool,
    },
    /// Explicitly migrate legacy config.yml and sandbox.yml; keep .legacy originals.
    Migrate {
        /// Resolve conflicting values explicitly (legacy or new).
        #[arg(long, value_enum)]
        prefer: Option<MigrationPreference>,
    },
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum MigrationPreference {
    Legacy,
    New,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ThemeArg {
    Terminal,
    #[value(alias = "yoi", alias = "asa")]
    Yoru,
    Hiru,
}

impl From<ThemeArg> for config::ThemeHour {
    fn from(t: ThemeArg) -> Self {
        match t {
            ThemeArg::Terminal => config::ThemeHour::Terminal,
            ThemeArg::Yoru => config::ThemeHour::Yoru,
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
    if let Some(Command::Guidance { operation }) = a.command {
        print!("{}", operation.text());
        return Ok(());
    }
    let interactive = !a.headless
        && !a.check_gate
        && a.smoke_sensors.is_none()
        && std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
        && !yokai::sandbox::is_inner();
    let headless =
        a.headless || !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal();
    let repo = std::fs::canonicalize(&a.repo)?;
    let working_folder = if a.working_folder.is_absolute() {
        a.working_folder.clone()
    } else {
        repo.join(&a.working_folder)
    };
    let migrate = matches!(a.command, Some(Command::Migrate { .. }));
    if let Some(Command::Migrate { prefer }) = a.command {
        let preference = prefer.map(|p| match p {
            MigrationPreference::Legacy => yokai::settings::Preference::Legacy,
            MigrationPreference::New => yokai::settings::Preference::New,
        });
        let conflicts = yokai::settings::migrate(&working_folder, preference)?;
        println!("✓ migration complete; recoverable originals have .legacy suffixes");
        for conflict in conflicts {
            println!("  resolved {conflict}");
        }
    }
    let doctor = matches!(a.command, Some(Command::Doctor { .. }));
    let configure = matches!(a.command, Some(Command::Configure));
    let sensors = matches!(a.command, Some(Command::Sensors));
    let assess = matches!(a.command, Some(Command::Assess));
    if (sensors || assess) && !interactive {
        bail!("sensor and phase assessment review require an interactive terminal; no setup changes made");
    }
    let mut prepared_setup = false;
    if !doctor && !migrate && !yokai::settings::legacy_paths(&working_folder)?.is_empty() {
        if !interactive {
            bail!("legacy configuration found — run `yokai migrate` (no setup changes made)");
        }
        if !onboarding::confirm(
            "Migrate legacy settings into .koi/yokai.yml, keeping recoverable originals?",
        )? {
            return Ok(());
        }
        yokai::settings::migrate(&working_folder, None)?;
        prepared_setup = true;
    }
    if configure
        || (!doctor
            && !migrate
            && !yokai::settings::durable_path(&working_folder).is_file()
            && !config::project_config_path(&working_folder).is_file())
    {
        if !interactive {
            bail!("Yokai settings are missing or configuration was requested without an interactive terminal. Run `yokai` interactively or supply .koi/yokai.yml; no defaults were written");
        }
        onboarding::require_prepared(&working_folder)?;
        if !onboarding::configure(&repo, &working_folder).await? {
            return Ok(());
        }
        prepared_setup = true;
    }
    let mut cfg = config::resolve(config::Overrides {
        token_savings: if a.token_savings {
            Some(true)
        } else if a.no_token_savings {
            Some(false)
        } else {
            None
        },
        repo,
        working_folder,
        agent: a.agent.clone(),
        model: a.model.clone(),
        effort: a.effort.clone(),
        permission: a.permission.map(Into::into),
        max_iters: a.max_iters,
        allow_gated: a.allow_gated,
        run_once: a.once,
        max_cost: a.max_cost,
        max_tokens: a.max_tokens,
        theme: a.theme.map(Into::into),
    })?;
    if a.host {
        cfg.sandbox.enabled = false;
    }
    if let Some(directory) = &a.smoke_sensors {
        return sensor_setup::smoke_inner(&cfg, directory).await;
    }
    if migrate {
        if yokai::gate_review::migrate_legacy(&cfg)? {
            println!("✓ legacy gate receipt migrated into durable settings");
        }
        return Ok(());
    }
    if let Some(Command::Doctor { probe }) = a.command {
        return onboarding::doctor(&cfg, probe).await;
    }
    onboarding::require_prepared(&cfg.working_folder)?;
    if assess {
        assessment_setup::prepare(&mut cfg, &NativeAcpConnector).await?;
        return Ok(());
    }
    if interactive && !sensors && yokai::gate_review::legacy_path(&cfg).try_exists()?
        && onboarding::confirm("Migrate the legacy gate receipt to compact Yokai settings if it still matches the checks?")? {
        match yokai::gate_review::migrate_legacy(&cfg) {
            Ok(_) => prepared_setup = true,
            Err(reason) => println!("{reason}"),
        }
    }
    let gate_status = yokai::gate_review::check(&cfg);
    if sensors || gate_status.is_err() {
        if !interactive {
            bail!(
                "gate is not ready: {}. Run interactive `yokai sensors`; no setup changes made",
                gate_status.err().map(|e| e.to_string()).unwrap_or_default()
            );
        }
        if let Err(reason) = gate_status {
            println!("Gate needs review: {reason}");
        }
        if !sensor_setup::prepare(&cfg, &NativeAcpConnector).await? {
            return Ok(());
        }
        prepared_setup = true;
    }
    if sensors {
        return Ok(());
    }
    if let Err(reason) = yokai::assessment::check(&cfg) {
        if !interactive {
            bail!("phase assessment is not ready: {reason}; no setup changes made");
        }
        println!("Phase assessment needs review: {reason}");
        if !assessment_setup::prepare(&mut cfg, &NativeAcpConnector).await? {
            return Ok(());
        }
        prepared_setup = true;
    }
    if configure {
        return Ok(());
    }
    if a.check_gate {
        return onboarding::check_readiness(&cfg).await;
    }
    if prepared_setup {
        if cfg.sandbox.enabled {
            let mut argv: Vec<String> = std::env::args().collect();
            argv.push("--check-gate".into());
            yokai::sandbox::launch(&cfg, &argv)?;
        } else {
            onboarding::check_readiness(&cfg).await?;
        }
        if !onboarding::confirm("Readiness checks passed. Start Yokai now?")? {
            return Ok(());
        }
    }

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
            "\n  setup: yokai configure\n  prepare: /junji begin → plan → refine\n  check: yokai doctor --probe"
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
