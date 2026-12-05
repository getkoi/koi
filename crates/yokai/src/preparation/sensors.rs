//! Review state is a draft until commands have been smoked and the whole gate approved.
use super::jobs::{self, Logs};
use crate::sensor_setup::{self, Proposal, ScriptProposal, SmokeResult};
use anyhow::{bail, Result};
use std::{collections::BTreeMap, path::Path};
use tori::AgentConnector;
use yokai::{
    gate_review::{self, Review},
    RunConfig,
};

pub(super) struct Draft {
    pub original: BTreeMap<String, String>,
    pub bar: String,
    pub environment: String,
    pub proposal: Proposal,
    pub smoke: Option<Smoke>,
}

pub(super) struct Smoke {
    // Own the staging folder until approval; Drop cleans it on revision/cancel/exit.
    stage: tempfile::TempDir,
    review: Review,
    pub results: Vec<SmokeResult>,
    pub product: Option<String>,
}

impl Draft {
    pub fn unsmoked_copy(&self) -> Self {
        Self {
            original: self.original.clone(),
            bar: self.bar.clone(),
            environment: self.environment.clone(),
            proposal: self.proposal.clone(),
            smoke: None,
        }
    }
    pub fn load(cfg: &RunConfig) -> Result<Self> {
        let original = sensor_setup::current_scripts(cfg)?;
        let scripts = original.iter().map(|(name, body)| (name.clone(), ScriptProposal {
            content: body.clone(), source: "Existing repository sensor — confirm its commands and prerequisites in review".into(),
            covers: "Confirm coverage against the verification bar in Review notes".into(), prerequisites: vec![],
        })).collect();
        Ok(Self {
            bar: gate_review::verification_bar(&std::fs::read_to_string(cfg.context_path())?)?,
            environment: gate_review::environment_fingerprint(cfg)?,
            original,
            proposal: Proposal {
                rationale:
                    "Review existing scripts directly, or Generate a repository-backed proposal."
                        .into(),
                scripts,
                removals: BTreeMap::new(),
                gaps: vec![],
                exclusions: vec![],
            },
            smoke: None,
        })
    }

    pub fn review(&self) -> Result<Review> {
        if !self.proposal.gaps.is_empty() {
            bail!(
                "Missing required checks: {}. Prepare those checks separately; sensors unchanged.",
                self.proposal.gaps.join("; ")
            );
        }
        for (name, reason) in &self.proposal.removals {
            if !self.original.contains_key(name)
                || self.proposal.scripts.contains_key(name)
                || reason.trim().is_empty()
            {
                bail!("invalid removal {name}: needs an existing sensor and a specific reason");
            }
        }
        for name in self.original.keys() {
            if !self.proposal.scripts.contains_key(name)
                && !self.proposal.removals.contains_key(name)
            {
                bail!("{name} was omitted without an explicit removal reason");
            }
        }
        for (name, script) in &self.proposal.scripts {
            if !gate_review::valid_name(name)
                || script.source.trim().is_empty()
                || script.covers.trim().is_empty()
            {
                bail!("{name} needs a safe .sh name, command source and verification coverage");
            }
        }
        Ok(Review {
            verification_bar: self.bar.clone(),
            scripts: self
                .proposal
                .scripts
                .iter()
                .map(|(name, script)| (name.clone(), script.content.clone()))
                .collect(),
        })
    }

    pub async fn generate(
        &self,
        cfg: &RunConfig,
        connector: &dyn AgentConnector,
        feedback: &str,
        logs: &Logs,
    ) -> Result<Proposal> {
        let prompt = format!("{}\nRead {} and {}, repository instructions and existing checks in {}. Respect standing directives and human gates. Read-only proposal: no writes, checks, delegation or commits. Return ONLY one JSON object with exactly the fields and types in the example below. rationale, content, source, covers and each removal reason are strings. prerequisites, gaps and exclusions are arrays of strings, not objects. Use empty arrays/maps when there are no entries. Replace every example value with repository-backed evidence; do not copy the placeholder script or removal.\nResponse format example:\n{}\nInclude all retained scripts. Never remove genuine failing checks. Source must identify the actual file and command. Selected environment: {:?}, sandbox={}, image={}.\nVerification bar:\n{}\nOriginal scripts:\n{}\nCurrent proposal:\n{}\nHuman revision request:\n{}", crate::guidance::Operation::Sensors.proposal(), cfg.context_path().display(), cfg.method_path().display(), cfg.repo.display(), sensor_setup::PROPOSAL_EXAMPLE, cfg.sandbox.backend, cfg.sandbox.enabled, cfg.sandbox.resolved_image(), self.bar, serde_json::to_string(&self.original)?, serde_json::to_string(&self.proposal)?, feedback);
        jobs::propose(cfg, connector, prompt, logs).await
    }

