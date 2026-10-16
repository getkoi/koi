//! Standalone command surface; the driver shares its operation implementations.
use crate::{board, domain::PhaseStatus, operations, proposal, visibility};
use anyhow::{Context, Result};
use clap::{Parser, Subcommand, ValueEnum};
use std::path::{Path, PathBuf};

#[derive(Debug, Parser)]
#[command(
    name = "junji-board",
    version,
    about = "Validated local boards and optional Jira visibility"
)]
pub struct Cli {
    #[arg(long, global = true, default_value = ".koi/run")]
    pub working_folder: PathBuf,
    #[command(subcommand)]
    pub command: Command,
}
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create a new effort, preserving completed history.
    Init {
        #[arg(long)]
        title: String,
    },
    /// Read the authoritative board without writing files.
    Show,
    /// Regenerate the read-only Markdown summary.
    Render,
    /// Explicitly import a legacy backlog, retaining its original bytes.
    Migrate,
    /// Update execution bookkeeping without changing accepted scope or shape.
    Apply {
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        input: PathBuf,
    },
    /// Save or revise a draft split without creating executable cards.
    Propose {
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        input: PathBuf,
    },
    /// Display the pending backlog proposal and its review identity.
    ShowProposal,
    /// Materialize the exact backlog proposal accepted by the user.
    AcceptProposal {
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        proposal: String,
    },
    /// Discard a pending review and retain the accepted board.
    DiscardProposal {
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        proposal: String,
    },
    /// Update one card stage at the reviewed revision.
    Status {
        phase: String,
        #[arg(value_enum)]
        state: State,
        #[arg(long)]
        revision: u64,
    },
    /// Archive a completed effort and commit-addressed plan references.
    Consolidate {
        #[arg(long)]
        revision: u64,
        #[arg(long)]
        deliverable: String,
    },
    /// Manage optional external publication.
    Visibility(Box<visibility::commands::Args>),
}
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum State {
    Todo,
    Planning,
    Building,
    Sealing,
    Done,
}
impl From<State> for PhaseStatus {
    fn from(s: State) -> Self {
        match s {
            State::Todo => Self::Todo,
            State::Planning => Self::Planning,
            State::Building => Self::Building,
            State::Sealing => Self::Sealing,
            State::Done => Self::Done,
        }
    }
}
pub async fn run(cli: Cli) -> Result<()> {
    run_at(cli, &std::env::current_dir()?).await
}

pub async fn run_at(cli: Cli, repo: &Path) -> Result<()> {
    let wf = if cli.working_folder.is_absolute() {
        cli.working_folder
    } else {
        repo.join(cli.working_folder)
    };
    let b = match cli.command {
        Command::Init { title } => operations::init(&wf, &title)?,
        Command::Show => {
            println!(
                "{}",
                serde_json::to_string_pretty(&board::read(&board::path(&wf))?)?
            );
            return Ok(());
        }
        Command::Render => {
            let b = board::read(&board::path(&wf))?;
            board::render(&b, &wf)?;
            b
        }
        Command::Migrate => {
            board::migrate(&wf)?;
            board::read(&board::path(&wf))?
        }
        Command::Apply { revision, input } => {
            let patch = serde_json::from_slice(&std::fs::read(input)?)?;
            board::update(&wf, revision, |b| operations::apply_progress(b, &patch))?
        }
        Command::Propose { revision, input } => {
            let value: serde_json::Value = serde_json::from_slice(&std::fs::read(input)?)?;
            let input = if value.get("proposal").is_some() {
                let saved: proposal::Saved = serde_json::from_value(value)?;
                let current = board::read(&board::path(&wf))?;
                if saved.schema_version != 1
                    || saved.project_id != current.project_id
                    || saved.effort_id != current.active()?.id
                {
                    anyhow::bail!("proposal belongs to another project or effort");
                }
                saved.proposal
            } else {
                serde_json::from_value(value)?
            };
            let (b, saved) = proposal::propose(&wf, revision, input)?;
            print!("{}", proposal::render(&b, &saved)?);
            return Ok(());
        }
        Command::ShowProposal => {
            print!("{}", proposal::show(&wf)?);
            return Ok(());
        }
        Command::AcceptProposal { revision, proposal } => {
            proposal::accept(&wf, revision, &proposal)?
        }
        Command::DiscardProposal { revision, proposal } => {
            proposal::discard(&wf, revision, &proposal)?
        }
        Command::Status {
            phase,
            state,
            revision,
        } => operations::status(&wf, revision, &phase, state.into())?,
        Command::Consolidate {
            revision,
            deliverable,
        } => operations::consolidate(&wf, repo, revision, &deliverable)?,
        Command::Visibility(args) => {
            visibility::commands::run_at(&wf, *args, repo)
                .await
                .context(
                    "optional visibility operation failed; local execution remains independent",
                )?;
            return Ok(());
        }
    };
    println!(
        "{}",
        serde_json::json!({"revision":b.revision,"active_effort":b.active_effort})
    );
    Ok(())
}
