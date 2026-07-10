//! The 3-act tengu flow (ADR-0006), driver side. The oni flow runs one agent
//! turn per phase; with `flow: tengu`, `step_once` delegates the "produce work"
//! middle to this module, which splits the junji `next` protocol across three
//! acts (the contract check in `supervisor` is unchanged and stays the arbiter):
//!
//! - **Plan**  — an agent turn: HOW-WE-WORK steps 1–3 (load, research, write the
//!   `phases/phase-NN-*.md` plan), then STOP before implementing.
//! - **Build** — `tengu::run` converges the implementation against the gate
//!   (authoritative) + the judge (advisory), guided by CONTEXT/HOW-WE-WORK. The
//!   written phase plan is tengu's spec. `not-converged` ⇒ halt (skip Seal).
//! - **Seal**  — an agent turn: HOW-WE-WORK steps 6–7 (compact the worklog, add the
//!   phase Outcome, make the one commit).
//!
//! tengu writes only `FEEDBACK.md`; on convergence we delete it before Seal so it
//! is not committed, and on a halt we leave it for the human.

use crate::config::{Flow, RunConfig, TenguConfig};
use crate::domain::{Act, Phase};
use crate::sessions;
use crate::supervisor::SupervisorEvent;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tori::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest, TurnSummary};

