//! What yokai does with how a turn ended (ADR-0070).
//!
//! Tori reports *how* a turn ended — the agent's stop reason and, on failure, a
//! typed error kind — and judges nothing. This module is where yokai decides:
//!
//! | turn ended with | yokai does |
//! |---|---|
//! | `end_turn` | carries on as always: the gate judges the tree |
//! | `max_tokens` / `max_turn_requests` | continues in the same session with a short continuation prompt, at most [`MAX_CONTINUATIONS`] times; then fails the turn with the reason |
//! | `refusal` | tries the next candidate of the band once (fresh session); a second refusal (or no other candidate) halts the run with the reason — no sensors, no repair |
//! | `cancelled` (yokai's abort) | the abort path: the run parks (TUI) or stops (headless); never an agent failure, never a skip |
//! | error `auth_required` | halts the run at once with the login instruction; no retry, no tier walk |
//! | startup errors | the tier walk skips the candidate with a typed reason (see [`crate::tiers`]) |
//!
//! The continuation and refusal walk live in [`crate::tiers`] (they need the
//! candidate list); the run-stopping checks callers make after recording a turn
//! live here ([`check`]).

use crate::domain::SkipReason;
use tori::{AuthMethodInfo, AuthMethodKind, StopReason, TurnErrorKind, TurnSummary, UsageDelta};

/// Most continuation turns after a partial stop (`max_tokens` /
/// `max_turn_requests`) before the turn fails with the reason.
pub const MAX_CONTINUATIONS: u32 = 2;

/// A turn outcome that stops the run instead of feeding the normal
/// retry / recovery path. Raised by [`check`]; [`crate::supervisor`] turns it into
/// a halt (or, for [`RunStop::Aborted`], the abort park).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunStop {
    /// The agent needs a login. The message carries the instruction.
    AuthRequired(String),
    /// The agent refused (after the one fallback attempt). The message says so.
    Refused(String),
    /// yokai aborted the turn (`session/cancel`).
    Aborted,
}

impl std::fmt::Display for RunStop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RunStop::AuthRequired(m) | RunStop::Refused(m) => f.write_str(m),
            RunStop::Aborted => f.write_str(ABORTED),
        }
    }
}

impl std::error::Error for RunStop {}

/// Park reason after a graceful abort.
pub const ABORTED: &str =
    "aborted — the agent was stopped with session/cancel; its session is kept · [r] to resume";

/// The run-stopping outcomes, checked by every caller right after it records a
/// turn (so the session log still gets the line). `Ok` for everything the normal
/// flow handles (success, timeouts, adapter deaths, partial work).
pub fn check(s: &TurnSummary) -> Result<(), RunStop> {
    match s.error_kind {
        Some(TurnErrorKind::AuthRequired) => Err(RunStop::AuthRequired(login_message(s))),
        Some(TurnErrorKind::Cancelled) => Err(RunStop::Aborted),
        _ if s.is_error && s.stop_reason == Some(StopReason::Refusal) => Err(RunStop::Refused(
            s.error
                .clone()
                .unwrap_or_else(|| refusal_message(agent(s), false)),
        )),
        _ => Ok(()),
    }
}

/// `true` for a turn yokai cancelled itself (the abort path, not a failure).
pub fn was_aborted(s: &TurnSummary) -> bool {
    s.error_kind == Some(TurnErrorKind::Cancelled)
}

fn agent(s: &TurnSummary) -> &str {
    s.agent.as_deref().unwrap_or("the agent")
}

/// The halt reason for a logged-out agent: Tori's message (agent, the agent's
/// own words, its login methods) plus how to log in.
pub fn login_message(s: &TurnSummary) -> String {
    let agent = agent(s);
    let what = s
        .error
        .clone()
        .unwrap_or_else(|| format!("`{agent}` needs a login before it can run"));
    let methods = if what.contains("login methods:") || s.auth_methods.is_empty() {
        String::new()
    } else {
        format!(" (login methods: {})", describe_methods(&s.auth_methods))
    };
    format!(
        "{what}{methods}. To log in: {}. yokai stopped without retrying or walking to another agent — log in, then re-run yokai (it resumes where it stopped)",
        crate::preflight::login_hint(agent)
    )
}

