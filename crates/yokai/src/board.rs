//! JSON board adapter. Preserve every field outside the requested edit.
use crate::{
    config::PhaseOverride,
    domain::{ModelTier, Phase, PhaseStatus},
};
use anyhow::{bail, ensure, Context, Result};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
};

pub(crate) fn is_board(path: &Path) -> bool {
    path.file_name().is_some_and(|s| s == "BOARD.json")
}

pub fn progress_path(dir: &Path) -> PathBuf {
    let path = dir.join("BOARD.json");
    match path.symlink_metadata() {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => dir.join("BACKLOG.md"),
        _ => path,
    }
}

#[derive(Deserialize)]
pub(crate) struct Board {
    #[serde(rename = "nextAction")]
    pub action: String,
    pub tasks: Vec<Card>,
}
#[derive(Deserialize)]
pub(crate) struct Card {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    status: PhaseStatus,
    #[serde(default)]
    gated: bool,
    #[serde(default)]
    yokai: Choice,
}
#[derive(Default, Deserialize)]
struct Choice {
    #[serde(rename = "model-tier")]
    tier: Option<ModelTier>,
    reason: Option<String>,
}

impl Card {
    pub fn phase(&self) -> Phase {
        Phase {
            id: self.id.clone(),
            title: self.title.clone(),
            status: self.status,
            gated: self.gated,
            tier: self.yokai.tier.unwrap_or_default(),
        }
    }
}

impl Board {
    pub fn read(path: &Path) -> Result<Self> {
        ensure!(
            !path.with_file_name("BACKLOG.md").try_exists()?,
            "Both BOARD.json and BACKLOG.md exist; choose the active progress file"
        );
        let board: Self = serde_json::from_reader(File::open(path)?)
            .with_context(|| format!("reading {}", path.display()))?;
        let mut ids = BTreeSet::new();
        for task in &board.tasks {
            ensure!(
                task.id
                    .strip_prefix('P')
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())),
                "Invalid phase ID {}",
                task.id
            );
            ensure!(ids.insert(&task.id), "duplicate phase ID {}", task.id);
        }
        Ok(board)
    }

    pub fn choices(&self) -> BTreeMap<String, PhaseOverride> {
        self.tasks
            .iter()
            .filter(|t| t.yokai.tier.is_some() || t.yokai.reason.is_some())
            .map(|t| {
                (
                    t.id.clone(),
                    PhaseOverride {
                        tier: t.yokai.tier,
                        reason: t.yokai.reason.clone(),
                        ..Default::default()
                    },
                )
            })
            .collect()
    }
}

/// Serialize with junji-tools writers; replace the file only after the entire edit succeeds.
pub(crate) fn update(path: &Path, edit: impl FnOnce(&mut Value) -> Result<bool>) -> Result<bool> {
    let path = path.canonicalize()?;
    let dir = path.parent().context("Missing board directory")?;
    #[cfg(unix)]
    let lock = File::open(dir)?;
    #[cfg(windows)]
    let lock = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.with_added_extension("lock"))?;
    lock.lock()?;
    Board::read(&path)?;
    let mut value: Value = serde_json::from_reader(File::open(&path)?)?;
    if !edit(&mut value)? {
        return Ok(false);
    }
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut tmp, &value)?;
    tmp.write_all(b"\n")?;
    tmp.as_file()
        .set_permissions(fs::metadata(&path)?.permissions())?;
    tmp.as_file().sync_all()?;
    tmp.persist(path)?;
    Ok(true)
}

pub(crate) fn set_status(
    path: &Path,
    id: &str,
    status: PhaseStatus,
    only_done: bool,
) -> Result<bool> {
    update(path, |board| {
        let tasks = board["tasks"].as_array_mut().context("Missing tasks")?;
        let Some(task) = tasks.iter_mut().find(|t| t["id"] == id) else {
            return Ok(false);
        };
        if only_done && task["status"] != "done" {
            return Ok(false);
        }
        if !only_done && task["status"] == "done" && status != PhaseStatus::Done {
            bail!("Phase {id} is already done");
        }
        task["status"] = json!(status);
        board["nextAction"] = if tasks.iter().all(|t| t["status"] == "done") {
            json!("/junji consolidate")
        } else {
            json!("/junji next")
        };
        Ok(true)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assessment, backlog,
        config::{load_project, RunConfig},
    };
    #[test]
    fn reviewed_board_survives_execution_and_recovery() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("unused");
        cfg.working_folder = dir.path().join(".koi/run");
        fs::create_dir_all(&cfg.working_folder).unwrap();
        fs::write(cfg.context_path(), "## Verification bar\nbash check.sh\n").unwrap();
        let path = cfg.working_folder.join("BOARD.json");
        fs::write(&path, json!({"nextAction":"/junji next","tasks":[{"id":"P0","status":"todo","title":"Review","description":"Keep scope","gated":true,"yokai":{"extra":true}}]}).to_string()).unwrap();
        let sources = assessment::capture(&cfg).unwrap();
        assert!(sources["P0"].contains("Keep scope"));
        let choice = PhaseOverride {
            tier: Some(ModelTier::High),
            reason: Some("Cross-module checks".into()),
            ..Default::default()
        };
        assessment::record(&cfg, &sources, BTreeMap::from([("P0".into(), choice)])).unwrap();
        cfg.phases = load_project(&cfg.working_folder).unwrap().phases.unwrap();
        assessment::check(&cfg).unwrap();
        let phase = backlog::parse(&path).unwrap().remove(0);
        assert!(phase.gated);
        assert_eq!(phase.tier, ModelTier::High);
        assert!(backlog::set_status(&path, "P0", PhaseStatus::Done).unwrap());
        assert_eq!(Board::read(&path).unwrap().action, "/junji consolidate");
        assert!(backlog::unmark_done(&path, "P0").unwrap());
        assert!(!backlog::unmark_done(&path, "P0").unwrap());
        let board: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(board["tasks"][0]["yokai"]["extra"], true);
        assert_eq!(board["tasks"][0]["status"], "todo");
        assert_eq!(board["nextAction"], "/junji next");
        fs::write(cfg.working_folder.join("BACKLOG.md"), "# also here").unwrap();
        assert!(backlog::parse(&path).is_err());
    }
}
