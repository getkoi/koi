//! The 3-act tengu implementation path (ADR-0006 / ADR-0031), driver side.
//! `step_once` delegates the "produce work" middle to this module, which splits
//! the junji `next` protocol across three acts (the contract check in
//! `supervisor` is unchanged and stays the arbiter):
//!
//! - **Plan**  — an agent turn via tengu's Plan prompt (HOW-WE-WORK steps 1–3).
//! - **Build** — `tengu::run` converges the implementation against the gate
//!   (authoritative) + the judge (advisory), guided by CONTEXT/HOW-WE-WORK. The
//!   written phase plan is tengu's spec. `not-converged` ⇒ halt (skip Seal).
//! - **Seal**  — an agent turn via tengu's Seal prompt (HOW-WE-WORK steps 6–7).
//!
//! Turn prompts live in the tengu crate. tengu writes only `FEEDBACK.md`; on
//! convergence we delete it before Seal so it is not committed, and on a halt we
//! leave it for the human.

use crate::config::{RoleKind, RunConfig, TenguConfig};
use crate::domain::{Act, Phase};
use crate::sessions;
use crate::supervisor::SupervisorEvent;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc::Sender;
use tori::{progress_channel, PROGRESS_CHANNEL_CAP};
use tori::{AgentConnector, PermissionMode, TurnRequest, TurnSummary};

/// Snapshot of a green Build sensor pass, reusable at the supervisor gate when
/// Seal left the product tree unchanged (ADR-0035).
#[derive(Debug, Clone)]
pub(crate) struct BuildGateCache {
    pub gate: crate::domain::GateOutcome,
    /// Product-tree fingerprint (worktree, excluding the working folder) after
    /// the green Build sense — compared to HEAD's product tree after Seal.
    pub product_fingerprint: Option<String>,
}

/// Result of the three acts.
pub(crate) enum ActsOutcome {
    /// All three ran; carries the aggregate cost of Plan + Build + Seal for the ledger,
    /// plus an optional green Build sensor snapshot for gate reuse.
    Sealed {
        summary: TurnSummary,
        build_gate: Option<BuildGateCache>,
    },
    /// Build did not converge — halt before Seal. Carries the reason plus the cost
    /// Plan + Build already spent, so the supervisor still records it in the ledger.
    BuildHalted {
        reason: String,
        summary: TurnSummary,
    },
}

impl ActsOutcome {
    /// The aggregate turn summary either variant carries — the Build-halt cost, or the
    /// full Plan+Build+Seal. Lets a caller record what the flow spent without matching.
    pub(crate) fn summary(&self) -> &TurnSummary {
        match self {
            ActsOutcome::Sealed { summary, .. } => summary,
            ActsOutcome::BuildHalted { summary, .. } => summary,
        }
    }
}

/// Run Plan → Build → Seal for `phase`. Plan writes the phase plan, then
/// [`build_and_seal`] converges + commits, folding the Plan act's cost into the
/// ledger summary.
pub(crate) async fn run(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    phase: &Phase,
    acfg: &TenguConfig,
    tx: &Sender<SupervisorEvent>,
) -> Result<ActsOutcome> {
    // ── Act 1: Plan ──
    let _ = tx
        .send(SupervisorEvent::ActStarted { act: Act::Plan })
        .await;
    let plan_summary = plan(cfg, connector, tx).await?;
    sessions::record(
        &cfg.sessions_path(),
        tx,
        &phase.id,
        &cfg.role(RoleKind::Plan).agent,
        Some(Act::Plan),
        None,
        None,
        &plan_summary,
    );
    // ── Acts 2–3: Build → Seal, folding the Plan cost in, no extra guides. ──
    build_and_seal(cfg, connector, phase, acfg, &plan_summary, &[], tx).await
}

/// Re-enter Build → Seal for an already-planned phase, steered by `inline_guide`
/// (ADR-0010 triage's granted run). The first pass's phase plan is the spec, so no
/// Plan act runs and no prior cost is folded — the returned `ActsOutcome` carries only
/// this run's Build (+ Seal) spend. A `Sealed` here means tengu *converged*; whether
/// the phase is *done* stays the supervisor's on-disk call (the gate, never `converged`).
pub(crate) async fn rerun_with_guide(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    phase: &Phase,
    acfg: &TenguConfig,
    inline_guide: String,
    tx: &Sender<SupervisorEvent>,
) -> Result<ActsOutcome> {
    build_and_seal(
        cfg,
        connector,
        phase,
        acfg,
        &TurnSummary::default(),
        &[tengu::Guide::Inline(inline_guide)],
        tx,
    )
    .await
}