/// `Name (id)` per login method; a terminal method also shows its arguments.
pub fn describe_methods(methods: &[AuthMethodInfo]) -> String {
    methods
        .iter()
        .map(|m| match &m.kind {
            AuthMethodKind::Terminal { args } if !args.is_empty() => {
                format!("{} ({}; terminal: {})", m.name, m.id, args.join(" "))
            }
            _ => format!("{} ({})", m.name, m.id),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// The halt reason for a refused turn.
pub fn refusal_message(agent: &str, tried_fallback: bool) -> String {
    format!(
        "`{agent}` refused to continue (stop reason: refusal){} — yokai halted instead of treating it as a code failure (no sensors, no repair). Look for something in the phase plan or prompt the agent will not do, adjust it, then re-run yokai",
        if tried_fallback {
            ", and so did the next candidate"
        } else {
            ""
        }
    )
}

/// Mark a refused turn as failed with the reason, so every `is_error` check
/// treats it as a failure and [`check`] halts the run.
pub fn mark_refused(mut s: TurnSummary, tried_fallback: bool) -> TurnSummary {
    s.is_error = true;
    s.error = Some(refusal_message(agent(&s), tried_fallback));
    s
}

/// The partial stops a continuation can finish.
pub fn is_partial(s: &TurnSummary) -> bool {
    !s.is_error
        && matches!(
            s.stop_reason,
            Some(StopReason::MaxTokens | StopReason::MaxTurnRequests)
        )
}

/// A turn yokai failed because it stayed partial past [`MAX_CONTINUATIONS`].
pub fn is_partial_failure(s: &TurnSummary) -> bool {
    s.is_error
        && s.error_kind.is_none()
        && matches!(
            s.stop_reason,
            Some(StopReason::MaxTokens | StopReason::MaxTurnRequests)
        )
}

/// What a continuation turn says to the agent (only after it reattached the
/// same session; a new session gets the full prompt instead).
pub fn continuation_prompt(reason: &StopReason) -> String {
    format!(
        "Your previous turn stopped early ({}) before you finished. Continue the same task from exactly where you stopped: do not restart, do not redo finished work, and keep following the original instructions and output format.",
        reason.as_str()
    )
}

/// Mark a turn that is still partial after [`MAX_CONTINUATIONS`] as failed, with
/// the reason; the caller's normal failure path takes it from there.
pub fn mark_still_partial(mut s: TurnSummary, continuations: u32) -> TurnSummary {
    let reason = s
        .stop_reason
        .as_ref()
        .map(|r| r.as_str().to_string())
        .unwrap_or_else(|| "a partial stop".into());
    s.is_error = true;
    s.error = Some(if continuations == 0 {
        format!("the agent stopped on {reason} and the session could not be continued; the work is partial")
    } else {
        format!(
            "the agent stopped on {reason} again after {continuations} continuation(s) in the same session; the work is partial"
        )
    });
    s
}

/// Fold a continuation turn into the turn it continued. A resumed session
/// reports cumulative usage, so its later reading wins; a different session
/// (the resume failed) or lane accounting (token savings) sums the deltas.
pub fn merge_continuation(first: &TurnSummary, mut later: TurnSummary) -> TurnSummary {
    let same = first.session_id.is_some() && first.session_id == later.session_id;
    if !same || first.usage_delta.is_some() || later.usage_delta.is_some() {
        later.usage_delta = Some(UsageDelta {
            tokens: sum_u64(first.accounted_tokens(), later.accounted_tokens()),
            cost_usd: sum_f64(first.accounted_cost(), later.accounted_cost()),
        });
    } else {
        later.tokens = later.tokens.or(first.tokens);
        later.cost_usd = later.cost_usd.or(first.cost_usd);
    }
    later.context_size = later.context_size.or(first.context_size);
    later.model = later.model.or_else(|| first.model.clone());
    later.agent = later.agent.or_else(|| first.agent.clone());
    later.session_title = later.session_title.or_else(|| first.session_title.clone());
    if later.auth_methods.is_empty() {
        later.auth_methods.clone_from(&first.auth_methods);
    }
    later
}

fn sum_u64(a: Option<u64>, b: Option<u64>) -> Option<u64> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0).saturating_add(b.unwrap_or(0))),
    }
}

fn sum_f64(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (None, None) => None,
        (a, b) => Some(a.unwrap_or(0.0) + b.unwrap_or(0.0)),
    }
}

/// A typed reason for skipping a candidate that failed before its session
/// opened. `None` ⇒ not a skip at all (stop the walk: login, abort).
pub fn skip_reason(s: &TurnSummary) -> Option<SkipReason> {
    match s.error_kind {
        Some(TurnErrorKind::AuthRequired | TurnErrorKind::Cancelled) => None,
        Some(TurnErrorKind::Timeout) => Some(SkipReason::Unstable),
        Some(
            TurnErrorKind::AgentNotFound
            | TurnErrorKind::StartFailed
            | TurnErrorKind::ExitedDuringStartup
            | TurnErrorKind::UnsupportedProtocolVersion,
        ) => Some(SkipReason::Unreachable),
        Some(TurnErrorKind::Other) | None => Some(crate::tiers::classify_skip(
            s.error.as_deref().unwrap_or("session did not open"),
        )),
    }
}

