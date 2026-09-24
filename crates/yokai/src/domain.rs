//! Core domain types — agent-agnostic. Nothing here knows about ACP or any
//! specific coding agent. See `CONTEXT.md` for the glossary.

use serde::{Deserialize, Serialize};

/// Status of a phase in the backlog heading (`[todo]`, `[planning]`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseStatus {
    Todo,
    Planning,
    Building,
    Sealing,
    Done,
}

impl PhaseStatus {
    /// The heading tag, including brackets.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Todo => "[todo]",
            Self::Planning => "[planning]",
            Self::Building => "[building]",
            Self::Sealing => "[sealing]",
            Self::Done => "[done]",
        }
    }

    /// Plan / Build / Seal in flight — resume this phase, do not pick a later `[todo]`.
    pub fn is_inflight(self) -> bool {
        matches!(self, Self::Planning | Self::Building | Self::Sealing)
    }

    pub(crate) fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "[todo]" => Some(Self::Todo),
            "[planning]" => Some(Self::Planning),
            "[building]" => Some(Self::Building),
            "[sealing]" => Some(Self::Sealing),
            "[done]" => Some(Self::Done),
            _ => None,
        }
    }
}

/// How yokai should Build this phase (`[plain]` or `[swarm]` on the BACKLOG heading).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildStrategy {
    #[default]
    Plain,
    Swarm,
}

impl BuildStrategy {
    /// The heading tag, including brackets.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Plain => "[plain]",
            Self::Swarm => "[swarm]",
        }
    }

    pub(crate) fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "[plain]" => Some(Self::Plain),
            "[swarm]" => Some(Self::Swarm),
            _ => None,
        }
    }
}

/// Per-phase capability band on the BACKLOG heading (`[low]` … `[ultra]`, ADR-0049).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModelTier {
    Low,
    #[default]
    Medium,
    High,
    Ultra,
}

impl ModelTier {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }

    /// The heading tag, including brackets.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Low => "[low]",
            Self::Medium => "[medium]",
            Self::High => "[high]",
            Self::Ultra => "[ultra]",
        }
    }

    pub(crate) fn from_tag(tag: &str) -> Option<Self> {
        match tag {
            "[low]" => Some(Self::Low),
            "[medium]" => Some(Self::Medium),
            "[high]" => Some(Self::High),
            "[ultra]" => Some(Self::Ultra),
            _ => None,
        }
    }

    pub fn from_name(s: &str) -> Option<Self> {
        match s {
            "low" => Some(Self::Low),
            "medium" => Some(Self::Medium),
            "high" => Some(Self::High),
            "ultra" => Some(Self::Ultra),
            _ => None,
        }
    }
}

/// Why yokai skipped a candidate at turn open (ADR-0049).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkipReason {
    Unreachable,
    Limited,
    Unstable,
}

impl SkipReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Unreachable => "unreachable",
            Self::Limited => "limited",
            Self::Unstable => "unstable",
        }
    }
}

/// Ledger row kind. Phase rows are the cost/gate audit; skip rows are the cooldown clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum LedgerKind {
    #[default]
    Phase,
    Skip,
}

impl LedgerKind {
    pub fn is_phase(&self) -> bool {
        matches!(self, Self::Phase)
    }
}

/// One ordered (agent, model, effort, speed) binding in a tier's list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    pub agent: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<String>,
}

impl Candidate {
    pub fn new(agent: impl Into<String>) -> Self {
        Self {
            agent: agent.into(),
            model: None,
            effort: None,
            speed: None,
        }
    }
}

/// One of the acts a phase runs as: **Plan** / **Build** / **Seal**. An act sits
/// between a phase and a turn. See `CONTEXT.md` › Act.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Act {
    Plan,
    Build,
    Seal,
}

impl Act {
    /// The act's display name — shared by the TUI banners and the headless printer.
    pub fn label(self) -> &'static str {
        match self {
            Act::Plan => "PLAN",
            Act::Build => "BUILD",
            Act::Seal => "SEAL",
        }
    }
}

