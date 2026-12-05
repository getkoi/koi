//! Reviewed phase execution choices, kept outside Junji's Markdown documents.

use crate::{
    backlog,
    config::{PhaseOverride, RunConfig},
    domain::PhaseStatus,
    gate_review, settings,
};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{0}")]
    Invalid(String),
    #[error(transparent)]
    Board(#[from] anyhow::Error),
    #[error(transparent)]
    Settings(#[from] settings::Error),
    #[error(transparent)]
    Gate(#[from] gate_review::Error),
    #[error(transparent)]
    Yaml(#[from] serde_yaml::Error),
}

fn read(path: PathBuf) -> Result<String, Error> {
    std::fs::read_to_string(&path).map_err(|source| Error::Io { path, source })
}

/// Assessment inputs exclude status-only progress, plan outcomes and carry-forward.
/// Capture scope for an explicit assessment review, not a durable runtime approval receipt.
pub fn capture(cfg: &RunConfig) -> Result<BTreeMap<String, String>, Error> {
    let path = cfg.backlog_path();
    let bar = gate_review::verification_bar(&read(cfg.context_path())?)?;
    let mut blocks = BTreeMap::<String, String>::new();
    let phases = if crate::board::is_board(&path) {
        let board = crate::board::Board::read(&path)?;
        for card in &board.tasks {
            blocks.insert(
                card.id.clone(),
                format!(
                    "{}\ngated={}\n{}",
                    card.title,
                    card.phase().gated,
                    card.description
                ),
            );
        }
        board.tasks.iter().map(|c| c.phase()).collect()
    } else {
        let text = read(path)?;
        let mut current = None;
        for line in text.lines() {
            if let Some(phase) = backlog::parse_str(line).first() {
                if blocks.contains_key(&phase.id) {
                    return Err(Error::Invalid(format!("duplicate phase ID {}", phase.id)));
                }
                blocks.insert(
                    phase.id.clone(),
                    format!("{}\ngated={}\n{:?}\n", phase.title, phase.gated, phase.tier),
                );
                current = Some(phase.id.clone());
            } else if line.trim_start().starts_with("# ")
                || line.trim_start().starts_with("## ")
                || line.trim_start().starts_with("### ")
            {
                current = None;
            } else if let Some(block) = current.as_ref().and_then(|id| blocks.get_mut(id)) {
                block.push_str(line.trim_end());
                block.push('\n');
            }
        }
        backlog::parse_str(&text)
    };
    let mut sources = BTreeMap::new();
    for phase in phases
        .iter()
        .filter(|phase| phase.status != PhaseStatus::Done)
    {
        let block = blocks
            .get(&phase.id)
            .ok_or_else(|| Error::Invalid(format!("missing scope for {}", phase.id)))?;
        let mut scope = format!("{}\n\n{}", block.trim_end(), bar);
        if let Some(path) = crate::acts::existing_phase_plan(cfg, phase)
            .map_err(|e| Error::Invalid(e.to_string()))?
        {
            let plan = read(path)?;
            let mut lines = plan
                .lines()
                .skip_while(|line| line.trim() != "## Goal & scope");
            if lines.next().is_some() {
                let goal = lines
                    .take_while(|line| !line.starts_with("## "))
                    .collect::<Vec<_>>()
                    .join("\n");
                scope.push_str("\n\nGoal & scope:\n");
                scope.push_str(goal.trim());
            }
        }
        sources.insert(phase.id.clone(), scope);
    }
    Ok(sources)
}

fn validate_choice(id: &str, choice: &PhaseOverride) -> Result<(), Error> {
    if choice.tier.is_none() || choice.reason.as_deref().is_none_or(|s| s.trim().is_empty()) {
        return Err(Error::Invalid(format!(
            "{id} needs a tier and a concrete assessment reason"
        )));
    }
    Ok(())
}

/// Whether unfinished phases need a reviewed tier. With one model for every tier
/// the choice changes nothing, so it is neither asked for nor required; a phase
/// then runs on the default tier.
pub fn required(cfg: &RunConfig) -> bool {
    !cfg.tiers.is_uniform()
}

pub fn check(cfg: &RunConfig) -> Result<(), Error> {
    let known = backlog::parse(&cfg.backlog_path())?;
    let mut seen = std::collections::BTreeSet::new();
    for phase in &known {
        if !seen.insert(&phase.id) {
            return Err(Error::Invalid(format!("duplicate phase ID {}", phase.id)));
        }
    }
    let path = cfg.backlog_path();
    let board_choices;
    let choices = if crate::board::is_board(&path) {
        board_choices = crate::board::Board::read(&path)?.choices();
        &board_choices
    } else {
        &cfg.phases
    };
    for id in choices.keys() {
        if !known.iter().any(|phase| &phase.id == id) {
            return Err(Error::Invalid(format!(
                "orphaned phase override {id}; reconcile with `yokai`"
            )));
        }
    }
    if !required(cfg) {
        return Ok(());
    }
    for phase in known
        .iter()
        .filter(|phase| phase.status != PhaseStatus::Done)
    {
        check_choice(choices, &phase.id)?;
    }
    Ok(())
}

/// Recheck the next phase before spending an agent turn, including during a long-running loop.
pub fn check_phase(cfg: &RunConfig, id: &str) -> Result<(), Error> {
    let phases = backlog::parse(&cfg.backlog_path())?;
    if !phases
        .iter()
        .any(|phase| phase.id == id && phase.status != PhaseStatus::Done)
    {
        return Err(Error::Invalid(format!("phase {id} is not unfinished")));
    }
    if !required(cfg) {
        return Ok(());
    }
    let path = cfg.backlog_path();
    if crate::board::is_board(&path) {
        return check_choice(&crate::board::Board::read(&path)?.choices(), id);
    }
    check_choice(&cfg.phases, id)
}

fn check_choice(choices: &BTreeMap<String, PhaseOverride>, id: &str) -> Result<(), Error> {
    let choice = choices.get(id).ok_or_else(|| {
        Error::Invalid(format!(
            "{id} has no phase assessment — use /yokai assess or interactive `yokai`"
        ))
    })?;
    validate_choice(id, choice)
}

/// Persist only after human review. Compare inputs again to avoid approving an obsolete proposal.
pub fn record(
    cfg: &RunConfig,
    expected: &BTreeMap<String, String>,
    choices: BTreeMap<String, PhaseOverride>,
) -> Result<(), Error> {
    if capture(cfg)? != *expected {
        return Err(Error::Invalid(
            "phase scope changed during assessment; review again".into(),
        ));
    }
    if choices.keys().ne(expected.keys()) {
        return Err(Error::Invalid(
            "assessment must cover exactly the unfinished phase IDs".into(),
        ));
    }
    for (id, choice) in &choices {
        validate_choice(id, choice)?;
    }
    let board_path = cfg.backlog_path();
    if crate::board::is_board(&board_path) {
        crate::board::update(&board_path, |board| {
            anyhow::ensure!(
                capture(cfg)? == *expected,
                "phase scope changed during assessment; review again"
            );
            let existing = crate::board::Board::read(&board_path)?.choices();
            for (id, choice) in &choices {
                let previous = cfg.phases.get(id);
                anyhow::ensure!(
                    existing.get(id).map(|c| (&c.tier, &c.reason))
                        == previous.map(|c| (&c.tier, &c.reason)),
                    "phase assessment changed during review for {id}"
                );
                let task = board["tasks"]
                    .as_array_mut()
                    .and_then(|tasks| tasks.iter_mut().find(|t| t["id"] == *id))
                    .ok_or_else(|| anyhow::anyhow!("missing phase {id}"))?;
                task["yokai"]["model-tier"] = serde_json::to_value(choice.tier)?;
                task["yokai"]["reason"] = serde_json::to_value(&choice.reason)?;
            }
            Ok(true)
        })?;
        return Ok(());
    }
    let path = crate::config::project_config_path(&cfg.working_folder);
    let mut value =
        settings::read(&path)?.unwrap_or(serde_yaml::Value::Mapping(Default::default()));
    settings::validate(&path, &value)?;
    let known = backlog::parse(&cfg.backlog_path())?;
    let mut entries = value
        .get("phases")
        .and_then(serde_yaml::Value::as_mapping)
        .cloned()
        .unwrap_or_default();
    entries.retain(|key, _| {
        key.as_str()
            .is_some_and(|id| known.iter().any(|p| p.id == id))
    });
    for (id, choice) in choices {
        entries.insert(serde_yaml::Value::String(id), serde_yaml::to_value(choice)?);
    }
    value["phases"] = serde_yaml::Value::Mapping(entries);
    settings::validate(&path, &value)?;
    settings::write(&path, &value)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{domain::PhaseStatus, ModelTier};

    fn fixture() -> (tempfile::TempDir, RunConfig) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("claude");
        // Distinct tiers: with one model for every tier no choice is required.
        cfg.tiers = cfg.tiers.with_distinct_high();
        cfg.repo = dir.path().into();
        cfg.working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&cfg.working_folder).unwrap();
        std::fs::write(
            cfg.backlog_path(),
            "### [todo] P0 - Change parser\nHandle empty input.\n\n## Carry-forward\nOld note\n",
        )
        .unwrap();
        std::fs::write(
            cfg.context_path(),
            "## Verification bar\ncargo test\n## Notes\nOld note\n",
        )
        .unwrap();
        (dir, cfg)
    }

    fn choice() -> PhaseOverride {
        PhaseOverride {
            tier: Some(ModelTier::High),
            strategy: None,
            reason: Some("Parser invariant across input forms".into()),
            reviewed_sha256: None,
        }
    }

    fn approve(cfg: &mut RunConfig) {
        record(
            cfg,
            &capture(cfg).unwrap(),
            BTreeMap::from([("P0".into(), choice())]),
        )
        .unwrap();
        cfg.phases = crate::config::load_project(&cfg.working_folder)
            .unwrap()
            .phases
            .unwrap();
    }

    #[test]
    fn complete_skill_assessments_are_authoritative_without_fingerprints() {
        let (_dir, mut cfg) = fixture();
        assert!(check(&cfg).is_err());
        cfg.phases.insert("P0".into(), choice());
        check(&cfg).unwrap();
        let approved = cfg.phases.clone();
        backlog::set_status(&cfg.backlog_path(), "P0", PhaseStatus::Building).unwrap();
        let text = std::fs::read_to_string(cfg.backlog_path()).unwrap();
        std::fs::write(
            cfg.backlog_path(),
            text.replace("Old note", "New carry-forward"),
        )
        .unwrap();
        check(&cfg).unwrap();
        cfg.phases.get_mut("P0").unwrap().tier = Some(ModelTier::Low);
        check(&cfg).unwrap();
        cfg.phases = approved;
        std::fs::write(
            cfg.backlog_path(),
            text.replace("empty input", "nested input"),
        )
        .unwrap();
        check(&cfg).unwrap();
        cfg.phases.get_mut("P0").unwrap().reviewed_sha256 = Some("legacy-stale-hash".into());
        check(&cfg).unwrap();
        cfg.phases.get_mut("P0").unwrap().reason = None;
        assert!(check(&cfg).is_err());
    }

    #[test]
    fn new_phases_need_choices_but_plan_edits_do_not_invalidate_existing_choices() {
        let (_dir, mut cfg) = fixture();
        let plans = cfg.working_folder.join("phases");
        std::fs::create_dir(&plans).unwrap();
        let plan = plans.join("phase-00-parser.md");
        std::fs::write(
            &plan,
            "## Outcome\nPending\n## Goal & scope\nEmpty input\n## Approach\nUse parser\n",
        )
        .unwrap();
        approve(&mut cfg);
        std::fs::write(
            &plan,
            "## Outcome\nDone\n## Goal & scope\nEmpty input\n## Approach\nUse parser\n",
        )
        .unwrap();
        check(&cfg).unwrap();
        std::fs::write(&plan, "## Goal & scope\nNested input\n").unwrap();
        check(&cfg).unwrap();
        let text = std::fs::read_to_string(cfg.backlog_path()).unwrap();
        std::fs::write(
            cfg.backlog_path(),
            format!("{text}\n### [todo] P1 - Add API\n"),
        )
        .unwrap();
        assert!(check(&cfg).unwrap_err().to_string().contains("P1"));
    }

    #[test]
    fn save_preserves_other_settings_and_rejects_stale_proposals() {
        let (_dir, mut cfg) = fixture();
        let file = cfg.working_folder.join("yokai.yml");
        std::fs::write(&file, "build: {max_iters: 7, guides: [docs/style.md]}\n").unwrap();
        let before = std::fs::read_to_string(cfg.backlog_path()).unwrap();
        approve(&mut cfg);
        assert_eq!(
            settings::read(&file).unwrap().unwrap()["build"]["max_iters"],
            7
        );
        assert_eq!(std::fs::read_to_string(cfg.backlog_path()).unwrap(), before);
        let sources = capture(&cfg).unwrap();
        std::fs::write(cfg.context_path(), "## Verification bar\ncargo clippy\n").unwrap();
        let saved = std::fs::read(&file).unwrap();
        let saved_text = String::from_utf8_lossy(&saved);
        assert!(!saved_text.contains("reviewed_sha256"));
        assert!(!saved_text.contains("strategy"));
        assert!(record(&cfg, &sources, BTreeMap::from([("P0".into(), choice())])).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), saved);
    }

    #[test]
    fn legacy_fingerprints_are_ignored_without_startup_writes_and_omitted_on_save() {
        let (_dir, mut cfg) = fixture();
        let path = cfg.working_folder.join("yokai.yml");
        let yaml = "phases:\n  P0:\n    tier: medium\n    strategy: plain\n    reason: Bounded parser change\n    reviewed_sha256: obsolete-fingerprint\n";
        std::fs::write(&path, yaml).unwrap();
        cfg.phases = crate::config::load_project(&cfg.working_folder)
            .unwrap()
            .phases
            .unwrap();
        check(&cfg).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), yaml);
        record(&cfg, &capture(&cfg).unwrap(), cfg.phases.clone()).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(!saved.contains("reviewed_sha256"));
        assert!(!saved.contains("strategy"));
        assert!(saved.contains("tier:"));
    }

    /// One model for every tier: a phase's tier changes nothing, so no choice is
    /// asked for or required, at startup or before a phase.
    #[test]
    fn one_model_for_every_tier_needs_no_phase_choices() {
        let (_dir, mut cfg) = fixture();
        assert!(required(&cfg));
        assert!(check(&cfg).is_err());
        assert!(check_phase(&cfg, "P0").is_err());
        cfg.tiers = crate::config::TiersConfig::uniform("claude", None, None);
        assert!(!required(&cfg));
        check(&cfg).unwrap();
        check_phase(&cfg, "P0").unwrap();
        // A phase that is not unfinished is still refused.
        assert!(check_phase(&cfg, "P9").is_err());
    }
}