    pub fn unchanged(&self, cfg: &RunConfig) -> Result<()> {
        sensor_setup::ensure_unchanged(cfg, &self.original, &self.bar)?;
        if gate_review::environment_fingerprint(cfg)? != self.environment {
            bail!("environment changed; reload and smoke again before approval");
        }
        Ok(())
    }

    pub async fn run_smoke(&self, cfg: &RunConfig, logs: &Logs) -> Result<Smoke> {
        self.unchanged(cfg)?;
        let review = self.review()?;
        gate_review::validate(&review).await?;
        let stage = tempfile::Builder::new()
            .prefix(".yokai-sensor-review-")
            .tempdir_in(&cfg.working_folder)?;
        let directory = stage.path().join("scripts");
        std::fs::create_dir(&directory)?;
        for (name, body) in &review.scripts {
            std::fs::write(directory.join(name), body)?;
        }
        let before = super::evidence::product(cfg).await;
        let results = if cfg.sandbox.enabled && !yokai::sandbox::is_inner() {
            let args = vec![
                "--repo".into(),
                cfg.repo.display().to_string(),
                "--working-folder".into(),
                cfg.working_folder.display().to_string(),
                "--preparation-job".into(),
                "smoke".into(),
                "--smoke-sensors".into(),
                directory.display().to_string(),
            ];
            let (code, _) =
                jobs::command(&std::env::current_exe()?, &args, &cfg.repo, None, logs).await?;
            if code != Some(0) {
                bail!("sandbox smoke failed; fix the environment or retry");
            }
            serde_json::from_str(&std::fs::read_to_string(stage.path().join("smoke.json"))?)?
        } else {
            smoke_host(cfg, &directory, logs).await?
        };
        if results.len() != review.scripts.len()
            || results.iter().map(|r| &r.name).ne(review.scripts.keys())
        {
            bail!("smoke results do not cover exactly the reviewed gate");
        }
        let after = super::evidence::product(cfg).await;
        let product = if before == after { after } else { None };
        Ok(Smoke {
            product,
            stage,
            review,
            results,
        })
    }

    pub fn save(&self, cfg: &RunConfig, accept_product_failures: bool) -> Result<()> {
        self.unchanged(cfg)?;
        let Some(smoke) = &self.smoke else {
            bail!("review commands and smoke them before saving");
        };
        if smoke.results.iter().any(sensor_setup::script_defect) {
            bail!("script defect or missing prerequisite: repair commands/environment, then smoke again");
        }
        if smoke.results.iter().any(|r| !r.passed) && !accept_product_failures {
            bail!("confirm these are genuine product failures before keeping the failing gate");
        }
        if self.review()? != smoke.review {
            bail!("proposal changed after smoke; review and smoke again");
        }
        for (name, body) in &smoke.review.scripts {
            if std::fs::read_to_string(smoke.stage.path().join("scripts").join(name))? != *body {
                bail!("temporary sensor changed while running; review again");
            }
        }
        sensor_setup::persist(cfg, &self.original, &smoke.review)
    }
}

