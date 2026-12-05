//! Sequential preparation: automatic work, explicit approvals, contextual recovery.
use super::*;

impl Wizard {
    pub(super) fn advance(&mut self) -> Result<()> {
        if !self.auto
            || self.pending.is_some()
            || self.input.is_some()
            || self.confirm.is_some()
            || self.error
        {
            return Ok(());
        }
        self.auto = false;
        match self.step {
            Step::Runtime => {}
            Step::Sandbox => self.check(true)?,
            // Checks and phase tiers are never proposed unasked: a proposal is an
            // agent turn, started with Propose on the step.
            Step::Assessment
                if self
                    .assessment
                    .as_ref()
                    .is_some_and(|draft| draft.scope.is_empty()) =>
            {
                self.complete_step(Step::Assessment);
                self.next_needed()?;
            }
            Step::Ready if self.method_issue.is_some() => {
                self.status.clear();
            }
            Step::Ready => self.check(false)?,
            _ => self.status.clear(),
        }
        Ok(())
    }
    pub(super) async fn poll_job(&mut self) -> bool {
        let Some(pending) = &mut self.pending else {
            return false;
        };
        let mut changed = pending.tick(self.reduced_motion);
        while let Ok(chunk) = pending.logs.try_recv() {
            pending.activity.observe(&chunk);
            self.logs.push_str(&chunk);
            changed = true;
        }
        trim_logs(&mut self.logs);
        // A graceful stop is underway (ADR-0071): finish it once the agent has
        // stopped, or kill it when the bound runs out.
        if let Some(deadline) = pending.stopping {
            let finished = pending.task.is_finished();
            if finished || Instant::now() >= deadline {
                self.cancel_job().await;
                if !finished {
                    self.status = format!(
                        "The agent did not stop within {}s — killed it. Your draft and saved checkpoints are preserved.",
                        yokai::abort::STOP_BOUND.as_secs()
                    );
                }
                return true;
            }
            return changed;
        }
        if !pending.task.is_finished() {
            return changed;
        }
        let Some(mut pending) = self.pending.take() else {
            return true;
        };
        let kind = pending.kind;
        let preview = self.trail.preview.take();
        let result = (&mut pending.task).await;
        while let Ok(chunk) = pending.logs.try_recv() {
            self.logs.push_str(&chunk);
        }
        trim_logs(&mut self.logs);
        let outcome = match result {
            Ok(JobResult::Sensors(draft, result)) => {
                self.sensors = Some(*draft);
                result
            }
            Ok(JobResult::Assessment(draft, result)) => {
                self.assessment = Some(draft);
                result
            }
            Ok(JobResult::Environment(result)) => {
                self.environment_ready = result.is_ok();
                result
            }
            Ok(JobResult::Ready(result)) => result.map(|evidence| {
                self.ready = true;
                self.ready_evidence = evidence;
            }),
            Ok(JobResult::Dockerfile(result)) => result.and_then(|proposal| {
                if proposal.environment != yokai::gate_review::environment_fingerprint(&self.cfg)? {
                    bail!("environment changed during proposal; retry with the new settings");
                }
                self.build_review = Some(proposal.environment);
                self.dockerfile = Some((proposal.original, proposal.dockerfile));
                self.status = proposal.rationale;
                Ok(())
            }),
            Err(error) => Err(error.into()),
        };
        self.focus = 0;
        self.error = false;
        self.failed = None;
        if let Err(error) = outcome {
            self.start_requested = false;
            self.status = format!("{error:#}");
            // Failed environment inspection proposes a remedy, never builds it.
            if kind == JobKind::Environment && self.cfg.sandbox.enabled {
                if let Err(error) = self.propose_environment(self.status.clone()) {
                    self.status = format!("{error:#}");
                    self.error = true;
                    self.failed = Some(JobKind::Dockerfile);
                }
            } else {
                self.error = true;
                self.failed = Some(kind);
            }
            if self.pending.is_none() {
                self.trail.states[self.step.index()] = timeline::State::Failed;
            }
            if let Some(step) = preview {
                let _ = self.visit(step);
            }
            return true;
        }
        let next = match kind {
            JobKind::Smoke => {
                let passed = self
                    .sensors
                    .as_ref()
                    .and_then(|d| d.smoke.as_ref())
                    .is_some_and(|s| s.results.iter().all(|r| r.passed));
                if passed {
                    self.save_gate(false).await
                } else {
                    self.status = "Checks failed. Review their output; repair script/environment defects or acknowledge genuine product failures.".into();
                    self.error = true;
                    self.trail.states[Step::Sensors.index()] = timeline::State::Failed;
                    Ok(())
                }
            }
            JobKind::Environment | JobKind::Build => {
                self.complete_step(Step::Sandbox);
                self.next_needed()
            }
            JobKind::Ready => {
                self.complete_step(Step::Ready);
                self.status.clear();
                Ok(())
            }
            JobKind::Generate => {
                self.after_suggestion();
                Ok(())
            }
            JobKind::Dockerfile => {
                self.changed(Step::Sandbox);
                Ok(())
            }
        };
        if let Err(error) = next {
            self.status = format!("{error:#}");
            self.error = true;
            self.trail.states[self.step.index()] = timeline::State::Failed;
        }
        if let Some(step) = preview {
            let _ = self.visit(step);
        }
        true
    }
    /// Generated choices are drafts in both paces. Only approval records them.
    pub(super) fn after_suggestion(&mut self) {
        self.changed(self.step);
        self.auto = false;
        self.status.clear();
        if self.step == Step::Assessment {
            if let Some(draft) = &self.assessment {
                if !assessment_suggestion_ready(draft) {
                    self.status = assessment_gap(&draft.scope, &draft.choices);
                }
            }
        }
    }
    pub(super) async fn save_gate(&mut self, failing: bool) -> Result<()> {
        self.reload()?;
        let draft = self.sensors.as_ref().context("no sensor draft")?;
        let before = evidence::product(&self.cfg).await;
        let reusable = !failing
            && before.is_some()
            && draft.smoke.as_ref().is_some_and(|s| s.product == before);
        draft.save(&self.cfg, failing)?;
        self.evidence = if reusable {
            evidence::Evidence::capture(&self.cfg).await
        } else {
            None
        };
        if let Some(draft) = &mut self.sensors {
            draft.original = draft.review()?.scripts;
            draft.proposal.removals.clear();
        }
        self.environment_ready = true;
        self.runtime.accept_gate_metadata(&self.cfg)?;
        self.complete_step(Step::Sensors);
        self.complete_step(Step::Sandbox);
        self.status = "Reviewed gate saved.".into();
        self.next_needed()
    }
    pub(super) fn check(&mut self, environment: bool) -> Result<()> {
        self.reload()?;
        if !environment {
            if self.trail.states[..4]
                .iter()
                .any(|state| matches!(state, timeline::State::Review | timeline::State::Failed))
            {
                return self.next_needed();
            }
            yokai::gate_review::check(&self.cfg)?;
            yokai::assessment::check(&self.cfg)?;
        }
        let cfg = self.cfg.clone();
        let host = self.host;
        let evidence = self.evidence.clone();
        self.start(
            if environment {
                JobKind::Environment
            } else {
                JobKind::Ready
            },
            move |logs| {
                tokio::spawn(async move {
                    let result = async {
                        let before = evidence::Evidence::capture(&cfg).await;
                        let reuse = !environment && evidence.is_some() && before == evidence;
                        if reuse {
                            // Keep the environment child protocol compatible with existing
                            // Linux harnesses; validate the shared-folder approvals here.
                            yokai::gate_review::check(&cfg)?;
                            yokai::assessment::check(&cfg)?;
                            let _ = logs.send(
                                "Reusing successful smoke checks from this preparation session\n"
                                    .into(),
                            );
                        }
                        let operation = if environment || reuse {
                            "environment"
                        } else {
                            "readiness"
                        };
                        let mut args = child_args(&cfg, host, operation);
                        let lease = tempfile::Builder::new()
                            .prefix(".yokai-preparation-job-")
                            .tempdir_in(&cfg.working_folder)?;
                        args.extend([
                            "--preparation-lease".into(),
                            lease.path().display().to_string(),
                        ]);
                        let (code, tail) =
                            jobs::command(&std::env::current_exe()?, &args, &cfg.repo, None, &logs)
                                .await?;
                        if code != Some(0) {
                            bail!(
                                "{} checks failed:\n{}",
                                if environment {
                                    "Environment"
                                } else {
                                    "Readiness"
                                },
                                tail
                            );
                        }
                        let after = evidence::Evidence::capture(&cfg).await;
                        if !environment && before != after {
                            bail!(
                                "repository changed during readiness checks; retry before starting"
                            );
                        }
                        Ok(after)
                    }
                    .await;
                    if environment {
                        JobResult::Environment(result.map(|_| ()))
                    } else {
                        JobResult::Ready(result)
                    }
                })
            },
        );
        Ok(())
    }
    pub(super) fn propose_environment(&mut self, feedback: String) -> Result<()> {
        self.reload()?;
        let cfg = self.cfg.clone();
        let connector = self.turn_connector();
        self.start(JobKind::Dockerfile, move |logs| {
            tokio::spawn(async move {
                JobResult::Dockerfile(
                    sandbox_proposal::generate(&cfg, connector.as_ref(), &feedback, &logs).await,
                )
            })
        });
        Ok(())
    }
    pub(super) fn approve_build(&mut self) -> Result<()> {
        self.reload()?;
        if self.build_review.as_deref()
            != Some(yokai::gate_review::environment_fingerprint(&self.cfg)?.as_str())
        {
            bail!("environment changed during review; reload and inspect it before building");
        }
        if let Some((original, edited)) = &self.dockerfile {
            let path = self.cfg.sandbox_dockerfile();
            let current = match std::fs::read_to_string(&path) {
                Ok(t) => t,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(e.into()),
            };
            if current != *original {
                bail!("Dockerfile changed during review; reload before building");
            }
            invalidate_environment(&self.cfg)?;
            std::fs::create_dir_all(self.cfg.project_home())?;
            std::fs::write(path, edited)?;
            self.dockerfile = None;
        }
        self.evidence = None;
        self.build()
    }
    pub(super) fn retry(&mut self) -> Result<()> {
        self.error = false;
        match self.failed.take() {
            Some(JobKind::Generate) => self.generate(String::new()),
            Some(JobKind::Dockerfile) => self.propose_environment(self.status.clone()),
            Some(JobKind::Build) => {
                self.build_review = Some(yokai::gate_review::environment_fingerprint(&self.cfg)?);
                self.status = "Review the Dockerfile and approve another build.".into();
                Ok(())
            }
            Some(JobKind::Smoke) => {
                self.status = "Review the commands before trying again.".into();
                Ok(())
            }
            Some(JobKind::Environment) => self.check(true),
            Some(JobKind::Ready) => self.check(false),
            None => {
                self.auto = true;
                Ok(())
            }
        }
    }
    pub(super) fn actions(&self) -> Vec<(char, &'static str)> {
        let mut actions = self.step_actions();
        if self.pending.is_none()
            && self.confirm.is_none()
            && self.input.is_none()
            && !self.expanded
            && self.step != Step::Runtime
            && self.previous_step().is_some()
        {
            actions.push(('B', "Back"));
        }
        actions
    }
    fn step_actions(&self) -> Vec<(char, &'static str)> {
        if self.pending.is_some() {
            return if self.trail.preview.is_some() {
                vec![('v', "Back to work"), ('e', "Edit (cancel work)")]
            } else {
                vec![
                    (
                        'h',
                        if self.expanded {
                            "Hide details"
                        } else {
                            "Details"
                        },
                    ),
                    ('c', "Cancel"),
                ]
            };
        }
        if self.confirm.is_some() {
            return vec![('y', "Confirm"), ('n', "Back")];
        }
        if self.input.is_some() {
            return vec![];
        }
        if self.step == Step::Runtime && self.choosing_style {
            return vec![('o', "One model"), ('u', "Use tiers")];
        }
        if self.expanded {
            let mut actions = vec![('h', "Back")];
            match self.step {
                Step::Runtime => {
                    actions.extend([
                        ('e', "More settings"),
                        ('t', "Change theme"),
                        ('l', "Reload"),
                    ]);
                }
                Step::Sandbox => actions.extend([
                    ('d', "Edit Dockerfile"),
                    ('R', "Runtime settings"),
                    ('l', "Reload"),
                ]),
                Step::Sensors => {
                    if self
                        .sensors
                        .as_ref()
                        .is_some_and(|draft| self.row < draft.proposal.scripts.len())
                    {
                        actions.push(('e', "Edit selected script"));
                    }
                    actions.extend([('R', "Runtime settings"), ('l', "Reload")]);
                }
                Step::Assessment => actions.extend([
                    ('w', "Change tier"),
                    ('e', "Edit reason"),
                    ('R', "Runtime settings"),
                ]),
                Step::Ready if self.method_issue.is_some() => {
                    actions.push(('R', "Runtime settings"))
                }
                Step::Ready => actions.extend([
                    ('R', "Runtime settings"),
                    ('S', "Review sensors"),
                    ('P', "Review assessments"),
                ]),
            }
            return actions;
        }
        if let Some(kind) = self.failed {
            return if matches!(kind, JobKind::Generate | JobKind::Dockerfile) {
                vec![('x', "Retry"), ('r', "Request changes"), ('h', "Details")]
            } else {
                vec![('x', "Retry"), ('h', "Details")]
            };
        }
        match self.step {
            Step::Runtime if self.editing_tier.is_some() => vec![('n', "Done"), ('h', "Details")],
            Step::Runtime => {
                vec![
                    (
                        'n',
                        if self.method_issue.is_some() {
                            "Save settings"
                        } else {
                            "Save and continue"
                        },
                    ),
                    if self.runtime.use_tiers {
                        ('C', "One model or tiers")
                    } else {
                        ('T', "Use tiers")
                    },
                    ('h', "Details"),
                ]
            }
            Step::Sandbox if self.environment_ready && self.build_review.is_none() => {
                vec![('n', "Continue"), ('h', "Details")]
            }
            Step::Sandbox if self.build_review.is_some() => vec![
                ('b', "Approve and build"),
                ('r', "Request changes"),
                ('h', "Details"),
            ],
            Step::Sandbox => vec![('x', "Retry"), ('h', "Details")],
            Step::Sensors => {
                let Some(draft) = &self.sensors else {
                    return vec![('x', "Retry"), ('h', "Details")];
                };
                if draft.proposal.scripts.is_empty() {
                    // No checks is a choice, not a dead end: the agent proposal is
                    // optional and the run can go on without sensors.
                    let skip = if yokai::gate_review::runs_without_checks(&self.cfg) {
                        ('n', "Continue")
                    } else {
                        ('o', "Continue without checks")
                    };
                    return vec![
                        skip,
                        ('p', "Propose with the agent"),
                        ('l', "Reload"),
                        ('h', "Details"),
                    ];
                }
                let mut actions = vec![];
                if self.trail.states[Step::Sensors.index()] == timeline::State::Complete {
                    actions.push(('n', "Continue"));
                } else if draft.review().is_ok() && !draft.proposal.scripts.is_empty() {
                    if let Some(smoke) = &draft.smoke {
                        if smoke.results.iter().any(|r| !r.passed)
                            && !smoke.results.iter().any(crate::sensor_setup::script_defect)
                        {
                            actions.push(('a', "Review failing checks"));
                        } else {
                            actions.push(('s', "Approve and test"));
                        }
                    } else {
                        actions.push(('s', "Approve and test"));
                    }
                }
                actions.extend([('r', "Request changes"), ('h', "Details")]);
                actions
            }
            Step::Assessment
                if self
                    .assessment
                    .as_ref()
                    .is_some_and(|draft| !assessment_suggestion_ready(draft)) =>
            {
                vec![
                    ('m', "Use defaults"),
                    ('p', "Propose with the agent"),
                    ('h', "Details"),
                ]
            }
            Step::Assessment => vec![
                if self.trail.states[Step::Assessment.index()] == timeline::State::Complete {
                    ('n', "Continue")
                } else {
                    ('a', "Approve and continue")
                },
                ('r', "Request changes"),
                ('h', "Details"),
            ],
            Step::Ready if self.method_issue.is_some() => {
                vec![('q', "Save and exit"), ('R', "Setup"), ('h', "Details")]
            }
            Step::Ready if self.ready => {
                let mut actions = vec![('s', "Start run")];
                // A flag on this launch decides it; then there is nothing to choose here.
                if self.overrides.token_savings.is_none() {
                    actions.push(if self.cfg.token_savings {
                        ('y', "Token savings: on")
                    } else {
                        ('y', "Token savings: off")
                    });
                }
                actions.extend([('q', "Save and exit"), ('h', "Details")]);
                actions
            }
            Step::Ready => vec![
                ('n', "Check readiness"),
                ('q', "Save and exit"),
                ('h', "Details"),
            ],
        }
    }
    pub(super) fn review_text(&self, theme: &yokai::tui::Theme) -> Vec<Line<'static>> {
        if self.expanded {
            return self.full_details(theme);
        }
        let mut text = vec![];
        match self.step {
            Step::Runtime => text = self.full_details(theme),
            Step::Sensors => text = self.sensor_detail(theme),
            Step::Sandbox => {
                text.push(
                    format!(
                        "Environment: {:?} · {}",
                        self.cfg.sandbox.backend,
                        self.cfg.sandbox.resolved_image()
                    )
                    .into(),
                );
                if let Some((_, body)) = &self.dockerfile {
                    text.push("Approve and build saves this Dockerfile, builds the image and replaces the named sandbox. Existing smoke approval is invalidated.".into());
                    text.push("".into());
                    text.extend(body.lines().map(|s| Line::from(s.to_owned())));
                } else if self.build_review.is_some() {
                    text.push("Approve and build rebuilds this image and replaces the named sandbox. Existing smoke approval is invalidated.".into());
                    text.extend(
                        std::fs::read_to_string(self.cfg.sandbox_dockerfile())
                            .unwrap_or_default()
                            .lines()
                            .map(|s| Line::from(s.to_owned())),
                    );
                } else {
                    text.push("Checking the selected environment…".into());
                }
            }
            Step::Assessment => text = self.phase_detail(theme),
            Step::Ready => text = self.full_details(theme),
        }
        text
    }
}
/// Give every phase that has no tier the default one, without an agent turn.
/// Phases that already have a choice keep it.
pub(super) fn fill_default_tier(draft: &mut assessment::Draft) {
    for id in draft.scope.keys() {
        let choice = draft.choices.entry(id.clone()).or_default();
        if choice.tier.is_none() {
            choice.tier = Some(yokai::ModelTier::Medium);
        }
        if choice.reason.as_deref().is_none_or(|r| r.trim().is_empty()) {
            choice.reason = Some("Default tier, chosen in setup".into());
        }
    }
}