/// Acts 2–3 (Build → Seal) for an already-planned phase. `carried` is cost already
/// spent to fold into the ledger summary (the Plan act for the first pass; an empty
/// summary for a triage re-run); `extra_guides` are appended to the project's standing
/// guides (triage injects its diagnosis here). Non-convergence returns `BuildHalted`
/// before Seal, leaving `FEEDBACK.md` in place for the human (or for triage to read).
async fn build_and_seal(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    phase: &Phase,
    acfg: &TenguConfig,
    carried: &TurnSummary,
    extra_guides: &[tengu::Guide],
    tx: &Sender<SupervisorEvent>,
) -> Result<ActsOutcome> {
    let plan_path = locate_phase_plan(cfg, phase)?;

    // ── Act 2: Build (tengu) ──
    let _ = tx
        .send(SupervisorEvent::ActStarted { act: Act::Build })
        .await;
    let spec = build_spec(&plan_path)?;
    let verdict = build(cfg, connector, acfg, phase, spec, extra_guides, tx).await?;
    let _ = tx
        .send(SupervisorEvent::Log(format!(
            "tengu {} after {} iteration(s)",
            if verdict.converged {
                "converged"
            } else {
                "did NOT converge"
            },
            verdict.iterations
        )))
        .await;

    // The feedback thread lives in the working folder (.koi/), with the rest of
    // the project's durable memory — not loose at the repo root.
    let feedback = cfg.feedback_path();
    if !verdict.converged {
        // Leave FEEDBACK.md in place — it's where the human looks to see where it stuck.
        return Ok(ActsOutcome::BuildHalted {
            reason: format!(
                "tengu did not converge for {} after {} iteration(s) — see {}",
                phase.id,
                verdict.iterations,
                feedback.display()
            ),
            // Carried (Plan, or nothing for a re-run) + every Build turn spent real
            // cost; carry it up for the ledger.
            summary: TurnSummary {
                session_id: None,
                model: cfg.model.clone(),
                tokens: sum_u64(carried.tokens, verdict.tokens),
                // The window size is a property of the model, not additive — carry the
                // carried reading (every act runs the same coder model).
                context_size: carried.context_size,
                cost_usd: sum_f64(carried.cost_usd, verdict.cost_usd),
                is_error: carried.is_error,
            },
        });
    }
    // Converged: FEEDBACK.md is tengu scratch — remove it so Seal commits a clean tree.
    let _ = std::fs::remove_file(&feedback);

    let build_gate = gate_from_tengu_sensors(&verdict.sensors);
    let wf_rel = working_folder_rel(cfg);
    let product_fingerprint = crate::vcs::product_tree_fingerprint(
        &cfg.repo,
        &wf_rel,
        crate::vcs::ProductTreeSource::Worktree,
    )
    .await
    .ok()
    .flatten();

    // ── Act 3: Seal ──
    let _ = tx
        .send(SupervisorEvent::ActStarted { act: Act::Seal })
        .await;
    let seal_summary = seal(cfg, connector, phase, tx).await?;
    sessions::record(
        &cfg.sessions_path(),
        tx,
        &phase.id,
        &cfg.role(RoleKind::Seal).agent,
        Some(Act::Seal),
        None,
        None,
        &seal_summary,
    );
    // The phase's ledger row is the whole flow: carried + every Build turn + Seal.
    Ok(ActsOutcome::Sealed {
        summary: TurnSummary {
            session_id: seal_summary.session_id.clone(),
            model: seal_summary.model.clone().or_else(|| cfg.model.clone()),
            tokens: sum_u64(sum_u64(carried.tokens, verdict.tokens), seal_summary.tokens),
            // The model's window size, not a sum — take any act's reading (same model).
            context_size: seal_summary.context_size.or(carried.context_size),
            cost_usd: sum_f64(
                sum_f64(carried.cost_usd, verdict.cost_usd),
                seal_summary.cost_usd,
            ),
            is_error: carried.is_error || seal_summary.is_error,
        },
        build_gate: build_gate.map(|gate| BuildGateCache {
            gate,
            product_fingerprint,
        }),
    })
}