/// Short, actionable words for a startup failure kind (doctor, preflight, the
/// walk's skip notice).
pub fn startup_hint(kind: TurnErrorKind) -> Option<&'static str> {
    Some(match kind {
        TurnErrorKind::AgentNotFound => "adapter not installed",
        TurnErrorKind::StartFailed => "adapter failed to start",
        TurnErrorKind::ExitedDuringStartup => "adapter exited during startup",
        TurnErrorKind::UnsupportedProtocolVersion => "unsupported ACP protocol version",
        TurnErrorKind::AuthRequired => "needs a login",
        TurnErrorKind::Timeout => "timed out",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn summary(stop: Option<StopReason>, kind: Option<TurnErrorKind>) -> TurnSummary {
        TurnSummary {
            agent: Some("cursor".into()),
            is_error: kind.is_some(),
            error_kind: kind,
            stop_reason: stop,
            ..Default::default()
        }
    }

    #[test]
    fn check_stops_the_run_only_for_login_refusal_and_abort() {
        assert_eq!(check(&summary(Some(StopReason::EndTurn), None)), Ok(()));
        // Partial work and timeouts belong to the normal flow.
        assert_eq!(check(&summary(Some(StopReason::MaxTokens), None)), Ok(()));
        assert_eq!(
            check(&summary(
                Some(StopReason::Cancelled),
                Some(TurnErrorKind::Timeout)
            )),
            Ok(())
        );
        // A refusal is only a stop once yokai marked it failed (after the fallback).
        assert_eq!(check(&summary(Some(StopReason::Refusal), None)), Ok(()));
        let refused = mark_refused(summary(Some(StopReason::Refusal), None), true);
        match check(&refused) {
            Err(RunStop::Refused(m)) => {
                assert!(m.contains("refusal") && m.contains("next candidate"), "{m}")
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            check(&summary(None, Some(TurnErrorKind::Cancelled))),
            Err(RunStop::Aborted)
        );
        match check(&summary(None, Some(TurnErrorKind::AuthRequired))) {
            Err(RunStop::AuthRequired(m)) => assert!(m.contains("cursor-agent login"), "{m}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn login_message_shows_methods_or_the_agents_normal_hint() {
        let mut s = summary(None, Some(TurnErrorKind::AuthRequired));
        s.agent = Some("claude".into());
        s.error = Some("`claude` needs a login before it can run (Authentication required)".into());
        let m = login_message(&s);
        assert!(m.contains("Authentication required"), "{m}");
        assert!(m.contains("claude auth login"), "{m}");
        assert!(!m.contains("login methods"), "{m}");
        s.agent = Some("cursor".into());
        s.error = None;
        s.auth_methods = vec![AuthMethodInfo {
            id: "cursor_login".into(),
            name: "Cursor Login".into(),
            description: None,
            kind: AuthMethodKind::Agent,
        }];
        let m = login_message(&s);
        assert!(m.contains("Cursor Login (cursor_login)"), "{m}");
        assert!(m.contains("re-run yokai"), "{m}");
    }

    #[test]
    fn continuation_keeps_one_sessions_cumulative_usage_and_sums_across_sessions() {
        let first = TurnSummary {
            session_id: Some("s1".into()),
            tokens: Some(1000),
            cost_usd: Some(0.5),
            stop_reason: Some(StopReason::MaxTokens),
            ..Default::default()
        };
        let later = TurnSummary {
            session_id: Some("s1".into()),
            tokens: Some(1500),
            cost_usd: Some(0.8),
            stop_reason: Some(StopReason::EndTurn),
            ..Default::default()
        };
        let m = merge_continuation(&first, later.clone());
        assert_eq!(
            (m.accounted_tokens(), m.accounted_cost()),
            (Some(1500), Some(0.8))
        );
        let mut other = later;
        other.session_id = Some("s2".into());
        let m = merge_continuation(&first, other);
        assert_eq!(m.accounted_tokens(), Some(2500));
        assert!((m.accounted_cost().unwrap() - 1.3).abs() < 1e-9);
    }

    #[test]
    fn startup_kinds_skip_typed_and_login_or_abort_never_skip() {
        let k = |kind| skip_reason(&summary(None, Some(kind)));
        assert_eq!(
            k(TurnErrorKind::AgentNotFound),
            Some(SkipReason::Unreachable)
        );
        assert_eq!(
            k(TurnErrorKind::ExitedDuringStartup),
            Some(SkipReason::Unreachable)
        );
        assert_eq!(
            k(TurnErrorKind::UnsupportedProtocolVersion),
            Some(SkipReason::Unreachable)
        );
        assert_eq!(k(TurnErrorKind::Timeout), Some(SkipReason::Unstable));
        assert_eq!(k(TurnErrorKind::AuthRequired), None);
        assert_eq!(k(TurnErrorKind::Cancelled), None);
        let mut quota = summary(None, Some(TurnErrorKind::Other));
        quota.error = Some("HTTP 429 rate limit".into());
        assert_eq!(skip_reason(&quota), Some(SkipReason::Limited));
    }

    #[test]
    fn still_partial_names_the_reason_and_the_bound() {
        let s = mark_still_partial(summary(Some(StopReason::MaxTurnRequests), None), 2);
        assert!(s.is_error);
        let e = s.error.unwrap();
        assert!(
            e.contains("max_turn_requests") && e.contains("2 continuation"),
            "{e}"
        );
        assert!(continuation_prompt(&StopReason::MaxTokens).contains("max_tokens"));
    }
}