/// Result of the three acts.
pub(crate) enum ActsOutcome {
    /// All three ran; carries the aggregate cost of Plan + Build + Seal for the ledger.
    Sealed(TurnSummary),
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
            ActsOutcome::Sealed(s) => s,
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
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<ActsOutcome> {
    // ── Act 1: Plan ──
    let _ = tx.send(SupervisorEvent::ActStarted { act: Act::Plan });
    let plan_summary = plan(cfg, connector, tx).await?;
    sessions::record(
        &cfg.sessions_path(),
        tx,
        &phase.id,
        Flow::Tengu,
        &cfg.agent,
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
    tx: &UnboundedSender<SupervisorEvent>,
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
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<ActsOutcome> {
    let plan_path = locate_phase_plan(cfg, phase)?;

    // ── Act 2: Build (tengu) ──
    let _ = tx.send(SupervisorEvent::ActStarted { act: Act::Build });
    let spec = build_spec(&plan_path)?;
    let verdict = build(cfg, connector, acfg, phase, spec, extra_guides, tx).await?;
    let _ = tx.send(SupervisorEvent::Log(format!(
        "tengu {} after {} iteration(s)",
        if verdict.converged {
            "converged"
        } else {
            "did NOT converge"
        },
        verdict.iterations
    )));

    // The feedback thread lives in the working folder (.mugen/), with the rest of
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

    // ── Act 3: Seal ──
    let _ = tx.send(SupervisorEvent::ActStarted { act: Act::Seal });
    let seal_summary = seal(cfg, connector, phase, tx).await?;
    sessions::record(
        &cfg.sessions_path(),
        tx,
        &phase.id,
        Flow::Tengu,
        &cfg.agent,
        Some(Act::Seal),
        None,
        None,
        &seal_summary,
    );
    // The phase's ledger row is the whole flow: carried + every Build turn + Seal.
    Ok(ActsOutcome::Sealed(TurnSummary {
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
    }))
}

/// Act 1: research + write the phase plan, then stop before implementing.
async fn plan(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let hww = abs(cfg.how_we_work_path());
    let gated = if cfg.allow_gated {
        " 🔒 gated phases are pre-authorized for this run."
    } else {
        ""
    };
    let prompt = format!(
        "Read {hww} and follow it through the PLANNING steps only (steps 1–3): load state, pick the first \
         ⬜ pending phase, research it, and write its phase plan to `phases/phase-NN-<slug>.md` (per the \
         phase-plan template) with a concrete \"Explicitly out\" scope list.\n\n\
         Then STOP. Do NOT implement the phase, do NOT edit code, do NOT update WORKLOG.md, and do NOT \
         commit — a separate implementation step runs next.{gated}",
        hww = hww.display(),
    );
    agent_turn(connector, cfg, prompt, tx).await
}

/// Act 3: compact the worklog + the phase Outcome, then make the one commit.
async fn seal(
    cfg: &RunConfig,
    connector: &dyn AgentConnector,
    phase: &Phase,
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let hww = abs(cfg.how_we_work_path());
    let prompt = format!(
        "Phase {id} is implemented — the code changes are already in the working tree — and its \
         verification gate passes. Finish the phase per {hww}, the COMPLETION steps (6–7):\n\
         - Compact WORKLOG.md: mark phase {id} ✅ with a 1–2 line summary and update \"Carry-forward \
         decisions\"; add an Outcome section to that phase's plan in `phases/`.\n\
         - Make ONE conventional commit that includes EVERYTHING this phase produced — the implementation \
         already in the working tree AND these worklog/plan edits. Stage it all (e.g. `git add -A`) so the \
         deliverable is committed, never left untracked. Honor CONTEXT.md › Standing overrides (branch, \
         push policy).\n\
         Do not modify the implementation, and do not start the next phase.",
        id = phase.id,
        hww = hww.display(),
    );
    agent_turn(connector, cfg, prompt, tx).await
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
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<tengu::Verdict> {
    let gate = abs(cfg.gate_script());
    let sensors = vec![tengu::ComputationalSensor {
        name: "gate".into(),
        command: format!("bash {}", gate.display()),
        authoritative: true,
    }];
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
    // tengu.yml only toggles whether it runs and which model it reviews with.
    let judge = acfg.judge.then(|| tengu::Judge {
        model: acfg.judge_model.clone(),
    });

    let req = tengu::LoopRequest {
        repo: cfg.repo.clone(),
        // FEEDBACK.md goes in the working folder, not loose at the repo root.
        feedback_dir: cfg.working_folder.clone(),
        agent: cfg.agent.clone(),
        model: cfg.model.clone(),
        effort: cfg.effort.clone(),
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
    let (ltx, mut lrx) = unbounded_channel::<tengu::LoopEvent>();
    let fwd = {
        let tx = tx.clone();
        let sessions_path = cfg.sessions_path();
        let phase_id = phase.id.clone();
        let agent = cfg.agent.clone();
        tokio::spawn(async move {
            while let Some(ev) = lrx.recv().await {
                match ev {
                    tengu::LoopEvent::TurnCompleted {
                        iter,
                        role,
                        summary,
                    } => {
                        sessions::record(
                            &sessions_path,
                            &tx,
                            &phase_id,
                            Flow::Tengu,
                            &agent,
                            Some(Act::Build),
                            Some(iter),
                            Some(role.as_str()),
                            &summary,
                        );
                    }
                    tengu::LoopEvent::Progress(p) => {
                        let _ = tx.send(SupervisorEvent::Progress(p));
                    }
                    tengu::LoopEvent::IterationStarted { n, max } => {
                        let _ = tx.send(SupervisorEvent::IterationStarted { n, max });
                    }
                    tengu::LoopEvent::SensorResult(o) => {
                        let _ = tx.send(SupervisorEvent::SensorResult {
                            name: o.name,
                            passed: o.passed,
                        });
                    }
                    tengu::LoopEvent::JudgeReviewed { blocking, nits } => {
                        let _ = tx.send(SupervisorEvent::JudgeReviewed { blocking, nits });
                    }
                }
            }
        })
    };
    let verdict = tengu::run(req, connector, ltx).await?;
    let _ = fwd.await;
    Ok(verdict)
}

/// Run one agent turn, forwarding its progress to the supervisor's consumer.
async fn agent_turn(
    connector: &dyn AgentConnector,
    cfg: &RunConfig,
    prompt: String,
    tx: &UnboundedSender<SupervisorEvent>,
) -> Result<TurnSummary> {
    let (ptx, mut prx) = unbounded_channel::<ProgressEvent>();
    let fwd = {
        let tx = tx.clone();
        tokio::spawn(async move {
            while let Some(ev) = prx.recv().await {
                let _ = tx.send(SupervisorEvent::Progress(ev));
            }
        })
    };
    let req = TurnRequest {
        repo: cfg.repo.clone(),
        agent: cfg.agent.clone(),
        model: cfg.model.clone(),
        effort: cfg.effort.clone(),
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
    Ok(format!(
        "Implement the phase specified below. Write only the code and tests needed to satisfy the plan and \
         make the verification gate pass. Honor the plan's \"Explicitly out\" list as a hard scope boundary. \
         Do NOT update WORKLOG.md and do NOT commit — a later step does those.\n\n{plan}"
    ))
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
}