/// Act 1: research + write the phase plan, then stop before implementing.
async fn plan(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    tx: &Sender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let hww = abs(cfg.how_we_work_path());
    let prompt = tengu::plan(&hww.display().to_string(), cfg.allow_gated);
    agent_turn(connector, cfg, RoleKind::Plan, prompt, tx).await
}

/// Act 3: compact the worklog + the phase Outcome, then make the one commit.
async fn seal(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    phase: &Phase,
    tx: &Sender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let hww = abs(cfg.how_we_work_path());
    let prompt = tengu::seal(&phase.id, &hww.display().to_string());
    agent_turn(connector, cfg, RoleKind::Seal, prompt, tx).await
}

/// Act 2: converge the implementation with tengu — gate authoritative, judge
/// advisory, guided by CONTEXT/HOW-WE-WORK, spec = the phase plan.
async fn build(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    acfg: &TenguConfig,
    phase: &Phase,
    spec: String,
    extra_guides: &[tengu::Guide],
    tx: &Sender<SupervisorEvent>,
) -> Result<tengu::Verdict> {
    let scripts = crate::sensors::discover(&cfg.sensors_dir()).unwrap_or_default();
    let sensors: Vec<tengu::ComputationalSensor> = scripts
        .into_iter()
        .map(|s| tengu::ComputationalSensor {
            name: s.name,
            command: format!("bash {}", abs(s.path).display()),
            authoritative: true,
        })
        .collect();
    // Feedforward: the project's CONTEXT/HOW-WE-WORK, plus any guides from tengu.yml.
    let mut guides: Vec<tengu::Guide> = [cfg.context_path(), cfg.how_we_work_path()]
        .into_iter()
        .filter(|p| p.is_file())
        .map(|p| tengu::Guide::File(abs(p)))
        .collect();
    guides.extend(
        acfg.guides
            .iter()
            .filter(|p| p.is_file())
            .map(|p| tengu::Guide::File(abs(p.clone()))),
    );
    // Caller-supplied guides (triage injects its diagnosis as an inline steer).
    guides.extend(extra_guides.iter().cloned());
    // The judge stays advisory-only — its authority is junji's contract, not config;
    // tengu.yml toggles whether it runs; roles.judge (ADR-0038) supplies agent/model/effort.
    let judge_role = cfg.role(RoleKind::Judge);
    let judge = acfg.judge.then(|| tengu::Judge {
        agent: Some(judge_role.agent.clone()),
        model: judge_role.model.clone(),
        effort: judge_role.effort.clone(),
    });

    let coder = cfg.role(RoleKind::Coder);
    let req = tengu::LoopRequest {
        repo: cfg.repo.clone(),
        // FEEDBACK.md goes in the working folder, not loose at the repo root.
        feedback_dir: cfg.working_folder.clone(),
        agent: coder.agent.clone(),
        model: coder.model.clone(),
        effort: coder.effort.clone(),
        session_options: cfg.session_options.clone(),
        turn_timeout: cfg.agent_timeout,
        sensor_timeout: cfg.sensor_timeout,
        spec,
        sensors,
        judge,
        guides,
        budget: tengu::Budget {
            max_iters: acfg.max_iters,
        },
    };

    // Forward tengu's loop events to the supervisor's stream. Each tengu concept
    // gets a structured lifecycle variant so consumers attribute output to the live
    // iteration instead of parsing log copy (ADR-0008). A finished coder/judge turn
    // is *recorded* as a session (appended + emitted) rather than mapped, since each
    // is its own ACP session (ADR-0009); recording needs file IO, so it happens here
    // in the async forwarder, not in a pure mapper.
    let (ltx, mut lrx) = tokio::sync::mpsc::channel(PROGRESS_CHANNEL_CAP);
    let fwd = {
        let tx = tx.clone();
        let sessions_path = cfg.sessions_path();
        let phase_id = phase.id.clone();
        let coder_agent = coder.agent.clone();
        let judge_agent = judge_role.agent.clone();
        tokio::spawn(async move {
            while let Some(ev) = lrx.recv().await {
                match ev {
                    tengu::LoopEvent::TurnCompleted {
                        iter,
                        role,
                        summary,
                    } => {
                        let agent = match role {
                            tengu::TurnRole::Coder => coder_agent.as_str(),
                            tengu::TurnRole::Judge => judge_agent.as_str(),
                        };
                        sessions::record(
                            &sessions_path,
                            &tx,
                            &phase_id,
                            agent,
                            Some(Act::Build),
                            Some(iter),
                            Some(role.as_str()),
                            &summary,
                        );
                    }
                    tengu::LoopEvent::Progress(p) => {
                        let _ = tx.send(SupervisorEvent::Progress(p)).await;
                    }
                    tengu::LoopEvent::IterationStarted { n, max } => {
                        let _ = tx.send(SupervisorEvent::IterationStarted { n, max }).await;
                    }
                    tengu::LoopEvent::SensorResult(o) => {
                        let _ = tx
                            .send(SupervisorEvent::SensorResult {
                                name: o.name,
                                passed: o.passed,
                            })
                            .await;
                    }
                    tengu::LoopEvent::JudgeStarted => {
                        let _ = tx.send(SupervisorEvent::JudgeStarted).await;
                    }
                    tengu::LoopEvent::JudgeSkipped => {
                        let _ = tx.send(SupervisorEvent::JudgeSkipped).await;
                    }
                    tengu::LoopEvent::JudgeReviewed { blocking, nits } => {
                        let _ = tx
                            .send(SupervisorEvent::JudgeReviewed { blocking, nits })
                            .await;
                    }
                }
            }
        })
    };
    let verdict = tengu::run(req, connector, ltx).await?;
    let _ = fwd.await;
    Ok(verdict)
}