pub(super) async fn smoke_host(
    cfg: &RunConfig,
    directory: &Path,
    logs: &Logs,
) -> Result<Vec<SmokeResult>> {
    let mut results = Vec::new();
    let scripts = yokai::sensors::discover(directory)?;
    for (index, script) in scripts.iter().enumerate() {
        let _ = logs.send(format!(
            "\nRunning {} · check {} of {}\n",
            script.name,
            index + 1,
            scripts.len()
        ));
        let result = jobs::command(
            Path::new("bash"),
            &[script.path.display().to_string()],
            &cfg.repo,
            Some(
                cfg.sensor_timeout
                    .unwrap_or(std::time::Duration::from_secs(900)),
            ),
            logs,
        )
        .await;
        let (code, output) = match result {
            Ok(result) => result,
            Err(error) => {
                let message = format!("{error:#}");
                let _ = logs.send(message.clone());
                (None, message)
            }
        };
        results.push(SmokeResult {
            name: format!("{}.sh", script.name),
            passed: code == Some(0),
            code,
            output,
        });
    }
    Ok(results)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (tempfile::TempDir, RunConfig, jobs::Logs) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("unused");
        cfg.repo = dir.path().into();
        cfg.working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&cfg.working_folder).unwrap();
        std::fs::create_dir_all(cfg.sensors_dir()).unwrap();
        std::fs::write(cfg.context_path(), "## Verification bar\nbash check.sh\n").unwrap();
        std::fs::write(cfg.repo.join("check.sh"), "exit 0\n").unwrap();
        std::fs::write(cfg.sensors_dir().join("10-test.sh"), "bash check.sh\n").unwrap();
        let (logs, _) = tokio::sync::mpsc::unbounded_channel();
        (dir, cfg, logs)
    }
    #[tokio::test]
    async fn existing_gate_requires_smoke_then_final_approval_and_is_reusable() {
        let (_dir, cfg, logs) = fixture();
        let mut draft = Draft::load(&cfg).unwrap();
        assert!(draft.save(&cfg, false).is_err());
        draft.smoke = Some(draft.run_smoke(&cfg, &logs).await.unwrap());
        assert!(!gate_review::path(&cfg).exists(), "smoke is not approval");
        draft.save(&cfg, false).unwrap();
        gate_review::check(&cfg).unwrap();
    }
    #[tokio::test]
    async fn revisions_and_environment_changes_cannot_reuse_smoke() {
        let (_dir, mut cfg, logs) = fixture();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.smoke = Some(draft.run_smoke(&cfg, &logs).await.unwrap());
        draft
            .proposal
            .scripts
            .get_mut("10-test.sh")
            .unwrap()
            .content
            .push_str("echo changed\n");
        assert!(draft
            .save(&cfg, false)
            .unwrap_err()
            .to_string()
            .contains("changed after smoke"));
        cfg.sandbox.enabled = true;
        cfg.sandbox.image = Some("project:v1".into());
        assert!(draft
            .save(&cfg, false)
            .unwrap_err()
            .to_string()
            .contains("environment changed"));
        assert!(!gate_review::path(&cfg).exists());
    }
    #[tokio::test]
    async fn genuine_failures_need_classification_but_defects_cannot_be_approved() {
        let (_dir, cfg, logs) = fixture();
        std::fs::write(cfg.repo.join("check.sh"), "exit 1\n").unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.smoke = Some(draft.run_smoke(&cfg, &logs).await.unwrap());
        assert!(draft.save(&cfg, false).is_err());
        draft.save(&cfg, true).unwrap();
        std::fs::write(cfg.repo.join("check.sh"), "exit 127\n").unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.smoke = Some(draft.run_smoke(&cfg, &logs).await.unwrap());
        assert!(draft
            .save(&cfg, true)
            .unwrap_err()
            .to_string()
            .contains("defect"));
    }
    #[test]
    fn gaps_and_unjustified_removals_block_the_complete_gate() {
        let (_dir, cfg, _) = fixture();
        let mut draft = Draft::load(&cfg).unwrap();
        draft
            .proposal
            .gaps
            .push("No accessibility check exists".into());
        assert!(draft
            .review()
            .unwrap_err()
            .to_string()
            .contains("Missing required checks"));
        draft.proposal.gaps.clear();
        draft.proposal.scripts.clear();
        assert!(draft.review().unwrap_err().to_string().contains("omitted"));
    }
    #[tokio::test]
    async fn dropping_a_smoked_draft_removes_temporary_scripts_without_saving() {
        let (_dir, cfg, logs) = fixture();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.smoke = Some(draft.run_smoke(&cfg, &logs).await.unwrap());
        let stage = draft.smoke.as_ref().unwrap().stage.path().to_owned();
        drop(draft);
        assert!(!stage.exists());
        assert!(!gate_review::path(&cfg).exists());
    }
    #[tokio::test]
    async fn smoke_collects_later_results_after_a_defect_and_removals_keep_backups() {
        let (_dir, cfg, logs) = fixture();
        std::fs::write(cfg.sensors_dir().join("20-more.sh"), "exit 0\n").unwrap();
        let mut draft = Draft::load(&cfg).unwrap();
        draft
            .proposal
            .scripts
            .get_mut("10-test.sh")
            .unwrap()
            .content = "missing_yokai_fixture_command\n".into();
        let smoke = draft.run_smoke(&cfg, &logs).await.unwrap();
        assert_eq!(smoke.results.len(), 2);
        assert_eq!(smoke.results[0].code, Some(127));
        assert!(smoke.results[1].passed);
        let mut draft = Draft::load(&cfg).unwrap();
        draft.proposal.scripts.remove("20-more.sh");
        draft.proposal.removals.insert(
            "20-more.sh".into(),
            "Duplicate check replaced by established check.sh".into(),
        );
        draft.smoke = Some(draft.run_smoke(&cfg, &logs).await.unwrap());
        draft.save(&cfg, false).unwrap();
        assert!(!cfg.sensors_dir().join("20-more.sh").exists());
        assert!(std::fs::read_dir(cfg.sensors_dir())
            .unwrap()
            .flatten()
            .any(|entry| entry
                .file_name()
                .to_string_lossy()
                .starts_with(".20-more.sh.before-review-")));
    }

    struct Proposer;
    #[async_trait::async_trait]
    impl AgentConnector for Proposer {
        async fn run_turn(
            &self,
            request: tori::TurnRequest,
            events: tokio::sync::mpsc::Sender<tori::ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            assert!(matches!(
                request.permission,
                tori::PermissionMode::ApproveReads
            ));
            assert!(request
                .prompt
                .contains(crate::guidance::Operation::Sensors.proposal()));
            assert!(request.prompt.contains(sensor_setup::PROPOSAL_EXAMPLE));
            assert!(request.prompt.contains("arrays of strings, not objects"));
            assert!(request
                .prompt
                .contains("Keep the existing unit-test command"));
            events
                .send(tori::ProgressEvent::AgentText(
                    "I'll inspect the repository first.\n".into(),
                ))
                .await?;
            events
                .send(tori::ProgressEvent::ToolCall(tori::ToolCallEvent {
                    id: "call-1".into(),
                    started: true,
                    title: Some("package.json".into()),
                    kind: Some(tori::ToolKind::Read),
                    status: Some(tori::ToolStatus::Pending),
                    locations: Some(Vec::new()),
                    content: Some(Vec::new()),
                }))
                .await?;
            events
                .send(tori::ProgressEvent::Thought(
                    "Do not include this {thought} in the proposal.".into(),
                ))
                .await?;
            let response = "Here is the proposal:\n```json\n{\"rationale\":\"Missing integration coverage\",\"scripts\":{},\"removals\":{},\"gaps\":[{\"item\":\"Integration tests\",\"reason\":\"No integration command exists\"}],\"exclusions\":[{\"item\":\"Commit hygiene\",\"category\":\"human gate\",\"reason\":\"Reviewed by a human\"}]}\n```";
            for chunk in response.as_bytes().chunks(13) {
                events
                    .send(tori::ProgressEvent::AgentText(
                        std::str::from_utf8(chunk)?.into(),
                    ))
                    .await?;
            }
            Ok(tori::TurnSummary::default())
        }
        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self)
        }
    }
    #[tokio::test]
    async fn explicit_revision_is_read_only_and_keeps_coverage_gaps_reviewable() {
        let (_dir, cfg, logs) = fixture();
        let mut draft = Draft::load(&cfg).unwrap();
        draft.proposal = draft
            .generate(
                &cfg,
                &Proposer,
                "Keep the existing unit-test command",
                &logs,
            )
            .await
            .unwrap();
        assert_eq!(
            draft.proposal.gaps,
            vec!["Integration tests: No integration command exists"]
        );
        assert_eq!(
            draft.proposal.exclusions,
            vec!["Commit hygiene (human gate): Reviewed by a human"]
        );
        assert!(draft.review().is_err());
        assert!(!gate_review::path(&cfg).exists());
        assert_eq!(
            std::fs::read_to_string(cfg.sensors_dir().join("10-test.sh")).unwrap(),
            "bash check.sh\n"
        );
    }
}
