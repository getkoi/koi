//! Yokai prepares and drives Junji projects; headless startup is read-only.

mod guidance;
mod init;
mod onboarding;
mod preparation;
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
    about = "Drive a junji project. junji is the method; yokai is the driver"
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

    /// Compatibility flag. Preparation always ends with review and Start run.
    #[arg(global = true, long)]
    detail: bool,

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

    #[arg(global = true, long, hide = true)]
    preparation_job: Option<String>,

    #[arg(global = true, long, hide = true)]
    preparation_lease: Option<PathBuf>,

    #[arg(global = true, long, hide = true)]
    preparation_return: Option<PathBuf>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Validated board operations, shared with the standalone junji-board binary.
    Board {
        #[command(subcommand)]
        command: koi_board::cli::Command,
    },
    /// Optional Jira MCP connection and publication; engineering runs work offline.
    Visibility(Box<koi_board::visibility::commands::Args>),
    /// Configure this project, review preparation, then choose Start run or Save and exit.
    Setup,
    /// Print bundled helper guidance without project setup or installed skills.
    Guidance {
        #[arg(value_enum)]
        operation: guidance::Operation,
    },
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
        && a.preparation_job.is_none()
        && !a.check_gate
        && a.smoke_sensors.is_none()
        && std::io::stdin().is_terminal()
        && std::io::stdout().is_terminal()
        && !yokai::sandbox::is_inner();
    let headless =
        a.headless || !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal();
    let setup = matches!(a.command, Some(Command::Setup));
    if setup && !interactive {
        bail!("`yokai setup` needs an interactive terminal on the host; no setup changes made");
    }
    let repo = std::fs::canonicalize(&a.repo)?;
    if setup && !init::is_git_repo(&repo).await {
        bail!("run `git init` in your project before `yokai setup`; no setup changes made");
    }
    let working_folder = if a.working_folder.is_absolute() {
        a.working_folder.clone()
    } else {
        repo.join(&a.working_folder)
    };
    if let Some(Command::Board { command }) = a.command {
        return koi_board::cli::run_at(
            koi_board::cli::Cli {
                working_folder,
                command,
            },
            &repo,
        )
        .await;
    }
    if let Some(Command::Visibility(mut args)) = a.command {
        if matches!(
            args.action,
            koi_board::visibility::commands::Action::Prepare
                | koi_board::visibility::commands::Action::Setup
        ) {
            args.agent = args.agent.or(a.agent);
            args.model = args.model.or(a.model);
        } else if a.agent.is_some() || a.model.is_some() {
            bail!("visibility publication uses its saved host; prepare and review to change it");
        }
        if yokai::sandbox::is_inner() {
            bail!("visibility connections are managed on the host");
        }
        return koi_board::visibility::commands::run_at(&working_folder, *args, &repo).await;
    }
    let migrate = matches!(a.command, Some(Command::Migrate { .. }));
    if let Some(Command::Migrate { prefer }) = a.command {
        let preference = prefer.map(|p| match p {
            MigrationPreference::Legacy => yokai::settings::Preference::Legacy,
            MigrationPreference::New => yokai::settings::Preference::New,
        });
        let conflicts = yokai::settings::migrate(&working_folder, preference)?;
        if working_folder.join("BACKLOG.md").exists()
            || yokai::board::path(&working_folder).exists()
        {
            yokai::board::migrate(&working_folder)?;
        }
        println!("✓ migration complete; recoverable originals have .legacy suffixes");
        for conflict in conflicts {
            println!("  resolved {conflict}");
        }
    }
    let doctor = matches!(a.command, Some(Command::Doctor { .. }));
    if !doctor && !migrate && !yokai::settings::legacy_paths(&working_folder)?.is_empty() {
        bail!("legacy configuration found — run `yokai migrate` (no setup changes made)");
    }
    let overrides = config::Overrides {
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
    };
    let mut cfg = preparation::resolve(&overrides, a.host)?;
    if let Some(operation) = &a.preparation_job {
        return preparation::child_with_lease(
            &cfg,
            operation,
            a.smoke_sensors.as_deref(),
            a.preparation_lease.as_deref(),
        )
        .await;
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
    if !setup {
        onboarding::require_prepared(&cfg.working_folder)?;
    }
    if !interactive && preparation::needed(&cfg) {
        if let Err(reason) = yokai::gate_review::check(&cfg) {
            bail!("gate is not ready: {reason}; no setup changes made");
        }
        if let Err(reason) = yokai::assessment::check(&cfg) {
            bail!("phase assessment is not ready: {reason}; no setup changes made");
        }
        bail!("settings are missing — run `yokai setup` in a terminal; no setup changes made");
    }
    if a.check_gate {
        return onboarding::check_readiness(&cfg).await;
    }
    let mut open_preparation = interactive && (setup || preparation::needed(&cfg));
    let mut menu = setup;
    loop {
        if open_preparation {
            if !preparation::run(&overrides, a.host, menu, a.detail).await? {
                return Ok(());
            }
            cfg = preparation::resolve(&overrides, a.host)?;
        }
        onboarding::require_prepared(&cfg.working_folder)?;
        let _publisher = match yokai::visibility::start(&cfg) {
            Ok(worker) => worker,
            Err(e) => {
                eprintln!("Jira sync pending: {e}");
                None
            }
        };
        if yokai::sandbox::should_launch_sandbox(
            cfg.sandbox.enabled,
            a.host,
            yokai::sandbox::is_inner(),
        ) {
            // These runtime inodes/directories must belong to the host so a
            // container can atomically replace metadata without stranding it.
            drop(yokai::board::lock(&cfg.project_home())?);
            std::fs::create_dir_all(cfg.project_home().join("visibility"))?;
            let mut argv = supervisor_args(&a);
            // The inner cockpit can return to its host's preparation surface at a phase boundary.
            let handoff = tempfile::Builder::new()
                .prefix(".yokai-preparation-")
                .tempdir_in(&cfg.working_folder)?;
            let request = handoff.path().join("request");
            if !headless {
                argv.extend(["--preparation-return".into(), request.display().to_string()]);
            }
            yokai::sandbox::launch(&cfg, &argv)?;
            yokai::visibility::stop(_publisher).await;
            yokai::visibility::flush(&cfg).await;
            if request.is_file() && interactive {
                open_preparation = true;
                menu = true;
                continue;
            }
            return Ok(());
        }
        let fails = preflight::fail_fast(&cfg).await;
        if !fails.is_empty() {
            if interactive {
                open_preparation = true;
                menu = setup;
                continue;
            }
            for check in fails {
                eprintln!("✗ {}: {}", check.label, check.detail);
            }
            bail!("preflight failed — use `yokai setup` or `yokai doctor --probe`");
        }
        let connector: Box<dyn AgentConnector> = Box::new(NativeAcpConnector);
        if headless {
            let result = run_headless(cfg.clone(), connector).await;
            yokai::visibility::stop(_publisher).await;
            yokai::visibility::flush(&cfg).await;
            return result;
        }
        match tui::run(cfg.clone(), connector).await? {
            tui::Exit::Quit => {
                yokai::visibility::stop(_publisher).await;
                if matches!(yokai::board::next(&cfg.working_folder), Ok(None)) {
                    yokai::visibility::flush(&cfg).await;
                }
                return Ok(());
            }
            tui::Exit::Prepare => {
                if yokai::sandbox::is_inner() {
                    let request = a.preparation_return.as_ref().ok_or_else(|| {
                        anyhow::anyhow!("preparation requires relaunching yokai on the host")
                    })?;
                    std::fs::write(request, "prepare\n")?;
                    return Ok(());
                }
                open_preparation = true;
                menu = true;
            }
        }
    }
}

