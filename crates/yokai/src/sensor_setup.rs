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
    #[serde(deserialize_with = "explanations")]
    pub(crate) gaps: Vec<String>,
    #[serde(deserialize_with = "explanations")]
    pub(crate) exclusions: Vec<String>,
}

// Only explanatory notes accept structured text; executable commands and their
// provenance retain their exact schema. Preserve every field in the review UI.
fn explanations<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Detail {
        item: String,
        category: Option<String>,
        reason: String,
    }
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Explanation {
        Text(String),
        Detail(Detail),
    }
    Vec::<Explanation>::deserialize(deserializer)?
        .into_iter()
        .map(|note| match note {
            Explanation::Text(text) => Ok(text),
            Explanation::Detail(Detail {
                item,
                category,
                reason,
            }) => {
                if item.trim().is_empty() || reason.trim().is_empty() {
                    return Err(serde::de::Error::custom(
                        "explanation item and reason must not be empty",
                    ));
                }
                Ok(match category {
                    Some(category) => format!("{item} ({category}): {reason}"),
                    None => format!("{item}: {reason}"),
                })
            }
        })
        .collect()
}

pub(crate) const PROPOSAL_EXAMPLE: &str = r##"{
  "rationale": "Why these repository-backed checks cover the verification bar",
  "scripts": {
    "10-check.sh": {
      "content": "<complete Bash script invoking the inspected repository command>",
      "source": "Actual repository file and command",
      "covers": "Verification-bar requirement covered by that command",
      "prerequisites": ["A required tool or dependency, as a string"]
    }
  },
  "removals": {"obsolete.sh": "Specific reason for removing this existing script, if any"},
  "gaps": ["Required check missing from the repository, if any"],
  "exclusions": ["Item excluded from executable checks and the reason, if any"]
}"##;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn response_format_example_matches_the_proposal_schema() {
        assert!(serde_json::from_str::<Proposal>(PROPOSAL_EXAMPLE).is_ok());
    }

    #[test]
    fn structured_explanations_preserve_item_category_and_reason() {
        let mut value: serde_json::Value = serde_json::from_str(PROPOSAL_EXAMPLE).unwrap();
        value["exclusions"] = serde_json::json!([
            "Existing plain text",
            {"item":"Conventional Commits", "category":"human gate", "reason":"Reviewed by a human"},
            {"item":"npm install", "reason":"Environment prerequisite"}
        ]);
        let proposal: Proposal = serde_json::from_value(value).unwrap();
        assert_eq!(
            proposal.exclusions,
            [
                "Existing plain text",
                "Conventional Commits (human gate): Reviewed by a human",
                "npm install: Environment prerequisite"
            ]
        );
    }

    #[test]
    fn structured_explanations_reject_missing_reasons_unknown_fields_and_invalid_types() {
        for note in [
            serde_json::json!({"item":"Manual review"}),
            serde_json::json!({"item":"Manual review", "reason":"Required", "extra":"Must not disappear"}),
            serde_json::json!({"item":"", "reason":"Required"}),
            serde_json::json!({"item":"Manual review", "reason":""}),
            serde_json::json!({"item":"Manual review", "reason":false}),
            serde_json::json!(false),
            serde_json::json!(null),
        ] {
            let mut value: serde_json::Value = serde_json::from_str(PROPOSAL_EXAMPLE).unwrap();
            value["exclusions"] = serde_json::json!([note]);
            assert!(serde_json::from_value::<Proposal>(value).is_err());
        }
    }

    #[test]
    fn accepting_structured_notes_does_not_coerce_script_fields() {
        for field in ["content", "source", "covers", "prerequisites"] {
            let mut value: serde_json::Value = serde_json::from_str(PROPOSAL_EXAMPLE).unwrap();
            value["scripts"]["10-check.sh"][field] =
                serde_json::json!({"item":"Command", "reason":"Check"});
            assert!(serde_json::from_value::<Proposal>(value).is_err());
        }
    }
}
