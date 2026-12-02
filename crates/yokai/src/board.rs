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
        let file = File::open(path).with_context(|| format!("unreadable {}", path.display()))?;
        let board: Self = serde_json::from_reader(std::io::BufReader::new(file))
            .with_context(|| format!("malformed {}", path.display()))?;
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

/// Serialize like the junji skill's `scripts/junji-tools.cjs` (pretty JSON, trailing newline); replace the file only after the entire edit succeeds.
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

    fn run_folder() -> (tempfile::TempDir, RunConfig) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("unused");
        cfg.working_folder = dir.path().join(".koi/run");
        fs::create_dir_all(&cfg.working_folder).unwrap();
        fs::write(cfg.context_path(), "## Verification bar\nbash check.sh\n").unwrap();
        (dir, cfg)
    }

    #[test]
    fn malformed_and_invalid_boards_are_reported_without_writes() {
        let (_dir, cfg) = run_folder();
        let path = cfg.working_folder.join("BOARD.json");
        assert_eq!(
            progress_path(&cfg.working_folder),
            cfg.working_folder.join("BACKLOG.md")
        );
        for (source, needle) in [
            ("{\"nextAction\": ", "malformed"),
            (r#"{"tasks":[]}"#, "nextAction"),
            (
                r#"{"nextAction":"/junji next","tasks":[{"id":"P0","status":"todo"}]}"#,
                "title",
            ),
            (
                r#"{"nextAction":"/junji next","tasks":[{"id":"P0","title":"A","status":"blocked"}]}"#,
                "blocked",
            ),
            (
                r#"{"nextAction":"/junji next","tasks":[{"id":"P0","title":"A","status":"todo","yokai":{"model-tier":"huge"}}]}"#,
                "huge",
            ),
            (
                r#"{"nextAction":"/junji next","tasks":[{"id":"Phase0","title":"A","status":"todo"}]}"#,
                "Invalid phase ID",
            ),
            (
                r#"{"nextAction":"/junji next","tasks":[{"id":"P0","title":"A","status":"todo"},{"id":"P0","title":"B","status":"todo"}]}"#,
                "duplicate",
            ),
        ] {
            fs::write(&path, source).unwrap();
            assert_eq!(progress_path(&cfg.working_folder), path);
            let err = format!("{:#}", backlog::parse(&path).unwrap_err());
            assert!(err.contains(needle), "{source}: {err}");
            assert!(set_status(&path, "P0", PhaseStatus::Building, false).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), source);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::write(&path, r#"{"nextAction":"/junji next","tasks":[]}"#).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
            if File::open(&path).is_err() {
                let err = format!("{:#}", backlog::parse(&path).unwrap_err());
                assert!(err.contains("unreadable"), "{err}");
            }
            fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        }
    }

    #[test]
    fn progress_edits_keep_order_unknown_fields_and_refuse_to_reopen_silently() {
        let (_dir, cfg) = run_folder();
        let path = cfg.working_folder.join("BOARD.json");
        let source = r#"{"tasks":[{"title":"A","id":"P0","status":"todo","z":1,"a":{"b":2}},{"id":"P1","title":"B","status":"todo"}],"nextAction":"/junji next","extra":"kept"}"#;
        fs::write(&path, source).unwrap();
        assert!(!set_status(&path, "P9", PhaseStatus::Building, false).unwrap());
        assert!(!backlog::unmark_done(&path, "P0").unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
        assert!(backlog::set_status(&path, "P0", PhaseStatus::Done).unwrap());
        let text = fs::read_to_string(&path).unwrap();
        let value: Value = serde_json::from_str(&text).unwrap();
        let keys: Vec<_> = value["tasks"][0]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect();
        assert_eq!(keys, ["title", "id", "status", "z", "a"]);
        assert!(text.find("\"tasks\"").unwrap() < text.find("\"extra\"").unwrap());
        assert_eq!(
            value["tasks"][1],
            json!({"id":"P1","title":"B","status":"todo"})
        );
        assert_eq!(value["nextAction"], "/junji next");
        let err = backlog::set_status(&path, "P0", PhaseStatus::Building).unwrap_err();
        assert!(err.to_string().contains("already done"), "{err}");
    }

    #[test]
    fn yaml_phase_overrides_conflict_and_checks_read_live_cards() {
        let (_dir, mut cfg) = run_folder();
        let path = cfg.working_folder.join("BOARD.json");
        fs::write(
            &path,
            r#"{"nextAction":"/junji next","tasks":[{"id":"P0","title":"A","status":"todo"}]}"#,
        )
        .unwrap();
        let yaml = cfg.working_folder.join("yokai.yml");
        fs::write(&yaml, "phases:\n  P0: {tier: high, reason: old}\n").unwrap();
        let err = load_project(&cfg.working_folder).unwrap_err().to_string();
        assert!(err.contains("YAML phase overrides"), "{err}");
        fs::remove_file(&yaml).unwrap();
        cfg.phases = load_project(&cfg.working_folder).unwrap().phases.unwrap();
        assert!(cfg.phases.is_empty());
        assert!(assessment::check(&cfg).is_err());
        assert!(assessment::check_phase(&cfg, "P0").is_err());
        // A card approved after startup is honoured without reloading the config.
        update(&path, |board| {
            board["tasks"][0]["yokai"] = json!({"model-tier": "low", "reason": "Rename only"});
            Ok(true)
        })
        .unwrap();
        assessment::check(&cfg).unwrap();
        assessment::check_phase(&cfg, "P0").unwrap();
        let mut phase = backlog::parse(&path).unwrap().remove(0);
        cfg.phases.insert(
            "P0".into(),
            PhaseOverride {
                tier: Some(ModelTier::Ultra),
                ..Default::default()
            },
        );
        cfg.apply_phase_override(&mut phase);
        assert_eq!(
            phase.tier,
            ModelTier::Low,
            "the card is the displayed and executed tier"
        );
        update(&path, |board| {
            board["tasks"][0]["yokai"]["reason"] = json!(" ");
            Ok(true)
        })
        .unwrap();
        assert!(assessment::check_phase(&cfg, "P0").is_err());
    }
}
