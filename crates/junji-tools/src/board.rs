use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use clap::{Args, Subcommand};
use serde_json::{Value, json};
use tempfile::NamedTempFile;

#[derive(Args)]
pub struct BoardArgs {
    #[arg(long, default_value = ".koi/run/BOARD.json")]
    board: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Show progress, the ordered phase list, the next action, and the full selected phase.
    Status,
    /// Select the current phase and record one workflow step per call.
    Move {
        /// Verified outcome to record when sealing a phase.
        #[arg(long)]
        outcome: Option<String>,
        /// Use only when the run already has human authorization.
        #[arg(long)]
        allow_gated: bool,
    },
}

fn selected_phase(tasks: &[Value]) -> Result<Option<usize>> {
    let mut ids = HashSet::new();
    let mut active = None;
    let mut pending = None;
    for (index, task) in tasks.iter().enumerate() {
        let id = task["id"].as_str().context("Missing phase ID")?;
        ensure!(ids.insert(id), "Duplicate phase ID {id}");
        match task["status"].as_str() {
            Some("todo") => {
                pending.get_or_insert(index);
            }
            Some("planning" | "building" | "sealing") => {
                ensure!(active.is_none(), "Multiple phases are in progress");
                active = Some(index);
            }
            Some("done") => {}
            _ => bail!("Unknown status on {id}"),
        }
    }
    Ok(active.or(pending))
}

fn lock_board(path: &Path) -> Result<File> {
    // Lock a stable object: atomic replacement changes the board's file identity.
    #[cfg(unix)]
    let lock = File::open(path.parent().context("Missing board directory")?)?;
    #[cfg(windows)]
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.with_added_extension("lock"))?;
    lock.lock()?;
    Ok(lock)
}

fn save_board(path: &Path, board: &Value) -> Result<()> {
    let mut temp = NamedTempFile::new_in(path.parent().context("Missing board directory")?)?;
    serde_json::to_writer_pretty(&mut temp, board)?;
    temp.write_all(b"\n")?;
    temp.as_file()
        .set_permissions(fs::metadata(path)?.permissions())?;
    temp.as_file().sync_all()?;
    temp.persist(path)?;
    Ok(())
}

fn has_saved_plan(board_path: &Path, phase: &str) -> Result<bool> {
    let number = phase
        .strip_prefix('P')
        .and_then(|id| id.parse::<u32>().ok())
        .with_context(|| format!("Expected a numeric phase ID, got {phase}"))?;
    let directory = board_path.with_file_name("phases");
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(error) => {
            return Err(error).with_context(|| format!("Reading {}", directory.display()));
        }
    };
    let mut found = false;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let id = name
            .to_str()
            .and_then(|s| {
                s.strip_suffix(".md")?
                    .strip_prefix("phase-")?
                    .split_once('-')
            })
            .and_then(|(digits, _)| digits.parse::<u32>().ok());
        if id == Some(number) && entry.path().metadata()?.is_file() {
            ensure!(!found, "Multiple saved plans match {phase}");
            found = true;
        }
    }
    Ok(found)
}

pub fn run(cli: BoardArgs) -> Result<Value> {
    let path = cli
        .board
        .canonicalize()
        .with_context(|| format!("Opening {}", cli.board.display()))?;
    let _lock = match cli.command {
        Command::Status => None,
        Command::Move { .. } => Some(lock_board(&path)?),
    };
    ensure!(
        !path.with_file_name("BACKLOG.md").try_exists()?,
        "Both BOARD.json and BACKLOG.md exist; choose the active progress file"
    );
    let mut board: Value = serde_json::from_reader(File::open(&path)?)?;
    let tasks = board["tasks"]
        .as_array()
        .context("Expected a tasks array")?;
    let action = board["nextAction"].as_str().context("Missing nextAction")?;
    let selected = selected_phase(tasks)?;
    let Command::Move {
        outcome,
        allow_gated,
    } = cli.command
    else {
        let mut phases = Vec::with_capacity(tasks.len());
        let mut completed = 0;
        for task in tasks {
            phases
                .push(json!({"id": task["id"], "title": task["title"], "status": task["status"]}));
            completed += usize::from(task["status"] == "done");
        }
        return Ok(json!({
            "nextAction": action,
            "completed": completed,
            "total": phases.len(),
            "phases": phases,
            "phase": selected.map(|i| &tasks[i])
        }));
    };
    ensure!(action == "/junji next", "Board next action is {action}");
    let index = selected.context("No unfinished phase")?;
    let task = &tasks[index];
    if let Some(gate) = task.get("gated") {
        ensure!(
            !gate.as_bool().context("Expected gated to be a boolean")? || allow_gated,
            "Gated phase requires explicit authorization"
        );
    }
    let next_status = match task["status"].as_str() {
        Some("todo")
            if has_saved_plan(&path, task["id"].as_str().context("Missing phase ID")?)? =>
        {
            "building"
        }
        Some("todo") => "planning",
        Some("planning") => "building",
        Some("building") => "sealing",
        Some("sealing") => "done",
        _ => bail!("No transition from {}", task["status"]),
    };
    if next_status == "done" {
        let summary = outcome.context("Supply the verified outcome with --outcome")?;
        ensure!(!summary.trim().is_empty(), "Outcome cannot be empty");
        board["tasks"][index]["description"] = Value::String(summary);
    } else {
        ensure!(
            outcome.is_none(),
            "--outcome applies only when marking a phase done"
        );
    }

    board["tasks"][index]["status"] = json!(next_status);
    if board["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .all(|task| task["status"] == "done")
    {
        board["nextAction"] = json!("/junji consolidate");
    }
    save_board(&path, &board)?;
    Ok(json!({"nextAction": board["nextAction"], "phase": board["tasks"][index]}))
}