fn assessment_suggestion_ready(draft: &assessment::Draft) -> bool {
    proposal_ready(&draft.scope, &draft.choices)
}

pub(super) fn proposal_ready(
    scope: &std::collections::BTreeMap<String, String>,
    choices: &std::collections::BTreeMap<String, yokai::config::PhaseOverride>,
) -> bool {
    !scope.is_empty()
        && choices.keys().eq(scope.keys())
        && choices.values().all(|choice| {
            choice.tier.is_some()
                && choice
                    .reason
                    .as_deref()
                    .is_some_and(|reason| !reason.trim().is_empty())
        })
}

pub(super) fn assessment_gap(
    scope: &std::collections::BTreeMap<String, String>,
    choices: &std::collections::BTreeMap<String, yokai::config::PhaseOverride>,
) -> String {
    let missing: Vec<&str> = scope
        .keys()
        .filter(|id| !choices.contains_key(*id))
        .map(String::as_str)
        .collect();
    if !missing.is_empty() {
        return format!(
            "Suggestion is missing {}: proposal must cover exactly the unfinished phase IDs.",
            missing.join(", ")
        );
    }
    let extra: Vec<&str> = choices
        .keys()
        .filter(|id| !scope.contains_key(*id))
        .map(String::as_str)
        .collect();
    if !extra.is_empty() {
        return format!(
            "Suggestion includes {}: proposal must cover exactly the unfinished phase IDs.",
            extra.join(", ")
        );
    }
    for (id, choice) in choices {
        if choice.tier.is_none()
            || choice
                .reason
                .as_deref()
                .is_none_or(|reason| reason.trim().is_empty())
        {
            return format!("{id} needs a tier and a concrete assessment reason.");
        }
    }
    "Suggestion is incomplete.".into()
}

