use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use clap::{Args, Parser, Subcommand, ValueEnum};
use eventsource_stream::Eventsource;
use futures_util::StreamExt;
use orihon::artifact::{
    apply_ignore, create_artifact, draft_bundle, import_asset, init_project, preview_ignore,
    promote_artifact, ArtifactArchetype, ArtifactId,
};
use orihon::catalog::CatalogManifest;
use orihon::feedback::FeedbackEvent;
use orihon::preflight::validate_path;
use orihon::server::{open_artifact, running_descriptor, serve_artifact, stop_artifact};

#[derive(Debug, Parser)]
#[command(
    name = "orihon",
    version,
    about = "Author and review local rich artifacts"
)]
struct Cli {
    /// Project root containing `.koi/`.
    #[arg(long, global = true, default_value = ".")]
    repo: PathBuf,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Create the `.koi/orihon/` project home.
    Init,
    /// Preview and optionally apply the disposable-draft ignore rule.
    Ignore(ConfirmArgs),
    /// Create a new constrained artifact bundle.
    New(NewArgs),
    /// Validate a constrained MDX artifact before opening it.
    Check(CheckArgs),
    /// Copy a file into an artifact's local assets.
    Import(ImportArgs),
    /// Move a complete draft bundle to a selected durable location.
    Promote(PromoteArgs),
    /// Start or reuse the artifact's local reader.
    Open(OpenArgs),
    /// Stop an artifact's local reader.
    Stop(IdArgs),
    /// Read submitted feedback, optionally waiting for one new batch.
    Feedback(FeedbackArgs),
    /// Stream submitted feedback batches as JSONL.
    Watch(WatchArgs),
    /// Print the generated component catalog.
    Catalog(CatalogArgs),
    /// Reply to a submitted comment in the open artifact.
    Reply(ReplyArgs),
    /// Internal background service entry point.
    #[command(hide = true)]
    Serve(IdArgs),
}

#[derive(Args, Debug)]
struct ConfirmArgs {
    /// Apply the displayed change without an interactive confirmation.
    #[arg(long)]
    yes: bool,
}

#[derive(Args, Debug)]
struct IdArgs {
    /// Artifact ID below the draft workspace.
    id: String,
}