/// Which kind of recovery turn ran (ADR-0010 / ADR-0044). Carried by the ledger's
/// recovery marker, the save / `RECOVERY.md` index, and the `Recovering` event.
/// `triage` is kept so pre-0044 ledger rows still parse; new code emits
/// repair / diagnose / fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RecoveryMode {
    Repair,
    Diagnose,
    Fix,
    Triage,
}

impl RecoveryMode {
    /// The mode's display name — shared by the audit log, the notes, and the TUI.
    pub fn as_str(self) -> &'static str {
        match self {
            RecoveryMode::Repair => "repair",
            RecoveryMode::Diagnose => "diagnose",
            RecoveryMode::Fix => "fix",
            RecoveryMode::Triage => "triage",
        }
    }
}

/// The recovery marker on a [`RunRecord`] (ADR-0010): present only when a recovery
/// turn acted on the phase, recording which mode ran and how it resolved (e.g.
/// `committed`, `granted-rerun`, `halted`). The prose *why* lives in `RECOVERY.md`;
/// this is the structured audit field the `[w]` sessions view and tooling read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecoveryMarker {
    pub mode: RecoveryMode,
    pub outcome: String,
}

/// One phase parsed from `BACKLOG.md`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Phase {
    /// Phase id, e.g. `P0`, `P12`.
    pub id: String,
    pub title: String,
    pub status: PhaseStatus,
    /// `[gated]` — must not auto-run; the supervisor halts and asks a human.
    pub gated: bool,
    /// `[plain]` or `[swarm]` — how yokai Builds this phase (ADR-0047).
    pub strategy: BuildStrategy,
    /// `[low]` … `[ultra]` — how demanding this phase is (ADR-0049). Missing tag is medium.
    pub tier: ModelTier,
}

impl Default for Phase {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            status: PhaseStatus::Todo,
            gated: false,
            strategy: BuildStrategy::Plain,
            tier: ModelTier::Medium,
        }
    }
}

/// Result of running the verification gate (the only arbiter of "done"
/// besides git — never the agent's self-report). Aggregate of all sensors.
#[derive(Debug, Clone)]
pub struct GateOutcome {
    pub passed: bool,
    pub code: Option<i32>,
    pub output_tail: String,
    /// Basename stem of the first failing sensor (fail-fast); `None` when green
    /// or when no scripts were discovered.
    pub failed_sensor: Option<String>,
}

/// One line in the run ledger — the durable audit trail of an unattended run.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunRecord {
    /// Phase audit vs candidate skip (ADR-0049). Omitted on phase rows so pre-0049
    /// lines still parse and new phase rows stay byte-compatible.
    #[serde(default, skip_serializing_if = "LedgerKind::is_phase")]
    pub kind: LedgerKind,
    pub phase: String,
    pub agent: String,
    /// The model the agent ran, as it reported it (ACP `Model` config option).
    /// `None` when the agent exposes no model selection or didn't report one.
    /// `#[serde(default)]` so ledgers written before this field still parse.
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<String>,
    /// Turn kind for a skip row (`plan`, `coder`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_reason: Option<SkipReason>,
    pub session_id: Option<String>,
    /// Cumulative tokens the agent reported for the run (ACP `usage_update.used`).
    #[serde(default)]
    pub tokens: Option<u64>,
    /// The model's context-window size in tokens — the live `usage_update.size`, else
    /// the model's declared window. Paired with `tokens`, it's the run's context
    /// occupancy (used / size) the sessions view draws as a bar. `#[serde(default)]`
    /// so ledgers written before this field still parse; `None` when unknown.
    #[serde(default)]
    pub context_size: Option<u64>,
    #[serde(default)]
    pub cost_usd: Option<f64>,
    #[serde(default)]
    pub gate_passed: bool,
    #[serde(default)]
    pub advanced: bool,
    #[serde(default)]
    pub commit_made: bool,
    /// HEAD before the phase ran — `None` if the repo had no commits yet.
    #[serde(default)]
    pub head_before: Option<String>,
    /// HEAD after the phase ran — `None` if the repo still has no commits.
    #[serde(default)]
    pub head_after: Option<String>,
    /// Set when a recovery turn acted on this phase (ADR-0010): which mode ran and
    /// how it resolved. `#[serde(default, skip_serializing_if = "Option::is_none")]`
    /// so pre-recovery ledgers parse and a normal (non-recovery) row serializes
    /// byte-identically — no new key. Written by the recovery dispatch (P3/P5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recovery: Option<RecoveryMarker>,
    pub ended_at_unix: u64,
}