/// Forward launch options, never the host-only setup command, into a sandbox.
fn supervisor_args(a: &Cli) -> Vec<String> {
    let mut args = vec![
        "yokai".into(),
        "--repo".into(),
        a.repo.display().to_string(),
        "--working-folder".into(),
        a.working_folder.display().to_string(),
    ];
    for (flag, value) in [
        ("--agent", a.agent.clone()),
        ("--model", a.model.clone()),
        ("--effort", a.effort.clone()),
        ("--max-cost", a.max_cost.map(|v| v.to_string())),
        ("--max-tokens", a.max_tokens.map(|v| v.to_string())),
        ("--max-iters", a.max_iters.map(|v| v.to_string())),
        (
            "--permission",
            a.permission
                .and_then(|v| v.to_possible_value())
                .map(|v| v.get_name().to_owned()),
        ),
        (
            "--theme",
            a.theme
                .and_then(|v| v.to_possible_value())
                .map(|v| v.get_name().to_owned()),
        ),
    ] {
        if let Some(value) = value {
            args.extend([flag.into(), value]);
        }
    }
    for (flag, enabled) in [
        ("--guarded", a.guarded),
        ("--allow-gated", a.allow_gated),
        ("--once", a.once),
        ("--token-savings", a.token_savings),
        ("--no-token-savings", a.no_token_savings),
        ("--headless", a.headless),
        ("--detail", a.detail),
        ("--host", a.host),
    ] {
        if enabled {
            args.push(flag.into());
        }
    }
    args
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
fn write_board_fixture<P: AsRef<std::path::Path>, C: AsRef<[u8]>>(
    path: P,
    content: C,
) -> std::io::Result<()> {
    let path = path.as_ref();
    if path.file_name().is_some_and(|n| n == "BACKLOG.md") {
        let wf = path
            .parent()
            .ok_or_else(|| std::io::Error::other("no working folder"))?;
        let text = std::str::from_utf8(content.as_ref()).map_err(std::io::Error::other)?;
        let board = yokai::board::from_markdown(text).map_err(std::io::Error::other)?;
        yokai::board::atomic_write(
            &yokai::board::path(wf),
            &serde_json::to_vec(&board).map_err(std::io::Error::other)?,
        )
        .map_err(std::io::Error::other)?;
        yokai::board::render(&board, wf).map_err(std::io::Error::other)
    } else {
        std::fs::write(path, content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_launch_keeps_flags_and_path_values_without_forwarding_the_command() {
        let cli = Cli::try_parse_from([
            "yokai",
            "--repo",
            "setup",
            "setup",
            "--once",
            "--detail",
            "--model",
            "setup",
            "--agent",
            "opencode",
            "--max-cost",
            "4.5",
            "--max-tokens",
            "12000",
            "--permission",
            "approve-reads",
            "--theme",
            "hiru",
            "--allow-gated",
        ])
        .unwrap();
        assert!(matches!(cli.command, Some(Command::Setup)));
        let launch = Cli::try_parse_from(supervisor_args(&cli)).unwrap();
        assert!(launch.command.is_none());
        assert_eq!(launch.repo, PathBuf::from("setup"));
        assert_eq!(launch.model.as_deref(), Some("setup"));
        assert!(launch.once && launch.detail && launch.allow_gated);
        assert_eq!(launch.max_cost, Some(4.5));
        assert_eq!(launch.max_tokens, Some(12000));
        assert!(matches!(
            launch.permission,
            Some(PermissionArg::ApproveReads)
        ));
        assert!(matches!(launch.theme, Some(ThemeArg::Hiru)));
    }

    #[test]
    fn visibility_publisher_flags_parse_with_global_agent_options() {
        for argv in [
            vec![
                "yokai",
                "visibility",
                "prepare",
                "--agent",
                "codex",
                "--model",
                "example",
                "--board-url",
                "https://example.atlassian.net/boards/2",
            ],
            vec![
                "yokai",
                "--agent",
                "codex",
                "--model",
                "example",
                "visibility",
                "prepare",
                "--board-url",
                "https://example.atlassian.net/boards/2",
            ],
        ] {
            let cli = Cli::try_parse_from(argv).unwrap();
            let Some(Command::Visibility(args)) = cli.command else {
                panic!("visibility command")
            };
            assert_eq!(
                args.agent.as_deref().or(cli.agent.as_deref()),
                Some("codex")
            );
            assert_eq!(
                args.model.as_deref().or(cli.model.as_deref()),
                Some("example")
            );
        }
    }

    #[test]
    fn detail_compatibility_flag_is_accepted() {
        assert!(!Cli::try_parse_from(["yokai"]).unwrap().detail);
        assert!(Cli::try_parse_from(["yokai", "--detail"]).unwrap().detail);
    }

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
