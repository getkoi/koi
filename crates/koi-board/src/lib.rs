//! The JSON board: `.koi/run/BOARD.json`, the ordered phase cards and the next action.
//!
//! One implementation for both binaries: `koi board status|move` (what agents and the junji
//! skill call) and yokai's progress edits. Every edit preserves fields outside the requested
//! change, key order included, and replaces the file only after the whole edit succeeds, under
//! an exclusive lock on the board's directory.

use anyhow::{bail, ensure, Context, Result};
use serde_json::{json, Map, Value};
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{ErrorKind, Write},
    path::{Path, PathBuf},
};

/// Where `koi board` looks when `--board` is omitted (relative to the working directory).
pub const DEFAULT_BOARD: &str = ".koi/run/BOARD.json";

/// The next action that lets `move` advance a phase.
pub const NEXT: &str = "/junji next";
/// The next action once every card is done.
pub const CONSOLIDATE: &str = "/junji consolidate";

/// Whether `path` names a JSON board (as opposed to a legacy `BACKLOG.md`).
pub fn is_board(path: &Path) -> bool {
    path.file_name().is_some_and(|s| s == "BOARD.json")
}

/// The active progress file in a working folder: `BOARD.json` when it exists, else `BACKLOG.md`.
pub fn progress_path(dir: &Path) -> PathBuf {
    let path = dir.join("BOARD.json");
    match path.symlink_metadata() {
        Err(e) if e.kind() == ErrorKind::NotFound => dir.join("BACKLOG.md"),
        _ => path,
    }
}

/// Refuse a working folder that holds both progress formats.
pub fn ensure_single_format(board: &Path) -> Result<()> {
    ensure!(
        !board.with_file_name("BACKLOG.md").try_exists()?,
        "Both BOARD.json and BACKLOG.md exist; choose the active progress file"
    );
    Ok(())
}

/// Hold an exclusive advisory lock for the board's directory while `f` runs.
fn locked<T>(path: &Path, f: impl FnOnce() -> Result<T>) -> Result<T> {
    let dir = path.parent().context("Missing board directory")?;
    #[cfg(unix)]
    let lock = File::open(dir)?;
    #[cfg(not(unix))]
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(".BOARD.json.lock"))?;
    lock.lock()?;
    f()
}

/// Write `value` as pretty JSON plus a trailing newline, keeping the file's permissions.
fn save(path: &Path, value: &Value) -> Result<()> {
    let dir = path.parent().context("Missing board directory")?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, value)?;
    tmp.write_all(b"\n")?;
    tmp.as_file()
        .set_permissions(fs::metadata(path)?.permissions())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(())
}

/// Locked read-modify-write of a board for callers that validate it themselves (yokai).
/// `check` runs on the locked path before parsing; `edit` returns whether to save.
pub fn update(
    path: &Path,
    check: impl FnOnce(&Path) -> Result<()>,
    edit: impl FnOnce(&mut Value) -> Result<bool>,
) -> Result<bool> {
    let path = path.canonicalize()?;
    locked(&path, || {
        check(&path)?;
        let mut value: Value = serde_json::from_reader(File::open(&path)?)?;
        if !edit(&mut value)? {
            return Ok(false);
        }
        save(&path, &value)?;
        Ok(true)
    })
}

/// A parsed board after the checks `status` and `move` share.
struct Loaded {
    value: Value,
    selected: Option<usize>,
}

impl Loaded {
    fn read(path: &Path) -> Result<Self> {
        ensure_single_format(path)?;
        let text = fs::read_to_string(path)?;
        let value: Value = serde_json::from_str(&text)?;
        let Some(tasks) = value.get("tasks").and_then(Value::as_array) else {
            bail!("Expected a tasks array");
        };
        if !value.get("nextAction").is_some_and(Value::is_string) {
            bail!("Missing nextAction");
        }
        let selected = selected_phase(tasks)?;
        Ok(Self { value, selected })
    }

