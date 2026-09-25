//! Review a proposal produced using the same assessment policy as the Yokai skill.
use anyhow::{bail, Result};
use std::collections::BTreeMap;
use tori::AgentConnector;
use yokai::{
    assessment,
    config::{PhaseOverride, RunConfig},
};

const POLICY: &str = crate::guidance::ASSESS;

pub(crate) async fn prepare(cfg: &mut RunConfig, connector: &dyn AgentConnector) -> Result<bool> {
    prepare_with_confirmation(cfg, connector, crate::onboarding::confirm).await
}

async fn prepare_with_confirmation(
    cfg: &mut RunConfig,
    connector: &dyn AgentConnector,
    mut confirm: impl FnMut(&str) -> Result<bool>,
) -> Result<bool> {
    let source = assessment::capture(cfg)?;
    let existing = yokai::settings::read(&cfg.working_folder.join("yokai.yml"))?;
    let complete = source.keys().all(|id| {
        cfg.phases.get(id).is_some_and(|choice| {
            choice.tier.is_some()
                && choice.strategy.is_some()
                && choice
                    .reason
                    .as_deref()
                    .is_some_and(|reason| !reason.trim().is_empty())
        })
    });
    let propose = if source.is_empty() {
        false
    } else if complete {
        println!("Existing tier, strategy and reason found for every unfinished phase.");
        confirm("Ask the configured agent to propose revisions? Choose no to review the existing mapping against current scope directly.")?
    } else {
        if !confirm("Some phases have missing or incomplete choices. Propose phase weights and modes using the configured agent? Existing choices will be shown for review.")? {
            return Ok(false);
        }
        true
    };
    let prompt = format!(
        "{POLICY}\n\nRead {} and {} and relevant project code in {}. This is a read-only proposal: respect standing directives and human gates; do not change files, execute checks, delegate work, or commit. Return ONLY a JSON object keyed by exactly the unfinished phase IDs, each with tier, strategy and reason. No fingerprints. Preserve existing choices unless scope justifies a revision.\n\nPhase inputs:\n{}\n\nExisting effort settings:\n{}",
        cfg.context_path().display(), cfg.method_path().display(), cfg.repo.display(), serde_json::to_string(&source)?, serde_yaml::to_string(&existing)?
    );
    let choices: BTreeMap<String, PhaseOverride> = if propose {
        crate::onboarding::propose(cfg, connector, prompt).await?
    } else {
        cfg.phases
            .iter()
            .filter(|(id, _)| source.contains_key(*id))
            .map(|(id, choice)| (id.clone(), choice.clone()))
            .collect()
    };
    if choices.keys().ne(source.keys()) {
        bail!("assessment must cover exactly the unfinished phase IDs; nothing saved");
    }
    let known = yokai::backlog::parse(&cfg.backlog_path())?;
    for id in cfg
        .phases
        .keys()
        .filter(|id| !known.iter().any(|p| &p.id == *id))
    {
        println!("Remove orphaned mapping {id} (no phase with that ID exists)");
    }
    for (id, choice) in &choices {
        if choice.tier.is_none()
            || choice.strategy.is_none()
            || choice.reason.as_deref().is_none_or(|s| s.trim().is_empty())
        {
            bail!("{id}: assessment needs tier, strategy and a concrete reason; nothing saved");
        }
        println!("\n{id} scope inputs:\n{}", source[id]);
        println!(
            "\n{id}: {} / {}\n  {}",
            choice.tier.map(|tier| tier.as_str()).unwrap_or("missing"),
            choice
                .strategy
                .map(|strategy| strategy.tag())
                .unwrap_or("missing"),
            choice.reason.as_deref().unwrap_or_default()
        );
        if let Some(old) = cfg.phases.get(id) {
            println!(
                "  existing: {:?} / {:?} — {}",
                old.tier,
                old.strategy,
                old.reason.as_deref().unwrap_or("no reason recorded")
            );
        }
        if choice.strategy == Some(yokai::domain::BuildStrategy::Swarm)
            && (!cfg.swarm.enabled || cfg.token_savings)
        {
            println!("  This currently executes as plain: swarm is disabled or token savings is enabled.");
        }
    }
    if !confirm("Approve these choices for the displayed current scope and save the reviewed mapping (including listed orphan cleanup) in .koi/run/yokai.yml? This does not authorize gated phases.")? { return Ok(false); }
    let current = yokai::settings::read(&cfg.working_folder.join("yokai.yml"))?;
    if current != existing {
        bail!("effort settings changed during review; assess again");
    }
    assessment::record(cfg, &source, choices)?;
    cfg.phases = yokai::config::load_project(&cfg.working_folder)?
        .phases
        .unwrap_or_default();
    println!("✓ reviewed phase mapping saved");
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Proposer;
    #[async_trait::async_trait]
    impl AgentConnector for Proposer {
        async fn run_turn(
            &self,
            req: tori::TurnRequest,
            tx: tokio::sync::mpsc::Sender<tori::ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            assert!(matches!(req.permission, tori::PermissionMode::ApproveReads));
            assert!(req.prompt.contains(POLICY));
            tx.send(tori::ProgressEvent::AgentText(
                r#"{"P0":{"tier":"low","strategy":"plain","reason":"Mechanical rename with existing checks"}}"#.into(),
            ))
            .await?;
            Ok(tori::TurnSummary::default())
        }
        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self)
        }
    }

    #[tokio::test]
    async fn only_approved_mapping_is_saved_and_used_without_rewriting_scope() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("claude");
        cfg.repo = dir.path().into();
        cfg.working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&cfg.working_folder).unwrap();
        let backlog = "### [todo] P0 - Rename field\nUpdate call sites.\n";
        std::fs::write(cfg.backlog_path(), backlog).unwrap();
        std::fs::write(cfg.context_path(), "## Verification bar\ncargo test\n").unwrap();
        std::fs::write(cfg.method_path(), "Keep human gates").unwrap();
        let file = cfg.working_folder.join("yokai.yml");
        std::fs::write(&file, "build: {max_iters: 3}\n").unwrap();
        let before = std::fs::read(&file).unwrap();
        let mut confirmations = 0;
        assert!(!prepare_with_confirmation(&mut cfg, &Proposer, |_| {
            confirmations += 1;
            Ok(confirmations == 1)
        })
        .await
        .unwrap());
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert!(prepare_with_confirmation(&mut cfg, &Proposer, |_| Ok(true))
            .await
            .unwrap());
        assessment::check(&cfg).unwrap();
        assert_eq!(cfg.phases["P0"].tier, Some(yokai::ModelTier::Low));
        assert_eq!(
            std::fs::read_to_string(cfg.backlog_path()).unwrap(),
            backlog
        );
        assert_eq!(
            yokai::settings::read(&file).unwrap().unwrap()["build"]["max_iters"],
            3
        );
    }

    struct NoAgent;
    #[async_trait::async_trait]
    impl AgentConnector for NoAgent {
        async fn run_turn(
            &self,
            _: tori::TurnRequest,
            _: tokio::sync::mpsc::Sender<tori::ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            bail!("direct assessment review must not call an agent")
        }
        fn for_parallel(&self) -> Box<dyn AgentConnector> {
            Box::new(Self)
        }
    }

    fn assessed_fixture() -> (tempfile::TempDir, RunConfig) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = RunConfig::for_tests("unavailable-agent");
        cfg.repo = dir.path().into();
        cfg.working_folder = dir.path().join(".koi/run");
        std::fs::create_dir_all(&cfg.working_folder).unwrap();
        std::fs::write(
            cfg.backlog_path(),
            "### [todo] P1 - Game rules\nImplement legal moves.\n",
        )
        .unwrap();
        std::fs::write(cfg.context_path(), "## Verification bar\nnpm test\n").unwrap();
        std::fs::write(cfg.method_path(), "Keep human gates").unwrap();
        std::fs::write(cfg.working_folder.join("yokai.yml"), "build: {max_iters: 3}\nphases:\n  P1:\n    tier: medium\n    strategy: plain\n    reason: Bounded state machine with rule tests.\n").unwrap();
        cfg.phases = yokai::config::load_project(&cfg.working_folder)
            .unwrap()
            .phases
            .unwrap();
        (dir, cfg)
    }

    #[tokio::test]
    async fn assessed_choices_can_be_approved_without_an_agent() {
        let (_dir, mut cfg) = assessed_fixture();
        assert!(assessment::check(&cfg)
            .unwrap_err()
            .to_string()
            .contains("no recorded review"));
        let mut questions = 0;
        assert!(prepare_with_confirmation(&mut cfg, &NoAgent, |_| {
            questions += 1;
            Ok(questions != 1)
        })
        .await
        .unwrap());
        assert_eq!(questions, 2);
        assessment::check(&cfg).unwrap();
        assert_eq!(cfg.phases["P1"].tier, Some(yokai::ModelTier::Medium));
        assert_eq!(
            cfg.phases["P1"].reason.as_deref(),
            Some("Bounded state machine with rule tests.")
        );
        assert_eq!(
            yokai::settings::read(&cfg.working_folder.join("yokai.yml"))
                .unwrap()
                .unwrap()["build"]["max_iters"],
            3
        );
    }

    #[tokio::test]
    async fn declining_review_never_stamps_existing_or_stale_choices() {
        for stale in [false, true] {
            let (_dir, mut cfg) = assessed_fixture();
            if stale {
                let sources = assessment::capture(&cfg).unwrap();
                assessment::record(&cfg, &sources, cfg.phases.clone()).unwrap();
                cfg.phases = yokai::config::load_project(&cfg.working_folder)
                    .unwrap()
                    .phases
                    .unwrap();
                std::fs::write(
                    cfg.backlog_path(),
                    "### [todo] P1 - Game rules\nAdd networked play.\n",
                )
                .unwrap();
                assert!(assessment::check(&cfg)
                    .unwrap_err()
                    .to_string()
                    .contains("assessment is stale"));
            }
            let file = cfg.working_folder.join("yokai.yml");
            let before = std::fs::read(&file).unwrap();
            assert!(
                !prepare_with_confirmation(&mut cfg, &NoAgent, |_| Ok(false))
                    .await
                    .unwrap()
            );
            assert_eq!(std::fs::read(&file).unwrap(), before);
            assert!(assessment::check(&cfg).is_err());
        }
    }

    #[tokio::test]
    async fn missing_choices_cannot_be_approved_as_a_complete_mapping() {
        let (_dir, mut cfg) = assessed_fixture();
        std::fs::write(
            cfg.backlog_path(),
            "### [todo] P1 - Game rules\n### [todo] P2 - Interface\n",
        )
        .unwrap();
        let file = cfg.working_folder.join("yokai.yml");
        let before = std::fs::read(&file).unwrap();
        assert!(!prepare_with_confirmation(&mut cfg, &NoAgent, |question| {
            assert!(question.contains("missing or incomplete"));
            Ok(false)
        })
        .await
        .unwrap());
        assert_eq!(std::fs::read(&file).unwrap(), before);
    }
}
