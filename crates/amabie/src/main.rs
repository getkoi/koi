//! Standalone recovery turn — debug counterpart to yokai calling amabie.

use std::path::PathBuf;

use amabie::{repair_prompt, triage_prompt, RunRequest};
use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use tori::{
    AgentConnector, NativeAcpConnector, PermissionMode, ProgressEvent, PROGRESS_CHANNEL_CAP,
};

#[derive(Parser, Debug)]
#[command(name = "amabie", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Run one recovery turn (repair or triage).
    Run(RunArgs),
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ModeArg {
    Repair,
    Triage,
}

#[derive(Args, Debug)]
struct RunArgs {
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    #[arg(long, value_enum)]
    mode: ModeArg,

    /// Phase id (e.g. P3).
    #[arg(long)]
    phase: String,

    /// Comma-separated dirty paths (repair mode).
    #[arg(long, default_value = "")]
    dirty: String,

    /// Path to FEEDBACK.md (triage mode).
    #[arg(long)]
    feedback: Option<PathBuf>,

    #[arg(long, default_value = "claude")]
    agent: String,

    #[arg(long)]
    model: Option<String>,

    #[arg(long)]
    effort: Option<String>,
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Run(args) => run(args).await,
    }
}

async fn run(args: RunArgs) -> Result<()> {
    let (prompt, permission) = match args.mode {
        ModeArg::Repair => {
            let dirty: Vec<String> = args
                .dirty
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect();
            (
                repair_prompt(&args.phase, &dirty),
                PermissionMode::ApproveAll,
            )
        }
        ModeArg::Triage => {
            let fb = args
                .feedback
                .context("--feedback is required for triage mode")?;
            (
                triage_prompt(&args.phase, &fb),
                PermissionMode::ApproveReads,
            )
        }
    };

    println!(
        "amabie — {:?} · phase={}",
        match args.mode {
            ModeArg::Repair => "repair",
            ModeArg::Triage => "triage",
        },
        args.phase
    );

    let connector: Box<dyn AgentConnector> = Box::new(NativeAcpConnector);
    let (tx, mut rx) = tokio::sync::mpsc::channel(PROGRESS_CHANNEL_CAP);
    let printer = tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            if let ProgressEvent::AgentText(t) | ProgressEvent::Thought(t) = &event {
                print!("{t}");
            }
        }
    });

    let req = RunRequest {
        repo: args.repo,
        agent: args.agent,
        model: args.model,
        effort: args.effort,
        session_options: Default::default(),
        timeout: None,
        prompt,
        permission,
    };
    let (summary, _text) = amabie::run(req, connector.as_ref(), tx).await?;
    let _ = printer.await;

    if summary.is_error {
        eprintln!("✗ recovery turn completed with an agent error");
        std::process::exit(1);
    }
    println!("✓ recovery turn completed");
    Ok(())
}
