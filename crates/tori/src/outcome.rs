//! What a turn (or a model listing) ended with, agent-neutral: the agent's stop
//! reason, a typed failure kind, and the login methods the agent advertises.
//! Mapped from ACP at the connector boundary so callers never see ACP types.

use std::fmt;

/// Why the agent ended a prompt turn — ACP's `stopReason`, owned by Tori.
///
/// What each one means for [`crate::TurnSummary::is_error`] (see
/// [`StopReason::is_error`]):
///
/// | stop reason | `is_error` | why |
/// |---|---|---|
/// | `EndTurn` | `false` | the agent finished the turn |
/// | `MaxTokens` | `false` | **compatibility**: the turn stopped early on the model's output limit; the caller must check [`StopReason::is_complete`] |
/// | `MaxTurnRequests` | `false` | **compatibility**: the agent hit its own request cap; same as `MaxTokens` |
/// | `Refusal` | `false` | **compatibility**: the agent refused; the gate still judges the tree, and the caller must check [`StopReason::is_complete`] |
/// | `Cancelled` | `true` | the turn was stopped through `session/cancel` (caller cancel or timeout) and did not finish |
/// | `Other` | `false` | a reason newer than this build; reported, not judged |
///
/// `MaxTokens`, `MaxTurnRequests` and `Refusal` keep today's "not an error" value
/// so current callers do not change control flow; deciding what to do with them
/// (continue, fail with a reason) belongs to the caller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReason {
    /// The turn ended normally.
    EndTurn,
    /// The model reached its output-token limit before finishing.
    MaxTokens,
    /// The agent reached its cap on model requests within one turn.
    MaxTurnRequests,
    /// The agent refused to continue. Per ACP, the prompt is not kept in the
    /// conversation history.
    Refusal,
    /// The turn was cancelled through `session/cancel`.
    Cancelled,
    /// A stop reason this build does not know (forward compatibility).
    Other(String),
}

impl StopReason {
    /// Stable snake_case label (the ACP wire name for the known ones).
    pub fn as_str(&self) -> &str {
        match self {
            Self::EndTurn => "end_turn",
            Self::MaxTokens => "max_tokens",
            Self::MaxTurnRequests => "max_turn_requests",
            Self::Refusal => "refusal",
            Self::Cancelled => "cancelled",
            Self::Other(s) => s,
        }
    }

    /// `true` only for [`StopReason::EndTurn`]: the agent says it finished.
    /// Every other reason means the work may be partial.
    pub fn is_complete(&self) -> bool {
        matches!(self, Self::EndTurn)
    }

    /// The value this stop reason gives [`crate::TurnSummary::is_error`] (table
    /// on [`StopReason`]).
    pub fn is_error(&self) -> bool {
        matches!(self, Self::Cancelled)
    }

    /// The human-readable notice Tori emits when the turn stops.
    pub fn notice(&self) -> String {
        match self {
            Self::EndTurn => "stop: end_turn".into(),
            Self::MaxTokens => {
                "stop: max_tokens — the model hit its output limit; the work may be partial".into()
            }
            Self::MaxTurnRequests => {
                "stop: max_turn_requests — the agent hit its request cap; the work may be partial"
                    .into()
            }
            Self::Refusal => "stop: refusal — the agent refused to continue".into(),
            Self::Cancelled => "stop: cancelled".into(),
            Self::Other(s) => format!("stop: {s}"),
        }
    }
}

impl fmt::Display for StopReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Typed cause of a failed turn or listing. Carried in
/// [`crate::TurnSummary::error_kind`] and in [`ToriError::kind`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TurnErrorKind {
    /// The adapter program is not installed (not on `PATH`).
    AgentNotFound,
    /// The adapter could not be started for another reason (spawn error).
    StartFailed,
    /// The adapter process exited before answering `initialize`.
    ExitedDuringStartup,
    /// The agent answered `initialize` with a protocol version Tori does not speak.
    UnsupportedProtocolVersion,
    /// The agent needs a login first (JSON-RPC `-32000`, `auth_required`).
    AuthRequired,
    /// The turn hit its wall-clock budget.
    Timeout,
    /// The caller cancelled the turn.
    Cancelled,
    /// Anything else (agent or transport error); the message says what.
    Other,
}

impl TurnErrorKind {
    /// Stable snake_case label.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::AgentNotFound => "agent_not_found",
            Self::StartFailed => "start_failed",
            Self::ExitedDuringStartup => "exited_during_startup",
            Self::UnsupportedProtocolVersion => "unsupported_protocol_version",
            Self::AuthRequired => "auth_required",
            Self::Timeout => "timeout",
            Self::Cancelled => "cancelled",
            Self::Other => "other",
        }
    }
}

impl fmt::Display for TurnErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A typed Tori failure. Returned (inside `anyhow::Error`) by
/// [`crate::list_models`], [`crate::list_session_options`] and
/// [`crate::preflight::handshake`]; recover it with
/// `err.downcast_ref::<tori::ToriError>()`. Every text field is already sanitized (control sequences stripped).
#[derive(Debug, Clone)]
pub struct ToriError {
    pub kind: TurnErrorKind,
    /// Sanitized, human-readable message (also the `Display` text).
    pub message: String,
    /// The adapter's last stderr lines (sanitized, bounded); set when the adapter
    /// failed to start or exited.
    pub stderr_tail: Vec<String>,
    /// Login methods the agent advertised in `initialize`, when it got that far.
    pub auth_methods: Vec<AuthMethodInfo>,
}

impl fmt::Display for ToriError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ToriError {}

/// One way to log in to the agent, from ACP `authMethods`. Tori never calls
/// `authenticate` and never runs a login itself; this is for display (doctor,
/// preflight) only. Text fields are sanitized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthMethodInfo {
    /// The agent's method id.
    pub id: String,
    /// Human-readable name.
    pub name: String,
    pub description: Option<String>,
    pub kind: AuthMethodKind,
}

/// How a login method is carried out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthMethodKind {
    /// The agent handles the login itself (ACP `authenticate`).
    Agent,
    /// The user runs the agent's own command in a terminal with these extra
    /// arguments (ACP `terminal` method). The method's env is not exposed.
    Terminal { args: Vec<String> },
    /// A method kind newer than this build.
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_end_turn_is_complete_and_only_cancelled_is_an_error() {
        let all = [
            StopReason::EndTurn,
            StopReason::MaxTokens,
            StopReason::MaxTurnRequests,
            StopReason::Refusal,
            StopReason::Cancelled,
            StopReason::Other("paused".into()),
        ];
        let complete: Vec<_> = all.iter().filter(|s| s.is_complete()).collect();
        assert_eq!(complete, [&StopReason::EndTurn]);
        let errors: Vec<_> = all.iter().filter(|s| s.is_error()).collect();
        assert_eq!(errors, [&StopReason::Cancelled]);
        assert_eq!(StopReason::MaxTurnRequests.as_str(), "max_turn_requests");
        assert_eq!(StopReason::Other("paused".into()).to_string(), "paused");
    }

    #[test]
    fn partial_stops_say_so_in_their_notice() {
        for s in [
            StopReason::MaxTokens,
            StopReason::MaxTurnRequests,
            StopReason::Refusal,
        ] {
            let n = s.notice();
            assert!(n.starts_with(&format!("stop: {}", s.as_str())), "{n}");
            assert!(n.contains(" — "), "{n}");
        }
        assert_eq!(StopReason::EndTurn.notice(), "stop: end_turn");
    }
}