/// Run one agent turn for a role profile, forwarding progress to the supervisor.
async fn agent_turn(
    connector: &dyn AgentConnector,
    cfg: &RunConfig,
    role: RoleKind,
    prompt: String,
    tx: &Sender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let (ptx, mut prx) = progress_channel();
    let fwd = {
        let tx = tx.clone();
        tokio::spawn(async move {
            while let Some(ev) = prx.recv().await {
                let _ = tx.send(SupervisorEvent::Progress(ev)).await;
            }
        })
    };
    let profile = cfg.role(role);
    let req = TurnRequest {
        repo: cfg.repo.clone(),
        agent: profile.agent.clone(),
        model: profile.model.clone(),
        effort: profile.effort.clone(),
        session_options: cfg.session_options.clone(),
        timeout: cfg.agent_timeout,
        prompt,
        permission: PermissionMode::ApproveAll,
    };
    let summary = connector.run_turn(req, ptx).await?;
    let _ = fwd.await;
    Ok(summary)
}

/// The Build spec: the phase plan, scoped to implementation only (no worklog edit,
/// no commit — those are Seal's job).
fn build_spec(plan_path: &Path) -> Result<String> {
    let plan = std::fs::read_to_string(plan_path)
        .with_context(|| format!("reading phase plan {}", plan_path.display()))?;
    Ok(tengu::build_spec(&plan))
}

/// Find the `phases/phase-NN-*.md` the Plan act wrote for this phase, matching by
/// phase number (robust to zero-padding). Halts on zero or multiple matches.
fn locate_phase_plan(cfg: &RunConfig, phase: &Phase) -> Result<PathBuf> {
    let num = phase_number(&phase.id)
        .with_context(|| format!("phase id `{}` has no numeric part", phase.id))?;
    let dir = cfg.working_folder.join("phases");
    let mut matches: Vec<PathBuf> = Vec::new();
    for entry in std::fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
        let path = entry?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if phase_plan_number(name) == Some(num) {
            matches.push(path);
        }
    }
    match matches.len() {
        1 => Ok(matches.pop().unwrap()),
        0 => anyhow::bail!(
            "Plan act wrote no phases/phase-{num:02}-*.md for {} — cannot build",
            phase.id
        ),
        _ => anyhow::bail!(
            "{} phase plans match {} ({:?}) — expected exactly one",
            matches.len(),
            phase.id,
            matches
        ),
    }
}

/// Numeric part of a worklog phase id: `P0` → 0, `P12` → 12.
fn phase_number(id: &str) -> Option<u32> {
    id.strip_prefix('P').and_then(|s| s.parse().ok())
}