#[derive(Args, Debug)]
struct NewArgs {
    /// Immutable artifact ID.
    id: String,
    /// Guided artifact shape.
    #[arg(long, value_enum)]
    archetype: ArchetypeArg,
    /// Human-readable title. Defaults to the ID with spaces.
    #[arg(long)]
    title: Option<String>,
    /// Immediately move the complete bundle to a selected durable directory.
    #[arg(long)]
    durable: bool,
    /// Durable parent directory; requires `--durable`.
    #[arg(long, requires = "durable")]
    destination: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum ArchetypeArg {
    Proposal,
    QuestionDeepDive,
    PlanReview,
    PrWalkthrough,
    ResearchBrief,
    Freeform,
}

impl From<ArchetypeArg> for ArtifactArchetype {
    fn from(value: ArchetypeArg) -> Self {
        match value {
            ArchetypeArg::Proposal => Self::Proposal,
            ArchetypeArg::QuestionDeepDive => Self::QuestionDeepDive,
            ArchetypeArg::PlanReview => Self::PlanReview,
            ArchetypeArg::PrWalkthrough => Self::PrWalkthrough,
            ArchetypeArg::ResearchBrief => Self::ResearchBrief,
            ArchetypeArg::Freeform => Self::Freeform,
        }
    }
}

#[derive(Args, Debug)]
struct ImportArgs {
    /// Draft artifact ID.
    id: String,
    /// Existing file to copy.
    file: PathBuf,
}

#[derive(Args, Debug)]
struct PromoteArgs {
    /// Draft artifact ID.
    id: String,
    /// Selected durable parent directory.
    #[arg(long)]
    destination: Option<PathBuf>,
}

#[derive(Args, Debug)]
struct OpenArgs {
    /// Draft artifact ID.
    id: String,
    /// Start the service without launching a browser.
    #[arg(long)]
    no_browser: bool,
}

#[derive(Args, Debug)]
struct FeedbackArgs {
    /// Draft artifact ID.
    id: String,
    /// Return events strictly after this sequence.
    #[arg(long, default_value_t = 0)]
    since: u64,
    /// Wait at most this duration for the first new submitted batch.
    #[arg(long, value_parser = humantime::parse_duration)]
    wait: Option<Duration>,
    /// Feedback output shape.
    #[arg(long, value_enum, default_value_t = FeedbackFormat::Jsonl)]
    format: FeedbackFormat,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum FeedbackFormat {
    Jsonl,
}

#[derive(Args, Debug)]
struct WatchArgs {
    /// Draft artifact ID.
    id: String,
    /// Resume strictly after this submitted feedback sequence.
    #[arg(long, default_value_t = 0)]
    since: u64,
}

#[derive(Args, Debug)]
struct CheckArgs {
    /// Artifact bundle directory or its artifact.mdx file.
    path: PathBuf,
    /// Diagnostic output shape.
    #[arg(long, value_enum, default_value_t = CheckFormat::Human)]
    format: CheckFormat,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CheckFormat {
    Human,
    Json,
}

#[derive(Args, Debug)]
struct CatalogArgs {
    /// Catalog output shape.
    #[arg(long, value_enum, default_value_t = CatalogFormat::Markdown)]
    format: CatalogFormat,
    /// Open the native catalog gallery in a local reader.
    #[arg(long)]
    open: bool,
    /// Start the gallery service without launching a browser.
    #[arg(long, requires = "open")]
    no_browser: bool,
}

#[derive(Args, Debug)]
struct ReplyArgs {
    /// Draft artifact ID.
    id: String,
    /// Submitted comment identifier to answer.
    #[arg(long)]
    to: String,
    /// Reply body shown in the artifact thread.
    #[arg(long)]
    body: String,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
enum CatalogFormat {
    Markdown,
    Json,
}

#[tokio::main]
async fn main() -> Result<ExitCode> {
    let catalog = CatalogManifest::from_embedded()?;
    let cli = Cli::parse();
    let repo = cli.repo;
    match cli.command {
        Command::Init => {
            let outcome = init_project(&repo)?;
            println!(
                "{} {}",
                if outcome.created { "created" } else { "exists" },
                repo.join(orihon::artifact::ORIHON_HOME).display()
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Ignore(arguments) => {
            let preview = preview_ignore(&repo)?;
            if preview.added_line.is_none() {
                println!("draft workspace is already ignored");
                return Ok(ExitCode::SUCCESS);
            }
            println!(
                "--- {}\n+++ {}\n+{}",
                preview.path.display(),
                preview.path.display(),
                preview.added_line.as_deref().unwrap_or_default()
            );
            if arguments.yes || confirm("Apply this .gitignore change?")? {
                apply_ignore(&preview)?;
                println!("updated {}", preview.path.display());
                Ok(ExitCode::SUCCESS)
            } else {
                println!("no changes applied");
                Ok(ExitCode::SUCCESS)
            }
        }
        Command::New(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            init_project(&repo)?;
            let title = arguments
                .title
                .unwrap_or_else(|| title_from_id(id.as_str()));
            let bundle = create_artifact(&repo, &id, arguments.archetype.into(), &title)?;
            if arguments.durable {
                let destination = selected_destination(arguments.destination)?;
                let promoted = promote_artifact(&bundle, &destination)?;
                println!("created {}", promoted.display());
            } else {
                println!("created {}", bundle.root.display());
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Check(arguments) => {
            let diagnostics = validate_path(&arguments.path, &catalog)?;
            match arguments.format {
                CheckFormat::Human => {
                    for diagnostic in &diagnostics {
                        eprintln!(
                            "{}:{}:{} [{}] {}",
                            diagnostic.path,
                            diagnostic.line,
                            diagnostic.column,
                            diagnostic.rule,
                            diagnostic.message
                        );
                    }
                }
                CheckFormat::Json => println!("{}", serde_json::to_string_pretty(&diagnostics)?),
            }
            Ok(if diagnostics.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        Command::Import(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            let imported = import_asset(&draft_bundle(&repo, &id), &arguments.file)?;
            println!("imported {}", imported.display());
            Ok(ExitCode::SUCCESS)
        }
        Command::Promote(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            let destination = selected_destination(arguments.destination)?;
            let _ = stop_artifact(&repo, &id).await?;
            let promoted = promote_artifact(&draft_bundle(&repo, &id), &destination)?;
            println!("promoted {}", promoted.display());
            Ok(ExitCode::SUCCESS)
        }
        Command::Open(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            let result = open_artifact(&repo, &id).await?;
            if !arguments.no_browser {
                open::that(&result.url)
                    .with_context(|| format!("failed to open browser at {}", result.url))?;
            }
            println!(
                "{} {}",
                if result.reused { "reused" } else { "opened" },
                result.url
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Stop(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            println!(
                "{}",
                if stop_artifact(&repo, &id).await? {
                    "stopped"
                } else {
                    "not running"
                }
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Feedback(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            let mut events = fetch_feedback(&repo, &id, arguments.since).await?;
            if events.is_empty() {
                if let Some(wait) = arguments.wait {
                    if let Some(event) =
                        wait_for_feedback(&repo, &id, arguments.since, wait).await?
                    {
                        events.push(event);
                    }
                }
            }
            match arguments.format {
                FeedbackFormat::Jsonl => print_feedback(&events)?,
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Watch(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            watch_feedback(&repo, &id, arguments.since).await?;
            Ok(ExitCode::SUCCESS)
        }
        Command::Catalog(arguments) => {
            if arguments.open {
                init_project(&repo)?;
                let id = ArtifactId::parse("catalog-gallery")?;
                if !draft_bundle(&repo, &id).root.exists() {
                    create_artifact(
                        &repo,
                        &id,
                        ArtifactArchetype::Freeform,
                        "Orihon catalog gallery",
                    )?;
                }
                let result = open_artifact(&repo, &id).await?;
                let url = result.url.replacen("/?", "/gallery?", 1);
                if !arguments.no_browser {
                    open::that(&url).with_context(|| format!("failed to open browser at {url}"))?;
                }
                println!("{} {url}", if result.reused { "reused" } else { "opened" });
                return Ok(ExitCode::SUCCESS);
            }
            match arguments.format {
                CatalogFormat::Markdown => print!(
                    "{}",
                    include_str!("../../../skills/orihon/references/catalog.md")
                ),
                CatalogFormat::Json => println!("{}", serde_json::to_string_pretty(&catalog)?),
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::Reply(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            let comment_id = uuid::Uuid::parse_str(&arguments.to)
                .with_context(|| format!("invalid comment id {}", arguments.to))?;
            let descriptor = running_descriptor(&repo, &id).await?;
            let response = reqwest::Client::new()
                .post(format!(
                    "http://127.0.0.1:{}/v1/artifacts/{}/replies",
                    descriptor.port,
                    id.as_str()
                ))
                .json(&serde_json::json!({
                    "comment_id": comment_id,
                    "body": arguments.body,
                }))
                .send()
                .await?
                .error_for_status()?;
            println!("{}", response.text().await?);
            Ok(ExitCode::SUCCESS)
        }
        Command::Serve(arguments) => {
            let id = ArtifactId::parse(arguments.id)?;
            serve_artifact(&repo, &id).await?;
            Ok(ExitCode::SUCCESS)
        }
    }
}

async fn fetch_feedback(repo: &Path, id: &ArtifactId, since: u64) -> Result<Vec<FeedbackEvent>> {
    let descriptor = running_descriptor(repo, id).await?;
    Ok(reqwest::Client::new()
        .get(format!(
            "http://127.0.0.1:{}/v1/artifacts/{}/feedback?since={since}",
            descriptor.port,
            id.as_str()
        ))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

async fn wait_for_feedback(
    repo: &Path,
    id: &ArtifactId,
    since: u64,
    wait: Duration,
) -> Result<Option<FeedbackEvent>> {
    let descriptor = running_descriptor(repo, id).await?;
    let response = reqwest::Client::new()
        .get(format!(
            "http://127.0.0.1:{}/v1/artifacts/{}/events",
            descriptor.port,
            id.as_str()
        ))
        .header("last-event-id", since.to_string())
        .send()
        .await?
        .error_for_status()?;
    let mut stream = response.bytes_stream().eventsource();
    let receive = async {
        while let Some(event) = stream.next().await {
            let event = event?;
            if event.event == "feedback_submitted" || event.event == "agent_replied" {
                return Ok::<_, anyhow::Error>(Some(serde_json::from_str::<FeedbackEvent>(
                    &event.data,
                )?));
            }
        }
        Ok(None)
    };
    match tokio::time::timeout(wait, receive).await {
        Ok(result) => Ok(result?),
        Err(_) => Ok(None),
    }
}

async fn watch_feedback(repo: &Path, id: &ArtifactId, mut since: u64) -> Result<()> {
    loop {
        let descriptor = running_descriptor(repo, id).await?;
        let response = reqwest::Client::new()
            .get(format!(
                "http://127.0.0.1:{}/v1/artifacts/{}/events",
                descriptor.port,
                id.as_str()
            ))
            .header("last-event-id", since.to_string())
            .send()
            .await?
            .error_for_status()?;
        let mut stream = response.bytes_stream().eventsource();
        loop {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => return Ok(()),
                next = stream.next() => {
                    let Some(next) = next else { break };
                    let event = next?;
                    if event.event == "feedback_submitted"
                        || event.event == "agent_replied"
                        || event.event == "comment_resolved"
                    {
                        let feedback: FeedbackEvent = serde_json::from_str(&event.data)?;
                        since = feedback.seq();
                        print_feedback(&[feedback])?;
                    } else if event.event == "server_stopping" {
                        return Ok(());
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

fn print_feedback(events: &[FeedbackEvent]) -> Result<()> {
    for event in events {
        print!("{}", event.to_json_line()?);
    }
    io::stdout().flush()?;
    Ok(())
}

fn confirm(prompt: &str) -> Result<bool> {
    if !io::stdin().is_terminal() {
        bail!("confirmation requires a terminal; pass --yes after reviewing the diff");
    }
    print!("{prompt} [y/N] ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    Ok(matches!(
        answer.trim().to_ascii_lowercase().as_str(),
        "y" | "yes"
    ))
}

fn selected_destination(destination: Option<PathBuf>) -> Result<PathBuf> {
    if let Some(destination) = destination {
        return Ok(destination);
    }
    if !io::stdin().is_terminal() {
        bail!("a durable destination is required; pass --destination <path>");
    }
    print!("Durable parent directory: ");
    io::stdout().flush()?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer)?;
    let answer = answer.trim();
    if answer.is_empty() {
        bail!("durable destination cannot be empty");
    }
    Ok(Path::new(answer).to_path_buf())
}

fn title_from_id(id: &str) -> String {
    let mut words = id.split('-');
    let Some(first) = words.next() else {
        return id.to_owned();
    };
    let mut title = capitalize(first);
    for word in words {
        title.push(' ');
        title.push_str(word);
    }
    title
}

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}
