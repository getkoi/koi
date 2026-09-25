//! Propose → review commands → smoke temporary scripts → approve and persist.
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io::Write, path::Path};
use tori::AgentConnector;
use yokai::{config::RunConfig, gate_review};

const POLICY: &str = crate::guidance::SENSORS;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScriptProposal {
    content: String,
    source: String,
    covers: String,
    prerequisites: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Proposal {
    rationale: String,
    scripts: BTreeMap<String, ScriptProposal>,
    removals: BTreeMap<String, String>,
    gaps: Vec<String>,
    exclusions: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct SmokeResult {
    name: String,
    passed: bool,
    code: Option<i32>,
    output: String,
}

fn current_scripts(cfg: &RunConfig) -> Result<BTreeMap<String, String>> {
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

pub(crate) async fn prepare(cfg: &RunConfig, connector: &dyn AgentConnector) -> Result<bool> {
    prepare_with_confirmation(cfg, connector, crate::onboarding::confirm).await
}

async fn prepare_with_confirmation(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    mut confirm: impl FnMut(&str) -> Result<bool>,
) -> Result<bool> {
    let context = std::fs::read_to_string(cfg.context_path())?;
    let bar = gate_review::verification_bar(&context)?;
    let original = current_scripts(cfg)?;
    let reviewed = if original.is_empty() {
        if !confirm("Ask the configured agent to propose repository-backed sensors? This uses a read-only agent turn.")? {
            return Ok(false);
        }
        propose_review(cfg, connector, bar, &original).await?
    } else {
        println!(
            "Found {} existing sensor(s) in {}.",
            original.len(),
            cfg.sensors_dir().display()
        );
        if confirm("Ask the configured agent to propose changes? Choose no to review the existing scripts directly.")? {
            propose_review(cfg, connector, bar, &original).await?
        } else {
            println!("\nVerification bar:\n{bar}");
            for (name, content) in &original {
                println!("\nKEEP {}\n{content}", cfg.sensors_dir().join(name).display());
            }
            if !confirm("Do these existing scripts use established project commands, cover the verification bar, and have the required prerequisites? Decline if coverage is missing or commands need repair.")? {
                return Ok(false);
            }
            gate_review::Review { verification_bar: bar, scripts: original.clone() }
        }
    };
    gate_review::validate(&reviewed).await?;
    if !confirm("Approve executing these exact commands as temporary smoke checks in the selected environment? No sensor changes have been saved.")? { return Ok(false); }
    ensure_unchanged(cfg, &original, &reviewed.verification_bar)?;
    let stage = tempfile::Builder::new()
        .prefix(".yokai-sensor-review-")
        .tempdir_in(&cfg.working_folder)?;
    let scripts_dir = stage.path().join("scripts");
    std::fs::create_dir(&scripts_dir)?;
    for (name, body) in &reviewed.scripts {
        std::fs::write(scripts_dir.join(name), body)?;
    }
    let results = if cfg.sandbox.enabled && !yokai::sandbox::is_inner() {
        let argv = vec![
            "yokai".into(),
            "--repo".into(),
            cfg.repo.display().to_string(),
            "--working-folder".into(),
            cfg.working_folder.display().to_string(),
            "--smoke-sensors".into(),
            scripts_dir.display().to_string(),
        ];
        yokai::sandbox::launch(cfg, &argv)?;
        serde_json::from_str(&std::fs::read_to_string(stage.path().join("smoke.json"))?)?
    } else {
        smoke(cfg, &scripts_dir).await?
    };
    if results.len() != reviewed.scripts.len()
        || results.iter().map(|r| &r.name).ne(reviewed.scripts.keys())
    {
        bail!("smoke results do not cover the proposed scripts; nothing saved");
    }
    let mut failed = false;
    let mut defects = Vec::new();
    for result in &results {
        println!(
            "\n{} {} (exit {:?})\n{}",
            if result.passed { "PASS" } else { "FAIL" },
            result.name,
            result.code,
            result.output
        );
        failed |= !result.passed;
        if script_defect(result) {
            defects.push(result.name.as_str());
        }
    }
    if !defects.is_empty() {
        bail!("execution defects or missing prerequisites in {}; fix the proposal/environment and review again — original sensors kept", defects.join(", "));
    }
    if failed && !confirm("Some checks failed. Are these genuine product-check failures, with the intended commands executing correctly? Decline for script defects or missing prerequisites. Approving keeps failures intact.")? {
        return Ok(false);
    }
    if !confirm("Approve saving this exact gate, including the listed replacements/removals and compact review metadata? This does not authorize gated phases.")? { return Ok(false); }
    ensure_unchanged(cfg, &original, &reviewed.verification_bar)?;
    // Temporary copies must also still be the exact proposal that was executed.
    for (name, content) in &reviewed.scripts {
        if std::fs::read_to_string(scripts_dir.join(name))? != *content {
            bail!("temporary sensor changed during smoke; nothing saved");
        }
    }
    persist(cfg, &original, &reviewed)?;
    println!(
        "✓ gate saved; {}",
        if failed {
            "product-check failures remain visible and readiness is red"
        } else {
            "smoke checks passed"
        }
    );
    Ok(true)
}

async fn propose_review(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    bar: String,
    original: &BTreeMap<String, String>,
) -> Result<gate_review::Review> {
    let prompt = format!(
        "{POLICY}\n\nRead {} and {} plus existing project checks in {}. Respect standing directives and human gates. Do not change files, run commands that check or modify the project, delegate work, or commit. This turn only proposes JSON. Yokai will separately obtain permission to smoke-run temporary scripts. Execution environment: sandbox={}, backend={:?}; host bash may be 3.2.\n\nReturn ONLY JSON with keys rationale, scripts, removals, gaps, exclusions. scripts is an object keyed by filename; each entry has content, source (actual source path + command), covers (verification requirement), prerequisites (array). Include EVERY retained sensor, unchanged when appropriate. removals maps existing filenames to concrete reasons; gaps lists missing required checks; exclusions lists manual/workflow/setup concerns. Never remove a check just because it fails. No hashes.\n\nVerification bar:\n{bar}\n\nExisting scripts:\n{}",
        cfg.context_path().display(), cfg.method_path().display(), cfg.repo.display(), cfg.sandbox.enabled, cfg.sandbox.backend, serde_json::to_string(original)?
    );
    let proposal: Proposal = crate::onboarding::propose(cfg, connector, prompt).await?;
    println!(
        "\nVerification bar:\n{bar}\n\nSensor proposal: {}",
        proposal.rationale
    );
    for exclusion in &proposal.exclusions {
        println!("  Outside executable gate: {exclusion}");
    }
    if !proposal.gaps.is_empty() {
        for gap in &proposal.gaps {
            eprintln!("  Missing required check: {gap}");
        }
        bail!("verification coverage is incomplete; prepare the missing project checks separately — sensors unchanged");
    }
    for (name, reason) in &proposal.removals {
        if !original.contains_key(name)
            || proposal.scripts.contains_key(name)
            || reason.trim().is_empty()
        {
            bail!("invalid removal for {name}: name must exist, have a reason, and not also be retained");
        }
        println!("\nREMOVE {name}: {reason}\n{}", original[name]);
    }
    for name in original.keys() {
        if !proposal.scripts.contains_key(name) && !proposal.removals.contains_key(name) {
            bail!(
                "existing sensor {name} omitted without a reviewed removal reason; nothing saved"
            );
        }
    }
    let mut scripts = BTreeMap::new();
    for (name, script) in &proposal.scripts {
        if script.source.trim().is_empty() || script.covers.trim().is_empty() {
            bail!("{name} needs a real command source and verification coverage; nothing saved");
        }
        let action = match original.get(name) {
            Some(old) if old == &script.content => "KEEP",
            Some(_) => "REPLACE",
            None => "ADD",
        };
        println!(
            "\n{action} {name}\n  Source: {}\n  Covers: {}\n  Prerequisites: {}\n{}",
            script.source,
            script.covers,
            script.prerequisites.join(", "),
            script.content
        );
        scripts.insert(name.clone(), script.content.clone());
    }
    Ok(gate_review::Review {
        verification_bar: bar,
        scripts,
    })
}

fn ensure_unchanged(cfg: &RunConfig, original: &BTreeMap<String, String>, bar: &str) -> Result<()> {
    if gate_review::verification_bar(&std::fs::read_to_string(cfg.context_path())?)? != bar
        || current_scripts(cfg)? != *original
    {
        bail!("verification bar or sensors changed during preparation; review again");
    }
    Ok(())
}

fn script_defect(result: &SmokeResult) -> bool {
    !result.passed
        && (matches!(result.code, None | Some(126 | 127))
            || result.output.contains(": bad substitution")
            || result
                .output
                .contains(": syntax error near unexpected token")
            || result.output.contains(": command not found")
            || result.output.contains(": unbound variable"))
}

/// Use the runtime's sensor executor, but collect every result for review instead of failing fast.
async fn smoke(cfg: &RunConfig, directory: &Path) -> Result<Vec<SmokeResult>> {
    let mut results = Vec::new();
    for script in yokai::sensors::discover(directory)? {
        let outcome = yokai::sensors::run_one(&cfg.repo, &script.path, cfg.sensor_timeout).await?;
        results.push(SmokeResult {
            name: format!("{}.sh", script.name),
            passed: outcome.passed,
            code: outcome.code,
            output: outcome.output_tail,
        });
    }
    Ok(results)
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
    let results = smoke(cfg, &directory).await?;
    std::fs::write(stage.join("smoke.json"), serde_json::to_string(&results)?)?;
    Ok(())
}

fn persist(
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
        let (_, path) = file.keep()?;
        println!("  Original kept at {}", path.display());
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
    struct Proposer(serde_json::Value);
    #[async_trait::async_trait]
    impl AgentConnector for Proposer {
        async fn run_turn(
            &self,
            req: tori::TurnRequest,
            tx: tokio::sync::mpsc::Sender<tori::ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            assert!(matches!(req.permission, tori::PermissionMode::ApproveReads));
            assert!(req.prompt.contains(POLICY));
            tx.send(tori::ProgressEvent::AgentText(self.0.to_string()))
                .await?;
            Ok(tori::TurnSummary::default())
        }
        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self(self.0.clone()))
        }
    }
    fn fixture() -> (tempfile::TempDir, RunConfig) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("claude");
        cfg.repo = dir.path().into();
        cfg.working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&cfg.working_folder).unwrap();
        std::fs::write(cfg.context_path(), "## Verification bar\nbash check.sh\n").unwrap();
        std::fs::write(cfg.method_path(), "Respect human gates").unwrap();
        std::fs::write(cfg.repo.join("check.sh"), "exit 1\n").unwrap();
        (dir, cfg)
    }
    fn proposal(content: &str) -> serde_json::Value {
        serde_json::json!({"rationale":"Reuse project checks", "scripts":{"10-test.sh":{"content":content,"source":"check.sh: bash check.sh","covers":"Verification bar test","prerequisites":["bash"]}},"removals":{},"gaps":[],"exclusions":["Commit convention belongs to phase commit review"]})
    }
    #[tokio::test]
    async fn rejected_smoke_or_final_review_never_saves_sensors() {
        for reject_at in [2, 3] {
            let (_dir, cfg) = fixture();
            std::fs::write(cfg.repo.join("check.sh"), "exit 0\n").unwrap();
            let mut questions = 0;
            assert!(!prepare_with_confirmation(
                &cfg,
                &Proposer(proposal("bash check.sh\n")),
                |_| {
                    questions += 1;
                    Ok(questions != reject_at)
                }
            )
            .await
            .unwrap());
            assert!(!cfg.sensors_dir().exists());
            assert!(!gate_review::path(&cfg).exists());
            assert_eq!(std::fs::read_dir(&cfg.working_folder).unwrap().count(), 2);
        }
    }
    #[tokio::test]
    async fn genuine_failure_is_preserved_after_smoke_and_review() {
        let (_dir, cfg) = fixture();
        assert!(
            prepare_with_confirmation(&cfg, &Proposer(proposal("bash check.sh\n")), |_| Ok(true))
                .await
                .unwrap()
        );
        gate_review::check(&cfg).unwrap();
        assert_eq!(
            std::fs::read_to_string(cfg.sensors_dir().join("10-test.sh")).unwrap(),
            "bash check.sh\n"
        );
        assert!(!gate_review::legacy_path(&cfg).exists());
        assert!(
            !yokai::sensors::run(&cfg.repo, &cfg.sensors_dir(), None)
                .await
                .unwrap()
                .passed
        );
    }
    #[tokio::test]
    async fn missing_coverage_and_script_defects_do_not_become_approved_gates() {
        let (_dir, cfg) = fixture();
        let mut gap = proposal("bash check.sh\n");
        gap["gaps"] = serde_json::json!(["No integration check exists"]);
        assert!(
            prepare_with_confirmation(&cfg, &Proposer(gap), |_| Ok(true))
                .await
                .is_err()
        );
        assert!(prepare_with_confirmation(
            &cfg,
            &Proposer(proposal("yokai-test-nonexistent-command\n")),
            |_| Ok(true)
        )
        .await
        .is_err());
        assert!(!cfg.sensors_dir().exists());
        assert!(!gate_review::path(&cfg).exists());
    }
    #[tokio::test]
    async fn omissions_are_rejected_but_reviewed_removals_preserve_originals() {
        let (_dir, cfg) = fixture();
        std::fs::create_dir_all(cfg.sensors_dir()).unwrap();
        std::fs::write(cfg.sensors_dir().join("old.sh"), "exit 1\n").unwrap();
        let mut proposal = proposal("bash check.sh\n");
        assert!(
            prepare_with_confirmation(&cfg, &Proposer(proposal.clone()), |_| Ok(true))
                .await
                .is_err()
        );
        proposal["removals"] = serde_json::json!({"old.sh":"Checks unrelated historical commits rather than the verification bar"});
        assert!(
            prepare_with_confirmation(&cfg, &Proposer(proposal), |_| Ok(true))
                .await
                .unwrap()
        );
        assert!(!cfg.sensors_dir().join("old.sh").exists());
        let backup = std::fs::read_dir(cfg.sensors_dir())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(".old.sh.before-review-")
            })
            .unwrap();
        assert_eq!(std::fs::read_to_string(backup).unwrap(), "exit 1\n");
        gate_review::check(&cfg).unwrap();
    }
    struct NoAgent;
    #[async_trait::async_trait]
    impl AgentConnector for NoAgent {
        async fn run_turn(
            &self,
            _: tori::TurnRequest,
            _: tokio::sync::mpsc::Sender<tori::ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            bail!("existing-sensor review must not call an agent")
        }
        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self)
        }
    }

    fn existing_fixture() -> (tempfile::TempDir, RunConfig) {
        let (dir, cfg) = fixture();
        std::fs::create_dir_all(cfg.sensors_dir()).unwrap();
        std::fs::write(cfg.sensors_dir().join("10-test.sh"), "bash check.sh\n").unwrap();
        (dir, cfg)
    }

    #[tokio::test]
    async fn existing_sensors_can_be_reviewed_without_an_agent_or_script_changes() {
        let (_dir, cfg) = existing_fixture();
        let original = current_scripts(&cfg).unwrap();
        let mut questions = 0;
        assert!(prepare_with_confirmation(&cfg, &NoAgent, |_| {
            questions += 1;
            Ok(questions != 1) // Decline generation; approve coverage, smoke, real failure and save.
        })
        .await
        .unwrap());
        assert_eq!(questions, 5);
        assert_eq!(current_scripts(&cfg).unwrap(), original);
        gate_review::check(&cfg).unwrap();
        assert_eq!(std::fs::read_dir(cfg.sensors_dir()).unwrap().count(), 1);
        assert!(
            !yokai::sensors::run(&cfg.repo, &cfg.sensors_dir(), None)
                .await
                .unwrap()
                .passed
        );
    }

    #[tokio::test]
    async fn declining_existing_coverage_smoke_or_save_keeps_review_missing() {
        for decline_at in [2, 3, 4] {
            let (_dir, cfg) = existing_fixture();
            std::fs::write(cfg.repo.join("check.sh"), "exit 0\n").unwrap();
            let original = current_scripts(&cfg).unwrap();
            let mut questions = 0;
            assert!(!prepare_with_confirmation(&cfg, &NoAgent, |_| {
                questions += 1;
                Ok(questions != 1 && questions != decline_at)
            })
            .await
            .unwrap());
            assert_eq!(current_scripts(&cfg).unwrap(), original);
            assert!(!gate_review::path(&cfg).exists());
        }
    }

    #[tokio::test]
    async fn existing_sensor_changed_during_review_is_not_approved() {
        let (_dir, cfg) = existing_fixture();
        let mut questions = 0;
        let result = prepare_with_confirmation(&cfg, &NoAgent, |_| {
            questions += 1;
            if questions == 3 {
                std::fs::write(cfg.sensors_dir().join("10-test.sh"), "exit 0\n")?;
            }
            Ok(questions != 1)
        })
        .await;
        assert!(result
            .unwrap_err()
            .to_string()
            .contains("changed during preparation"));
        assert!(!gate_review::path(&cfg).exists());
    }

    #[tokio::test]
    async fn smoke_reports_every_check_even_when_the_first_fails() {
        let (_dir, cfg) = fixture();
        let dir = tempfile::tempdir_in(&cfg.working_folder).unwrap();
        std::fs::write(dir.path().join("10.sh"), "exit 1\n").unwrap();
        std::fs::write(dir.path().join("20.sh"), "exit 0\n").unwrap();
        let results = smoke(&cfg, dir.path()).await.unwrap();
        assert_eq!(results.len(), 2);
        assert!(!results[0].passed);
        assert!(results[1].passed);
    }
}
