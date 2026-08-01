//! tengu — run the self-correction loop on any repo: drive a coding agent against
//! computational sensors until they pass or the budget runs out, then print the
//! verdict. The standalone counterpart to yokai calling tengu per phase (P5).

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;
use tengu::{Budget, ComputationalSensor, Guide, Judge, LoopEvent, LoopRequest, Verdict};
use tori::{AgentConnector, NativeAcpConnector, ProgressEvent, PROGRESS_CHANNEL_CAP};

#[derive(Parser, Debug)]
#[command(name = "tengu", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Loop a coding agent against sensors until they pass or the budget runs out.
    Run(RunArgs),
}

#[derive(Args, Debug)]
struct RunArgs {
    /// Repo the agent works in (defaults to the current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// File whose contents are the spec — the task to converge toward.
    #[arg(long)]
    spec: PathBuf,

    /// A computational sensor: a shell command (run via `bash -c`), exit 0 ⇒ pass.
    /// Repeatable; all are authoritative (they gate convergence).
    #[arg(long, required = true)]
    sensor: Vec<String>,

    /// Maximum coder iterations before giving up.
    #[arg(long, default_value_t = 3)]
    max_iters: u32,

    /// Agent to drive (claude | cursor | opencode).
    #[arg(long, default_value = "claude")]
    agent: String,

    /// Model id (opaque); omit for the agent's default.
    #[arg(long)]
    model: Option<String>,

    /// Effort/reasoning level (opaque); omit for the agent's default.
    #[arg(long)]
    effort: Option<String>,

    /// Also run the inferential judge — a read-only review turn — each iteration.
    /// Blocking findings veto convergence; nits are advisory.
    #[arg(long)]
    judge: bool,

    /// Model for the judge's review turn; omit to reuse --model.
    #[arg(long)]
    judge_model: Option<String>,

    /// Agent for the judge's review turn; omit to reuse --agent.
    #[arg(long)]
    judge_agent: Option<String>,

    /// Effort for the judge's review turn; omit to reuse --effort.
    #[arg(long)]
    judge_effort: Option<String>,

    /// A guide file the coder reads and follows first (by reference). Repeatable.
    #[arg(long)]
    guide: Vec<PathBuf>,

    /// An inline convention the coder should follow. Repeatable.
    #[arg(long)]
    guide_text: Vec<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Run(a) => cmd_run(a).await,
    }
}

async fn cmd_run(a: RunArgs) -> Result<()> {
    let spec = std::fs::read_to_string(&a.spec)
        .with_context(|| format!("reading spec {}", a.spec.display()))?;

    let sensors = a
        .sensor
        .into_iter()
        .map(|command| ComputationalSensor {
            name: command.clone(),
            command,
            authoritative: true,
        })
        .collect();

    let judge = a.judge.then_some(Judge {
        agent: a.judge_agent,
        model: a.judge_model,
        effort: a.judge_effort,
    });

    // File guides are canonicalized so the path is meaningful from the agent's cwd
    // (= repo), which usually differs from where tengu was invoked.
    let mut guides: Vec<Guide> = a
        .guide
        .into_iter()
        .map(|p| Guide::File(std::fs::canonicalize(&p).unwrap_or(p)))
        .collect();
    guides.extend(a.guide_text.into_iter().map(Guide::Inline));

    let req = LoopRequest {
        feedback_dir: a.repo.clone(),
        repo: a.repo,
        agent: a.agent,
        model: a.model,
        effort: a.effort,
        session_options: Default::default(),
        turn_timeout: None,
        sensor_timeout: None,
        spec,
        sensors,
        judge,
        guides,
        budget: Budget {
            max_iters: a.max_iters,
        },
    };

    println!(
        "tengu — {} sensor(s), max {} iteration(s), agent={}",
        req.sensors.len(),
        req.budget.max_iters,
        req.agent
    );

    let connector: Box<dyn AgentConnector> = Box::new(NativeAcpConnector);

    let (tx, mut rx) = tokio::sync::mpsc::channel(PROGRESS_CHANNEL_CAP);
    let printer = tokio::spawn(async move {
        while let Some(ev) = rx.recv().await {
            print_event(ev);
        }
    });

    let verdict = tengu::run(req, connector.as_ref(), tx).await?;
    let _ = printer.await;

    print_verdict(&verdict);
    if verdict.converged {
        Ok(())
    } else {
        std::process::exit(1)
    }
}

fn code_str(code: Option<i32>) -> String {
    code.map(|c| c.to_string()).unwrap_or_else(|| "?".into())
}

fn print_event(ev: LoopEvent) {
    match ev {
        LoopEvent::IterationStarted { n, max } => println!("\n▶ iteration {n}/{max}"),
        LoopEvent::Progress(p) => match p {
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
        LoopEvent::SensorResult(o) => {
            let mark = if o.passed { "✓" } else { "✗" };
            println!("  {mark} sensor: {} (exit {})", o.name, code_str(o.code));
        }
        LoopEvent::JudgeStarted => println!("  ⚖ judge starting"),
        LoopEvent::JudgeSkipped => println!("  ⚖ judge skipped"),
        LoopEvent::JudgeReviewed { blocking, nits } => {
            println!("  ⚖ judge: {blocking} blocking, {nits} nit(s)");
        }
        LoopEvent::TurnCompleted {
            iter,
            role,
            summary,
        } => {
            let toks = summary
                .tokens
                .map(|t| format!("{t} tok"))
                .unwrap_or_else(|| "—".into());
            println!("  ◆ {} turn done (iter {iter}) · {toks}", role.as_str());
        }
    }
}

fn print_verdict(v: &Verdict) {
    println!();
    if v.converged {
        println!("✓ converged in {} iteration(s)", v.iterations);
    } else {
        println!(
            "✗ not converged after {} iteration(s) — see FEEDBACK.md",
            v.iterations
        );
        for o in v.sensors.iter().filter(|o| !o.passed) {
            println!("  ✗ {} (exit {})", o.name, code_str(o.code));
        }
    }
    if let Some(j) = &v.judge {
        if let Some(err) = &j.parse_error {
            println!("  ⚖ judge output unparsed: {err}");
        } else if !j.findings.is_empty() {
            println!(
                "  ⚖ judge: {} blocking, {} nit(s)",
                j.blocking_count(),
                j.nit_count()
            );
        }
    }
    if let Some(c) = v.cost_usd {
        let toks = v.tokens.map(|t| format!(", {t} tok")).unwrap_or_default();
        println!("  spent ~${c:.4}{toks}");
    }
}
