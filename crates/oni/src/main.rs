//! Run one coding-agent turn against an arbitrary task.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use oni::RunRequest;
use tokio::sync::mpsc::unbounded_channel;
use tori::{AgentConnector, NativeAcpConnector, PermissionMode, ProgressEvent};

#[derive(Parser, Debug)]
#[command(name = "oni", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Give a coding agent one task in one fresh turn.
    Run(RunArgs),
}

#[derive(Args, Debug)]
struct RunArgs {
    /// Repo the agent works in (defaults to the current dir).
    #[arg(long, default_value = ".")]
    repo: PathBuf,

    /// File whose contents are the task given to the agent.
    #[arg(long)]
    spec: PathBuf,

    /// Agent to drive (claude | cursor | opencode).
    #[arg(long, default_value = "claude")]
    agent: String,

    /// Model id (opaque); omit for the agent's default.
    #[arg(long)]
    model: Option<String>,

    /// Effort/reasoning level (opaque); omit for the agent's default.
    #[arg(long)]
    effort: Option<String>,

    /// How much the agent may do without a human.
    #[arg(long, value_enum, default_value_t = PermissionArg::ApproveAll)]
    permission: PermissionArg,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum PermissionArg {
    ApproveAll,
    ApproveReads,
    DenyAll,
}

impl From<PermissionArg> for PermissionMode {
    fn from(value: PermissionArg) -> Self {
        match value {
            PermissionArg::ApproveAll => PermissionMode::ApproveAll,
            PermissionArg::ApproveReads => PermissionMode::ApproveReads,
            PermissionArg::DenyAll => PermissionMode::DenyAll,
        }
    }
}

#[tokio::main]
async fn main() -> Result<()> {
    match Cli::parse().command {
        Command::Run(args) => run(args).await,
    }
}

async fn run(args: RunArgs) -> Result<()> {
    let task = std::fs::read_to_string(&args.spec)
        .with_context(|| format!("reading spec {}", args.spec.display()))?;
    let request = RunRequest {
        repo: args.repo,
        agent: args.agent,
        model: args.model,
        effort: args.effort,
        task,
        permission: args.permission.into(),
    };

    println!("oni — one turn, agent={}", request.agent);

    let connector: Box<dyn AgentConnector> = Box::new(NativeAcpConnector);
    let (tx, mut rx) = unbounded_channel::<ProgressEvent>();
    let printer = tokio::spawn(async move {
        while let Some(event) = rx.recv().await {
            print_event(event);
        }
    });

    let summary = oni::run(request, connector.as_ref(), tx).await?;
    let _ = printer.await;

    if summary.is_error {
        eprintln!("✗ turn completed with an agent error");
        std::process::exit(1);
    }

    let tokens = summary
        .tokens
        .map(|value| format!("{value} tok"))
        .unwrap_or_else(|| "—".into());
    println!("✓ turn completed · {tokens}");
    Ok(())
}

fn print_event(event: ProgressEvent) {
    match event {
        ProgressEvent::AgentText(text) | ProgressEvent::Thought(text) => {
            print!("{text}")
        }
        ProgressEvent::ToolCall { name, .. } => println!("  ⚙ {name}"),
        ProgressEvent::FileEdit { path } => println!("  ✎ {path}"),
        ProgressEvent::Model(model) => println!("  ⊙ model: {model}"),
        ProgressEvent::Usage { used, size } => {
            println!("  ▒ context {used}/{size} tok")
        }
        ProgressEvent::ContextWindow { size } => {
            println!("  ▒ context window {size} tok")
        }
        ProgressEvent::Notice(notice) => println!("  … {notice}"),
        ProgressEvent::Raw(raw) => println!("  ? {raw}"),
    }
}