fn trim_logs(logs: &mut String) {
    if logs.len() > 128 * 1024 {
        let mut at = logs.len() - 128 * 1024;
        while !logs.is_char_boundary(at) {
            at += 1;
        }
        logs.drain(..at);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };

    struct Proposer {
        calls: AtomicUsize,
        fail: bool,
    }
    #[async_trait::async_trait]
    impl tori::AgentConnector for Proposer {
        async fn run_turn(
            &self,
            request: tori::TurnRequest,
            events: tokio::sync::mpsc::Sender<tori::ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            assert!(matches!(
                request.permission,
                tori::PermissionMode::ApproveReads
            ));
            let text = if request.prompt.contains("two string fields") {
                r#"{"rationale":"Install repository prerequisites","dockerfile":"FROM node:22\n"}"#
            } else if self.fail {
                "invalid proposal"
            } else {
                r##"{"rationale":"Use project check","scripts":{"10-check.sh":{"content":"bash check.sh\n","source":"check.sh","covers":"bar","prerequisites":[]}},"removals":{},"gaps":[],"exclusions":[]}"##
            };
            events
                .send(tori::ProgressEvent::AgentText(text.into()))
                .await?;
            Ok(tori::TurnSummary::default())
        }
        fn for_parallel(&self) -> Box<dyn tori::AgentConnector> {
            Box::new(Self {
                calls: AtomicUsize::new(0),
                fail: self.fail,
            })
        }
    }
    async fn complete(wizard: &mut Wizard) {
        tokio::time::timeout(Duration::from_secs(5), async {
            while wizard.pending.is_some() {
                tokio::task::yield_now().await;
                wizard.poll_job().await;
            }
        })
        .await
        .unwrap();
    }
    #[tokio::test]
    async fn missing_sensors_are_proposed_only_on_request_and_wait_for_command_approval() {
        let (dir, overrides) = super::super::tests::fixture();
        std::fs::remove_file(dir.path().join(".koi/sensors/10-check.sh")).unwrap();
        let proposer = Arc::new(Proposer {
            calls: AtomicUsize::new(0),
            fail: false,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none(), "no agent turn starts unasked");
        wizard.generate(String::new()).unwrap();
        complete(&mut wizard).await;
        wizard.advance().unwrap();
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 1);
        assert_eq!(wizard.actions()[0].1, "Approve and test");
        assert!(!dir.path().join(".koi/sensors/10-check.sh").exists());
        assert!(yokai::gate_review::check(&wizard.cfg).is_err());
    }
    #[tokio::test]
    async fn failed_generation_retries_once_then_stays_open() {
        let (dir, overrides) = super::super::tests::fixture();
        std::fs::remove_file(dir.path().join(".koi/sensors/10-check.sh")).unwrap();
        let proposer = Arc::new(Proposer {
            calls: AtomicUsize::new(0),
            fail: true,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none(), "no agent turn starts unasked");
        wizard.generate(String::new()).unwrap();
        complete(&mut wizard).await;
        wizard.advance().unwrap();
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 2);
        assert_eq!(wizard.actions()[0].1, "Retry");
        assert!(wizard.pending.is_none());
    }
    #[tokio::test]
    async fn approved_successful_smoke_saves_and_advances_without_a_second_confirmation() {
        let (dir, overrides) = super::super::tests::fixture();
        std::fs::write(dir.path().join("check.sh"), "exit 0\n").unwrap();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none());
        wizard.smoke().unwrap();
        complete(&mut wizard).await;
        assert!(yokai::gate_review::check(&wizard.cfg).is_ok());
        assert_eq!(wizard.step, Step::Ready);
        assert!(wizard.confirm.is_none());
    }
    #[tokio::test]
    async fn failing_smoke_never_autosaves_or_regenerates() {
        let (dir, overrides) = super::super::tests::fixture();
        std::fs::write(dir.path().join("check.sh"), "exit 1\n").unwrap();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.smoke().unwrap();
        complete(&mut wizard).await;
        assert_eq!(wizard.step, Step::Sensors);
        assert_eq!(wizard.actions()[0].1, "Review failing checks");
        assert!(yokai::gate_review::check(&wizard.cfg).is_err());
        assert!(wizard.pending.is_none());
    }
    #[tokio::test]
    async fn smoke_reuse_detects_product_changes_and_ignores_assessment_saves() {
        let (dir, overrides) = super::super::tests::fixture();
        std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir.path())
            .status()
            .unwrap();
        std::fs::write(dir.path().join("check.sh"), "exit 0\n").unwrap();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.smoke().unwrap();
        complete(&mut wizard).await;
        let receipt = wizard.evidence.as_ref().expect("reusable smoke");
        assert!(evidence::Evidence::capture(&wizard.cfg).await.as_ref() == Some(receipt));
        std::fs::write(wizard.cfg.working_folder.join("yokai.yml"), "phases: {}\n").unwrap();
        assert!(evidence::Evidence::capture(&wizard.cfg).await.as_ref() == Some(receipt));
        std::fs::write(dir.path().join("check.sh"), "exit 1\n").unwrap();
        assert!(evidence::Evidence::capture(&wizard.cfg).await.as_ref() != Some(receipt));
    }
    #[tokio::test]
    async fn sandbox_failure_proposes_a_dockerfile_but_never_saves_or_builds_it() {
        let (dir, overrides) = super::super::tests::fixture();
        std::fs::write(
            dir.path().join(".koi/yokai.yml"),
            "agent: unavailable\nsandbox: {enabled: true, image: example}\n",
        )
        .unwrap();
        let proposer = Arc::new(Proposer {
            calls: AtomicUsize::new(0),
            fail: false,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.start(JobKind::Environment, |_| {
            tokio::spawn(async { JobResult::Environment(Err(anyhow::anyhow!("image missing"))) })
        });
        complete(&mut wizard).await;
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 1);
        assert!(wizard.dockerfile.is_some());
        assert_eq!(wizard.actions()[0].1, "Approve and build");
        assert!(!wizard.cfg.sandbox_dockerfile().exists());
        assert!(wizard.pending.is_none());
    }

    #[test]
    fn only_contextual_controls_are_visible_and_review_does_not_offer_start() {
        let (_dir, overrides) = super::super::tests::fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        assert_eq!(
            wizard
                .actions()
                .iter()
                .map(|(_, label)| *label)
                .collect::<Vec<_>>(),
            ["Approve and test", "Request changes", "Details", "Back"]
        );
        wizard.expanded = true;
        assert_eq!(wizard.actions()[0].1, "Back");
    }

    #[tokio::test]
    async fn complete_assessments_wait_for_approval_in_both_paces() {
        for detail in [false, true] {
            let (_dir, overrides) = super::super::tests::tiered_fixture();
            open_assessment(&overrides);
            let path = overrides.working_folder.join("yokai.yml");
            let original = std::fs::read(&path).unwrap();
            let mut wizard = Wizard::new(&overrides, false, false).unwrap();
            wizard.connector = Arc::new(AssessmentProposer);
            wizard.advance().unwrap();
            assert!(wizard.pending.is_none(), "no agent turn starts unasked");
            wizard.generate(String::new()).unwrap();
            complete(&mut wizard).await;
            wizard.advance().unwrap();
            assert_eq!(wizard.step, Step::Assessment);
            assert_eq!(wizard.actions()[0].1, "Approve and continue");
            assert!(!wizard.auto && !wizard.ready && !wizard.start_requested);
            assert_eq!(std::fs::read(&path).unwrap(), original);
            let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
            let mut terminal = ratatui::Terminal::new(backend).unwrap();
            press(&mut wizard, &mut terminal, KeyCode::Char('d')).await;
            wizard.advance().unwrap();
            assert_eq!(
                std::fs::read(&path).unwrap(),
                original,
                "changing pace is not approval"
            );
            if detail {
                frame_text(&mut wizard, 80, 24);
                let hit = wizard
                    .actions
                    .iter()
                    .find(|(_, key)| *key == 'a')
                    .unwrap()
                    .0;
                wizard
                    .handle(
                        Event::Mouse(event::MouseEvent {
                            kind: MouseEventKind::Down(MouseButton::Left),
                            column: hit.x,
                            row: hit.y,
                            modifiers: event::KeyModifiers::NONE,
                        }),
                        &mut terminal,
                    )
                    .await
                    .unwrap();
            } else {
                press(&mut wizard, &mut terminal, KeyCode::Enter).await;
            }
            assert!(yokai::assessment::check(&wizard.cfg).is_ok());
            assert_eq!(wizard.step, Step::Ready);
        }
    }

    #[tokio::test]
    async fn editing_an_approved_assessment_requires_new_approval_and_cancel_preserves_disk() {
        let (_dir, overrides) = super::super::tests::fixture();
        let path = overrides.working_folder.join("yokai.yml");
        let original = std::fs::read(&path).unwrap();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.select(Step::Assessment).unwrap();
        wizard.advance().unwrap();
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Char('h')).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('w')).await;
        assert_eq!(
            wizard.assessment.as_ref().unwrap().choices["P2"].tier,
            Some(ModelTier::Ultra)
        );
        press(&mut wizard, &mut terminal, KeyCode::Esc).await;
        wizard.advance().unwrap();
        assert_eq!(wizard.step, Step::Assessment);
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let exit = wizard
            .handle(
                Event::Key(event::KeyEvent::new(
                    KeyCode::Esc,
                    event::KeyModifiers::NONE,
                )),
                &mut terminal,
            )
            .await
            .unwrap();
        assert_eq!(exit, Some(false));
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }

    #[tokio::test]
    async fn every_setup_entry_waits_after_readiness() {
        let (_dir, overrides) = super::super::tests::fixture();
        for menu in [false, true] {
            let mut wizard = Wizard::new(&overrides, false, menu).unwrap();
            wizard.select(Step::Ready).unwrap();
            wizard.start(JobKind::Ready, |_| {
                tokio::spawn(async { JobResult::Ready(Ok(None)) })
            });
            complete(&mut wizard).await;
            assert!(wizard.ready && !wizard.start_requested);
            assert_eq!(wizard.actions()[0].1, "Start run");
        }
    }

    #[tokio::test]
    async fn final_review_links_back_and_only_start_run_releases_execution() {
        let (dir, overrides) = super::super::tests::tiered_fixture();
        std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir.path())
            .status()
            .unwrap();
        std::fs::write(dir.path().join("check.sh"), "exit 0\n").unwrap();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.smoke().unwrap();
        complete(&mut wizard).await;
        // A gate checkpoint must not make the runtime draft look concurrently edited.
        wizard.runtime.reviewed_value(&wizard.cfg).unwrap();
        let evidence = evidence::Evidence::capture(&wizard.cfg).await;
        assert!(evidence.is_some());
        wizard.start(JobKind::Ready, |_| {
            tokio::spawn(async { JobResult::Ready(Ok(evidence)) })
        });
        complete(&mut wizard).await;
        assert!(!wizard.start_requested);
        let screen = frame_text(&mut wizard, 100, 32);
        assert!(
            screen.contains("P2: high") && screen.contains("passed"),
            "{screen}"
        );
        let hit = wizard
            .actions
            .iter()
            .find(|(_, key)| *key == '3')
            .unwrap()
            .0;
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(std::io::stdout()))
                .unwrap();
        wizard
            .handle(
                Event::Mouse(event::MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: hit.x,
                    row: hit.y,
                    modifiers: event::KeyModifiers::NONE,
                }),
                &mut terminal,
            )
            .await
            .unwrap();
        wizard.advance().unwrap();
        assert_eq!(wizard.step, Step::Assessment);
        assert!(wizard.pending.is_none());
        wizard.visit(Step::Ready).unwrap();
        let result = wizard
            .handle(
                Event::Key(event::KeyEvent::new(
                    KeyCode::Char('s'),
                    event::KeyModifiers::NONE,
                )),
                &mut terminal,
            )
            .await
            .unwrap();
        assert_eq!(result, Some(true));
    }

    #[test]
    fn one_model_on_the_host_is_three_steps_and_needs_no_phase_tier() {
        let (_dir, overrides) = super::super::tests::fixture();
        open_assessment(&overrides);
        let wizard = Wizard::new(&overrides, false, false).unwrap();
        assert_eq!(wizard.steps(), [Step::Runtime, Step::Sensors, Step::Ready]);
        assert!(yokai::assessment::check(&wizard.cfg).is_ok());
        assert_eq!(wizard.step, Step::Ready, "nothing is left to review");
    }

    #[test]
    fn tiers_bring_the_phase_step_and_a_sandbox_brings_the_environment_step() {
        let (dir, overrides) = super::super::tests::tiered_fixture();
        let wizard = Wizard::new(&overrides, false, false).unwrap();
        assert_eq!(
            wizard.steps(),
            [Step::Runtime, Step::Sensors, Step::Assessment, Step::Ready]
        );
        std::fs::write(
            dir.path().join(".koi/yokai.yml"),
            "agent: unavailable\nsandbox: {enabled: true, image: example}\n",
        )
        .unwrap();
        let wizard = Wizard::new(&overrides, false, false).unwrap();
        assert_eq!(
            wizard.steps(),
            [Step::Runtime, Step::Sandbox, Step::Sensors, Step::Ready]
        );
    }

    #[tokio::test]
    async fn use_defaults_completes_the_phases_without_an_agent_turn() {
        let (_dir, overrides) = super::super::tests::tiered_fixture();
        open_assessment(&overrides);
        let proposer = Arc::new(Proposer {
            calls: AtomicUsize::new(0),
            fail: false,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.advance().unwrap();
        assert_eq!(wizard.actions()[0].1, "Use defaults");
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Char('m')).await;
        assert!(wizard.pending.is_none());
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 0);
        assert_eq!(wizard.actions()[0].1, "Approve and continue");
        assert_eq!(
            wizard.assessment.as_ref().unwrap().choices["P2"].tier,
            Some(ModelTier::High),
            "a tier already chosen is kept"
        );
        press(&mut wizard, &mut terminal, KeyCode::Char('a')).await;
        assert!(yokai::assessment::check(&wizard.cfg).is_ok());
        assert_eq!(wizard.step, Step::Ready);
    }

    #[tokio::test]
    async fn checks_are_optional_and_the_choice_is_saved() {
        let (dir, overrides) = super::super::tests::fixture();
        std::fs::remove_file(dir.path().join(".koi/sensors/10-check.sh")).unwrap();
        let proposer = Arc::new(Proposer {
            calls: AtomicUsize::new(0),
            fail: false,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.advance().unwrap();
        assert_eq!(wizard.step, Step::Sensors);
        assert_eq!(
            wizard
                .actions()
                .iter()
                .map(|(_, label)| *label)
                .collect::<Vec<_>>(),
            [
                "Continue without checks",
                "Propose with the agent",
                "Reload",
                "Details",
                "Back"
            ]
        );
        assert!(yokai::gate_review::check(&wizard.cfg).is_err());
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 0);
        assert!(wizard.pending.is_none());
        assert!(yokai::gate_review::runs_without_checks(&wizard.cfg));
        assert_eq!(wizard.step, Step::Ready);
        // The saved choice survives a new visit, and can still be changed.
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        assert_eq!(wizard.step, Step::Ready);
        wizard.select(Step::Sensors).unwrap();
        assert_eq!(wizard.actions()[0].1, "Continue");
        assert_eq!(wizard.actions()[1].1, "Propose with the agent");
    }

    #[tokio::test]
    async fn a_proposal_takes_optional_instructions_first() {
        let (dir, overrides) = super::super::tests::fixture();
        std::fs::remove_file(dir.path().join(".koi/sensors/10-check.sh")).unwrap();
        let proposer = Arc::new(GapProposer {
            calls: AtomicUsize::new(0),
            prompts: std::sync::Mutex::new(Vec::new()),
            body: r##"{"rationale":"Use project check","scripts":{"10-check.sh":{"content":"bash check.sh\n","source":"check.sh","covers":"bar","prerequisites":[]}},"removals":{},"gaps":[],"exclusions":[]}"##,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.advance().unwrap();
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Char('p')).await;
        assert!(wizard.pending.is_none(), "asking opens the field first");
        assert!(frame_text(&mut wizard, 100, 30).contains("Instructions for the agent"));
        for ch in "only unit tests".chars() {
            press(&mut wizard, &mut terminal, KeyCode::Char(ch)).await;
        }
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        complete(&mut wizard).await;
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 1);
        assert!(
            proposer.prompts.lock().unwrap()[0].contains("only unit tests"),
            "the instructions reach the agent"
        );
        assert_eq!(wizard.actions()[0].1, "Approve and test");
    }

    #[tokio::test]
    async fn token_savings_is_asked_on_the_start_screen_and_saved() {
        let (_dir, mut overrides) = super::super::tests::fixture();
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.select(Step::Ready).unwrap();
        wizard.start(JobKind::Ready, |_| {
            tokio::spawn(async { JobResult::Ready(Ok(None)) })
        });
        complete(&mut wizard).await;
        assert_eq!(wizard.actions()[1].1, "Token savings: off");
        assert!(frame_text(&mut wizard, 100, 32).contains("Token savings is off"));
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Char('y')).await;
        assert!(wizard.cfg.token_savings);
        assert_eq!(wizard.actions()[1].1, "Token savings: on");
        assert!(wizard.ready, "the choice does not undo readiness");
        assert_eq!(wizard.actions()[0].1, "Start run");
        wizard.runtime.reviewed_value(&wizard.cfg).unwrap();
        assert!(
            Wizard::new(&overrides, false, false)
                .unwrap()
                .cfg
                .token_savings
        );
        // A flag on this launch decides it, so the screen does not ask.
        overrides.token_savings = Some(false);
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.select(Step::Ready).unwrap();
        wizard.start(JobKind::Ready, |_| {
            tokio::spawn(async { JobResult::Ready(Ok(None)) })
        });
        complete(&mut wizard).await;
        assert_eq!(wizard.actions()[1].1, "Save and exit");
    }

    fn open_assessment(overrides: &Overrides) {
        let cfg = Wizard::new(overrides, false, false).unwrap().cfg;
        yokai::gate_review::record(&cfg, &yokai::gate_review::capture(&cfg).unwrap()).unwrap();
        std::fs::write(
            overrides.working_folder.join("yokai.yml"),
            "phases:\n  P2: {tier: high}\n  P3: {tier: high, reason: Visual contract}\n",
        )
        .unwrap();
    }

    #[tokio::test]
    async fn detail_during_an_assessment_keeps_the_job_running() {
        let (_dir, overrides) = super::super::tests::tiered_fixture();
        open_assessment(&overrides);
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = Arc::new(AssessmentProposer);
        assert_eq!(wizard.step, Step::Assessment);
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none(), "no agent turn starts unasked");
        wizard.generate(String::new()).unwrap();
        assert!(wizard.pending.is_some());
        assert!(frame_text(&mut wizard, 80, 24).contains("review and approve"));
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
        wizard
            .handle(
                Event::Key(KeyEvent::new(KeyCode::Char('d'), KeyModifiers::empty())),
                &mut terminal,
            )
            .await
            .unwrap();
        assert!(wizard.expanded);
        assert!(wizard.pending.is_some(), "d must not cancel the job");
        complete(&mut wizard).await;
        assert_eq!(wizard.step, Step::Assessment);
        assert!(wizard.expanded);
        assert!(yokai::assessment::check(&wizard.cfg).is_err());
    }

    #[tokio::test]
    async fn incomplete_assessment_omitting_a_reason_stays_open() {
        let (_dir, overrides) = super::super::tests::tiered_fixture();
        open_assessment(&overrides);
        let proposer = Arc::new(GapProposer {
            calls: AtomicUsize::new(0),
            prompts: std::sync::Mutex::new(Vec::new()),
            body: r#"{"P2":{"tier":"medium","reason":""},"P3":{"tier":"medium","reason":"Visual contract"}}"#,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none(), "no agent turn starts unasked");
        wizard.generate(String::new()).unwrap();
        complete(&mut wizard).await;
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 2);
        assert_eq!(wizard.step, Step::Assessment);
        assert!(yokai::assessment::check(&wizard.cfg).is_err());
        assert!(
            !wizard.status.contains("Enter accepts"),
            "an incomplete suggestion must not claim Enter accepts it\n{}",
            wizard.status
        );
        assert!(
            wizard.status.contains("concrete assessment reason"),
            "{}",
            wizard.status
        );
        let prompts = proposer.prompts.lock().expect("prompt log");
        assert!(
            prompts[1].contains("concrete assessment reason"),
            "the retry must tell the model the reason was blank\n{}",
            prompts[1]
        );
    }

    #[tokio::test]
    async fn incomplete_assessment_omitting_a_phase_stays_open() {
        let (_dir, overrides) = super::super::tests::tiered_fixture();
        open_assessment(&overrides);
        let proposer = Arc::new(GapProposer {
            calls: AtomicUsize::new(0),
            prompts: std::sync::Mutex::new(Vec::new()),
            body: r#"{"P2":{"tier":"medium","reason":"Interface state"}}"#,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none(), "no agent turn starts unasked");
        wizard.generate(String::new()).unwrap();
        complete(&mut wizard).await;
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 2);
        assert_eq!(wizard.step, Step::Assessment);
        assert!(yokai::assessment::check(&wizard.cfg).is_err());
        assert!(
            !wizard.status.contains("Enter accepts"),
            "{}",
            wizard.status
        );
        assert!(wizard.status.contains("missing P3"), "{}", wizard.status);
        let prompts = proposer.prompts.lock().expect("prompt log");
        assert!(
            prompts[1].contains("missing P3"),
            "the retry must name the phase the model dropped\n{}",
            prompts[1]
        );
    }

    #[tokio::test]
    async fn corrected_blank_reason_stays_approvable_and_then_saves() {
        let (_dir, overrides) = super::super::tests::tiered_fixture();
        open_assessment(&overrides);
        let proposer = Arc::new(GapProposer {
            calls: AtomicUsize::new(0),
            prompts: std::sync::Mutex::new(Vec::new()),
            body: r#"{"P2":{"tier":"medium","reason":""},"P3":{"tier":"medium","reason":"Visual contract"}}"#,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer;
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none(), "no agent turn starts unasked");
        wizard.generate(String::new()).unwrap();
        complete(&mut wizard).await;
        assert_eq!(
            wizard
                .actions()
                .iter()
                .map(|(_, label)| *label)
                .collect::<Vec<_>>(),
            ["Use defaults", "Propose with the agent", "Details", "Back"],
            "an incomplete draft cannot be approved; it offers ways to finish it"
        );
        assert!(wizard.failed.is_none());
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Char('a')).await;
        assert_eq!(wizard.step, Step::Assessment);
        assert!(yokai::assessment::check(&wizard.cfg).is_err());
        assert!(wizard.assessment.is_some(), "the draft is kept");
        press(&mut wizard, &mut terminal, KeyCode::Char('h')).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('e')).await;
        for ch in "Interface state".chars() {
            press(&mut wizard, &mut terminal, KeyCode::Char(ch)).await;
        }
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('h')).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('a')).await;
        assert!(yokai::assessment::check(&wizard.cfg).is_ok());
        assert_ne!(wizard.step, Step::Assessment);
    }

    #[tokio::test]
    async fn incomplete_assessment_names_the_gap_on_compact_and_tall() {
        let (_dir, overrides) = super::super::tests::tiered_fixture();
        open_assessment(&overrides);
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = Arc::new(GapProposer {
            calls: AtomicUsize::new(0),
            prompts: std::sync::Mutex::new(Vec::new()),
            body: r#"{"P2":{"tier":"medium","reason":"Interface state"}}"#,
        });
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none(), "no agent turn starts unasked");
        wizard.generate(String::new()).unwrap();
        complete(&mut wizard).await;
        for (width, height) in [(80u16, 24), (100, 40)] {
            let screen = frame_text(&mut wizard, width, height);
            assert!(
                screen.contains("missing P3"),
                "{width}x{height} status must name the gap\n{screen}"
            );
            assert!(
                !screen.contains("Enter accepts"),
                "{width}x{height} must not say Enter accepts an incomplete assessment\n{screen}"
            );
            assert!(screen.contains("Review phases"), "{screen}");
            assert!(screen.contains("Use defaults"), "{screen}");
            assert!(screen.contains("Esc"), "{screen}");
        }
    }

    #[tokio::test]
    async fn dropped_phase_can_be_added_without_discarding_a_hand_edit() {
        let (_dir, overrides) = super::super::tests::tiered_fixture();
        open_assessment(&overrides);
        let proposer = Arc::new(GapProposer {
            calls: AtomicUsize::new(0),
            prompts: std::sync::Mutex::new(Vec::new()),
            body: r#"{"P2":{"tier":"medium","reason":"Interface state"}}"#,
        });
        let mut wizard = Wizard::new(&overrides, false, false).unwrap();
        wizard.connector = proposer.clone();
        wizard.advance().unwrap();
        assert!(wizard.pending.is_none(), "no agent turn starts unasked");
        wizard.generate(String::new()).unwrap();
        complete(&mut wizard).await;
        assert_eq!(proposer.calls.load(Ordering::SeqCst), 2);
        let backend = ratatui::backend::CrosstermBackend::new(std::io::stdout());
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        press(&mut wizard, &mut terminal, KeyCode::Char('h')).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('e')).await;
        for _ in 0.."Interface state".len() {
            press(&mut wizard, &mut terminal, KeyCode::Backspace).await;
        }
        for ch in "Hand kept reason".chars() {
            press(&mut wizard, &mut terminal, KeyCode::Char(ch)).await;
        }
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        press(&mut wizard, &mut terminal, KeyCode::Down).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('w')).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('m')).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('e')).await;
        for ch in "Added by hand".chars() {
            press(&mut wizard, &mut terminal, KeyCode::Char(ch)).await;
        }
        press(&mut wizard, &mut terminal, KeyCode::Enter).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('h')).await;
        press(&mut wizard, &mut terminal, KeyCode::Char('a')).await;
        assert_eq!(
            proposer.calls.load(Ordering::SeqCst),
            2,
            "adding a phase must not request another suggestion"
        );
        assert!(yokai::assessment::check(&wizard.cfg).is_ok());
        let saved = std::fs::read_to_string(overrides.working_folder.join("yokai.yml")).unwrap();
        assert!(
            saved.contains("Hand kept reason"),
            "the hand edit must survive\n{saved}"
        );
        assert!(
            saved.contains("Added by hand"),
            "the dropped phase must be recorded\n{saved}"
        );
        assert!(
            !saved.contains("Interface state"),
            "requesting changes must not replace the hand edit\n{saved}"
        );
    }

    fn frame_text(wizard: &mut Wizard, width: u16, height: u16) -> String {
        let backend = ratatui::backend::TestBackend::new(width, height);
        let mut terminal = ratatui::Terminal::new(backend).unwrap();
        terminal.draw(|frame| wizard.draw(frame)).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .chunks(width as usize)
            .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    async fn press(wizard: &mut Wizard, terminal: &mut DefaultTerminal, code: KeyCode) {
        use ratatui::crossterm::event::{KeyEvent, KeyModifiers};
        wizard
            .handle(
                Event::Key(KeyEvent::new(code, KeyModifiers::empty())),
                terminal,
            )
            .await
            .unwrap();
    }

    struct GapProposer {
        calls: AtomicUsize,
        prompts: std::sync::Mutex<Vec<String>>,
        body: &'static str,
    }
    #[async_trait::async_trait]
    impl tori::AgentConnector for GapProposer {
        async fn run_turn(
            &self,
            request: tori::TurnRequest,
            events: tokio::sync::mpsc::Sender<tori::ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            assert!(matches!(
                request.permission,
                tori::PermissionMode::ApproveReads
            ));
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.prompts
                .lock()
                .expect("prompt log")
                .push(request.prompt);
            events
                .send(tori::ProgressEvent::AgentText(self.body.into()))
                .await?;
            Ok(tori::TurnSummary::default())
        }
        fn for_parallel(&self) -> Box<dyn tori::AgentConnector> {
            Box::new(Self {
                calls: AtomicUsize::new(0),
                prompts: std::sync::Mutex::new(Vec::new()),
                body: self.body,
            })
        }
    }

    struct AssessmentProposer;
    #[async_trait::async_trait]
    impl tori::AgentConnector for AssessmentProposer {
        async fn run_turn(
            &self,
            _request: tori::TurnRequest,
            events: tokio::sync::mpsc::Sender<tori::ProgressEvent>,
        ) -> Result<tori::TurnSummary> {
            events
                .send(tori::ProgressEvent::AgentText(
                    r#"{"P2":{"tier":"medium","reason":"Interface state"},"P3":{"tier":"medium","reason":"Visual contract"}}"#.into(),
                ))
                .await?;
            Ok(tori::TurnSummary::default())
        }
        fn for_parallel(&self) -> Box<dyn tori::AgentConnector> {
            Box::new(Self)
        }
    }
}