    fn action(&self) -> &str {
        self.value["nextAction"].as_str().unwrap_or_default()
    }

    fn tasks(&self) -> &[Value] {
        self.value["tasks"].as_array().map_or(&[], Vec::as_slice)
    }
}

/// The in-progress card, else the first pending one. Validates IDs and statuses on the way.
fn selected_phase(tasks: &[Value]) -> Result<Option<usize>> {
    let mut ids = HashSet::new();
    let mut active = None;
    let mut pending = None;
    for (index, task) in tasks.iter().enumerate() {
        let Some(id) = task
            .as_object()
            .and_then(|t| t.get("id"))
            .and_then(Value::as_str)
        else {
            bail!("Missing phase ID");
        };
        ensure!(ids.insert(id), "Duplicate phase ID {id}");
        match task.get("status").and_then(Value::as_str) {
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

fn open(board: &Path) -> Result<PathBuf> {
    board
        .canonicalize()
        .with_context(|| format!("Opening {}", board.display()))
}

/// `koi board status`: progress, the ordered phase list, the next action and the selected card.
pub fn status(board: &Path) -> Result<Value> {
    let path = open(board)?;
    let loaded = Loaded::read(&path)?;
    let tasks = loaded.tasks();
    let field = |task: &Value, name: &str| task.get(name).cloned().unwrap_or(Value::Null);
    let phases: Vec<Value> = tasks
        .iter()
        .map(|t| json!({"id": field(t, "id"), "title": field(t, "title"), "status": field(t, "status")}))
        .collect();
    let completed = tasks.iter().filter(|t| t["status"] == "done").count();
    Ok(json!({
        "nextAction": loaded.action(),
        "completed": completed,
        "total": phases.len(),
        "phases": phases,
        "phase": loaded.selected.map_or(Value::Null, |i| tasks[i].clone()),
    }))
}

/// What one `move` call may do.
#[derive(Debug, Default, Clone)]
pub struct Move<'a> {
    /// Verified outcome; required (and only allowed) when sealing a phase.
    pub outcome: Option<&'a str>,
    /// The run already has human authorization for gated phases.
    pub allow_gated: bool,
}

/// `koi board move`: select the current phase and record one workflow step.
/// Returns `{"nextAction", "phase"}` with the moved card.
pub fn advance(board: &Path, request: &Move<'_>) -> Result<Value> {
    let path = open(board)?;
    locked(&path, || {
        let mut loaded = Loaded::read(&path)?;
        let action = loaded.action().to_string();
        ensure!(action == NEXT, "Board next action is {action}");
        let index = loaded.selected.context("No unfinished phase")?;
        let task = &loaded.tasks()[index];
        if let Some(gated) = task.get("gated") {
            let gated = gated.as_bool().context("Expected gated to be a boolean")?;
            ensure!(
                !gated || request.allow_gated,
                "Gated phase requires explicit authorization"
            );
        }
        let id = task["id"].as_str().unwrap_or_default();
        let next = match task["status"].as_str() {
            Some("todo") if has_saved_plan(&path, id)? => "building",
            Some("todo") => "planning",
            Some("planning") => "building",
            Some("building") => "sealing",
            Some("sealing") => "done",
            other => bail!("No transition from {}", json!(other)),
        };
        let mut outcome = None;
        if next == "done" {
            let text = request
                .outcome
                .context("Supply the verified outcome with --outcome")?;
            ensure!(!text.trim().is_empty(), "Outcome cannot be empty");
            outcome = Some(text);
        } else {
            ensure!(
                request.outcome.is_none(),
                "--outcome applies only when marking a phase done"
            );
        }
        let tasks = loaded.value["tasks"]
            .as_array_mut()
            .context("Expected a tasks array")?;
        let card: &mut Map<String, Value> =
            tasks[index].as_object_mut().context("Missing phase ID")?;
        if let Some(text) = outcome {
            card.insert("description".into(), json!(text));
        }
        card.insert("status".into(), json!(next));
        let card = Value::Object(card.clone());
        if tasks.iter().all(|t| t["status"] == "done") {
            loaded.value["nextAction"] = json!(CONSOLIDATE);
        }
        save(&path, &loaded.value)?;
        Ok(json!({"nextAction": loaded.value["nextAction"], "phase": card}))
    })
}

/// Whether exactly one `phases/phase-<N>-<slug>.md` file exists for phase `P<N>`.
fn has_saved_plan(board: &Path, phase: &str) -> Result<bool> {
    let number = phase.strip_prefix('P').and_then(|n| n.parse::<u32>().ok());
    let Some(number) = number else {
        bail!("Expected a numeric phase ID, got {phase}");
    };
    let dir = board.with_file_name("phases");
    let entries = match fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e).with_context(|| format!("Reading {}", dir.display())),
    };
    let mut found = false;
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(stem) = name
            .to_str()
            .and_then(|n| n.strip_prefix("phase-"))
            .and_then(|n| n.strip_suffix(".md"))
        else {
            continue;
        };
        let Some((digits, _)) = stem.split_once('-') else {
            continue;
        };
        if digits.parse::<u32>().ok() != Some(number) || !fs::metadata(entry.path())?.is_file() {
            continue;
        }
        ensure!(!found, "Multiple saved plans match {phase}");
        found = true;
    }
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(dir: &Path, value: &Value) -> PathBuf {
        let path = dir.join("BOARD.json");
        fs::write(&path, value.to_string()).unwrap();
        path
    }

    #[test]
    fn progress_path_prefers_an_existing_board() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(progress_path(dir.path()), dir.path().join("BACKLOG.md"));
        board(dir.path(), &json!({"nextAction": NEXT, "tasks": []}));
        assert_eq!(progress_path(dir.path()), dir.path().join("BOARD.json"));
        assert!(is_board(&progress_path(dir.path())));
    }

    #[test]
    fn update_skips_unchanged_boards_and_keeps_key_order() {
        let dir = tempfile::tempdir().unwrap();
        let source = r#"{"tasks":[{"title":"A","id":"P0","status":"todo","z":1}],"nextAction":"/junji next"}"#;
        let path = dir.path().join("BOARD.json");
        fs::write(&path, source).unwrap();
        assert!(!update(&path, |_| Ok(()), |_| Ok(false)).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
        assert!(update(
            &path,
            |_| Ok(()),
            |b| {
                b["tasks"][0]["status"] = json!("done");
                Ok(true)
            }
        )
        .unwrap());
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.ends_with("}\n"));
        assert!(text.find("\"title\"").unwrap() < text.find("\"id\"").unwrap());
        assert!(update(&path, |_| bail!("refused"), |_| Ok(true)).is_err());
    }

    #[test]
    fn a_stale_node_lock_file_does_not_block_moves() {
        let dir = tempfile::tempdir().unwrap();
        let path = board(
            dir.path(),
            &json!({"nextAction": NEXT, "tasks": [{"id": "P0", "status": "todo"}]}),
        );
        fs::write(dir.path().join("BOARD.json.move.lock"), "999999").unwrap();
        let out = advance(&path, &Move::default()).unwrap();
        assert_eq!(out["phase"]["status"], "planning");
    }

    #[test]
    fn concurrent_moves_take_one_step_each() {
        let dir = tempfile::tempdir().unwrap();
        let path = board(
            dir.path(),
            &json!({"nextAction": NEXT, "tasks": [{"id": "P0", "status": "todo"}]}),
        );
        let handles: Vec<_> = (0..2)
            .map(|_| {
                let path = path.clone();
                std::thread::spawn(move || advance(&path, &Move::default()).unwrap())
            })
            .collect();
        let mut statuses: Vec<String> = handles
            .into_iter()
            .map(|h| {
                h.join().unwrap()["phase"]["status"]
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .collect();
        statuses.sort();
        assert_eq!(statuses, ["building", "planning"]);
    }
}
