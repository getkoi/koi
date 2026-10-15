//! Shared board execution types and preserved legacy runtime hints.
use serde::{Deserialize, Serialize};

/// Execution status of a board card; brackets are used only in the generated summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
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

/// One executable phase read from the local board.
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