/// Working folder relative to the repo root (for product-fingerprint exclude).
fn working_folder_rel(cfg: &RunConfig) -> String {
    cfg.working_folder
        .strip_prefix(&cfg.repo)
        .ok()
        .map(|p| p.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| crate::config::DEFAULT_WORKING_FOLDER.to_string())
}

/// Leading number of a phase-plan filename: `phase-00-slug.md` → 0, `phase-7-x.md` → 7.
fn phase_plan_number(filename: &str) -> Option<u32> {
    let digits: String = filename
        .strip_prefix("phase-")?
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect();
    digits.parse().ok()
}

/// Canonicalize for use in a prompt (the agent's cwd = repo, which may differ from
/// ours); fall back to the path as-given if it doesn't resolve.
fn abs(p: PathBuf) -> PathBuf {
    std::fs::canonicalize(&p).unwrap_or(p)
}

/// Convert tengu's last computational sensor pass into a supervisor [`GateOutcome`].
/// Only when every authoritative sensor passed (Build already required that to
/// converge). Returns `None` when there were no sensors to reuse.
fn gate_from_tengu_sensors(sensors: &[tengu::SensorOutcome]) -> Option<crate::domain::GateOutcome> {
    if sensors.is_empty() {
        return None;
    }
    if sensors.iter().any(|s| s.authoritative && !s.passed) {
        return None;
    }
    let mut tail = String::new();
    for s in sensors {
        if !tail.is_empty() {
            tail.push('\n');
        }
        tail.push_str(&format!("── {} ──\n", s.name));
        tail.push_str(&s.output_tail);
    }
    Some(crate::domain::GateOutcome {
        passed: true,
        code: Some(0),
        output_tail: tail,
        failed_sensor: None,
    })
}

/// True when every path Seal committed (relative to `head_before`) lives under the
/// volatile working folder — so Build's green sensors still apply to the tree.
/// Kept for unit coverage of the path-prefix rule; gate reuse uses product
/// fingerprints (ADR-0035).
#[cfg(test)]
pub(crate) fn seal_only_touched_working_folder(
    changed: &[String],
    working_folder_rel: &str,
) -> bool {
    if changed.is_empty() {
        return true;
    }
    let prefix = working_folder_rel.trim_end_matches('/');
    changed
        .iter()
        .all(|p| p == prefix || p.starts_with(&format!("{prefix}/")) || p.starts_with(".koi/run/"))
}

/// Sum two optional totals; `None` + `None` stays `None` so "nothing reported" is
/// never recorded as a real zero (used to roll act costs into one ledger row).
fn sum_u64(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (None, None) => None,
        _ => Some(a.unwrap_or(0) + b.unwrap_or(0)),
    }
}

fn sum_f64(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (None, None) => None,
        _ => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phase_number_parses_worklog_ids() {
        assert_eq!(phase_number("P0"), Some(0));
        assert_eq!(phase_number("P12"), Some(12));
        assert_eq!(phase_number("X1"), None);
    }

    #[test]
    fn phase_plan_number_handles_padding() {
        assert_eq!(phase_plan_number("phase-00-oracle.md"), Some(0));
        assert_eq!(phase_plan_number("phase-7-thing.md"), Some(7));
        assert_eq!(phase_plan_number("phase-12-wire-it.md"), Some(12));
        assert_eq!(phase_plan_number("notes.md"), None);
    }

    #[test]
    fn id_and_filename_numbers_match_across_padding() {
        // The glob matches P0 against phase-00-*.md and P7 against phase-7-*.md.
        assert_eq!(phase_number("P0"), phase_plan_number("phase-00-oracle.md"));
        assert_eq!(phase_number("P7"), phase_plan_number("phase-7-repl.md"));
    }

    #[test]
    fn seal_only_working_folder_paths_reuse() {
        assert!(seal_only_touched_working_folder(
            &[
                ".koi/run/WORKLOG.md".into(),
                ".koi/run/phases/phase-00.md".into()
            ],
            ".koi/run"
        ));
        assert!(!seal_only_touched_working_folder(
            &[".koi/run/WORKLOG.md".into(), "src/main.rs".into()],
            ".koi/run"
        ));
        assert!(seal_only_touched_working_folder(&[], ".koi/run"));
    }
}
