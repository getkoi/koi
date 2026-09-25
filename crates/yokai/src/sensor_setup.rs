//! Propose → review commands → smoke temporary scripts → approve and persist.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Write, path::Path};
use yokai::{config::RunConfig, gate_review};

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ScriptProposal {
    pub(crate) content: String,
    pub(crate) source: String,
    pub(crate) covers: String,
    pub(crate) prerequisites: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Proposal {
    pub(crate) rationale: String,
    pub(crate) scripts: BTreeMap<String, ScriptProposal>,
    pub(crate) removals: BTreeMap<String, String>,
    pub(crate) gaps: Vec<String>,
    pub(crate) exclusions: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SmokeResult {
    pub(crate) name: String,
    pub(crate) passed: bool,
    pub(crate) code: Option<i32>,
    pub(crate) output: String,
}

pub(crate) fn current_scripts(cfg: &RunConfig) -> Result<BTreeMap<String, String>> {
    yokai::sensors::discover(&cfg.sensors_dir())?
        .into_iter()
        .map(|script| {
            Ok((
                format!("{}.sh", script.name),
                std::fs::read_to_string(script.path)?,
            ))
        })
        .collect()
}

pub(crate) fn ensure_unchanged(
    cfg: &RunConfig,
    original: &BTreeMap<String, String>,
    bar: &str,
) -> Result<()> {
    if gate_review::verification_bar(&std::fs::read_to_string(cfg.context_path())?)? != bar
        || current_scripts(cfg)? != *original
    {
        bail!("verification bar or sensors changed during preparation; review again");
    }
    Ok(())
}

pub(crate) fn script_defect(result: &SmokeResult) -> bool {
    !result.passed
        && (matches!(result.code, None | Some(126 | 127))
            || result.output.contains(": bad substitution")
            || result
                .output
                .contains(": syntax error near unexpected token")
            || result.output.contains(": command not found")
            || result.output.contains(": unbound variable"))
}

/// Internal sandbox entry: no onboarding, review writes or phase execution.
pub(crate) async fn smoke_inner(cfg: &RunConfig, directory: &Path) -> Result<()> {
    if !yokai::sandbox::is_inner() {
        bail!("--smoke-sensors is an internal sandbox operation");
    }
    let directory = std::fs::canonicalize(directory)?;
    let run = std::fs::canonicalize(&cfg.working_folder)?;
    let stage = directory
        .parent()
        .context("missing smoke staging directory")?;
    if stage.parent() != Some(run.as_path())
        || !stage
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with(".yokai-sensor-review-"))
        || directory.file_name().is_none_or(|name| name != "scripts")
    {
        bail!("smoke scripts must be in Yokai's temporary review directory");
    }
    let results = crate::preparation::smoke_inner(cfg, &directory).await?;
    std::fs::write(stage.join("smoke.json"), serde_json::to_string(&results)?)?;
    Ok(())
}

pub(crate) fn persist(
    cfg: &RunConfig,
    original: &BTreeMap<String, String>,
    reviewed: &gate_review::Review,
) -> Result<()> {
    // Back up every replacement/removal before changing any script. Preserve earlier originals.
    let mut backups = Vec::new();
    for (name, old) in original {
        if reviewed.scripts.get(name) == Some(old) {
            continue;
        }
        let path = cfg.sensors_dir().join(name);
        if std::fs::symlink_metadata(&path)?.file_type().is_symlink() {
            bail!("{name} is a symlink; reconcile it explicitly");
        }
        let mut file = tempfile::Builder::new()
            .prefix(&format!(".{name}.before-review-"))
            .tempfile_in(cfg.sensors_dir())?;
        file.write_all(old.as_bytes())?;
        file.as_file().sync_all()?;
        backups.push(file);
    }
    for file in backups {
        let _ = file.keep()?;
    }
    std::fs::create_dir_all(cfg.sensors_dir())?;
    for (name, content) in &reviewed.scripts {
        if original.get(name) == Some(content) {
            continue;
        }
        let mut file = tempfile::NamedTempFile::new_in(cfg.sensors_dir())?;
        file.write_all(content.as_bytes())?;
        file.as_file().sync_all()?;
        file.persist(cfg.sensors_dir().join(name))?;
    }
    for name in original
        .keys()
        .filter(|name| !reviewed.scripts.contains_key(*name))
    {
        std::fs::remove_file(cfg.sensors_dir().join(name))?;
    }
    gate_review::record(cfg, reviewed)?;
    Ok(())
}