impl Default for RunRecord {
    fn default() -> Self {
        Self {
            kind: LedgerKind::Phase,
            phase: String::new(),
            agent: String::new(),
            model: None,
            effort: None,
            speed: None,
            role: None,
            skip_reason: None,
            session_id: None,
            tokens: None,
            context_size: None,
            cost_usd: None,
            gate_passed: false,
            advanced: false,
            commit_made: false,
            head_before: None,
            head_after: None,
            recovery: None,
            ended_at_unix: 0,
        }
    }
}

/// One line in the **session log** — the per-turn counterpart to `RunRecord`. Each
/// finished turn retains its provider session identity; token savings can reuse
/// that identity across turns. A phase records one per act and per Build iteration
/// (coder + judge). An interrupted turn may reattach before this record is written
/// (ADR-0041).
/// Where `RunRecord` rolls a whole phase into one audit line, `SessionRecord`
/// keeps every turn and its original occupancy snapshot. The sessions view projects
/// the latest reading across rows sharing an identity (ADR-0051), without summing
/// context snapshots. See `CONTEXT.md` › Session.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionRecord {
    pub phase: String,
    /// The act this turn belonged to.
    #[serde(default)]
    pub act: Option<Act>,
    /// Build iteration (1-based); `None` outside the Build act.
    #[serde(default)]
    pub iter: Option<u32>,
    /// Role within a Build iteration — `coder` or `judge`; `None` for Plan /
    /// Seal / recovery. A free string so the domain stays decoupled from harness
    /// internals.
    #[serde(default)]
    pub role: Option<String>,
    pub agent: String,
    #[serde(default)]
    pub model: Option<String>,
    pub session_id: Option<String>,
    /// Tokens the agent reported in *this* session's window (ACP `usage_update.used`).
    #[serde(default)]
    pub tokens: Option<u64>,
    /// This session's context-window size — paired with `tokens` it's an honest
    /// occupancy, because the window is this session's, not a phase aggregate.
    #[serde(default)]
    pub context_size: Option<u64>,
    #[serde(default)]
    pub cost_usd: Option<f64>,
    /// The turn reported an error (the agent run failed).
    #[serde(default)]
    pub is_error: bool,
    /// Work-item id when this session was a swarm worker turn (ADR-0046).
    #[serde(default)]
    pub work_item: Option<String>,
    /// Work-item title when this session was a swarm worker turn (display).
    #[serde(default)]
    pub work_title: Option<String>,
    pub ended_at_unix: u64,
}

impl SessionRecord {
    /// Human label for the turn within its phase: `Plan`, `Build · iter 2 · judge`,
    /// `Build · iter 1 · worker · auth-routes`, `Seal`.
    pub fn turn_label(&self) -> String {
        match self.act {
            None => match self.role.as_deref() {
                Some("repair") => "Repair".into(),
                Some("diagnose" | "triage") => "Diagnose".into(),
                Some("fix") => "Fix".into(),
                Some(role) => role.to_string(),
                None => String::new(),
            },
            Some(Act::Plan) => "Plan".to_string(),
            Some(Act::Seal) => "Seal".to_string(),
            Some(Act::Build) => {
                let mut s = "Build".to_string();
                if let Some(n) = self.iter {
                    s.push_str(&format!(" · iter {n}"));
                }
                if let Some(role) = &self.role {
                    s.push_str(&format!(" · {role}"));
                }
                if let Some(id) = &self.work_item {
                    s.push_str(&format!(" · {id}"));
                }
                s
            }
        }
    }
}
