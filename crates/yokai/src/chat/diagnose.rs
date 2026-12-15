//! Why a turn or a run stopped, and what can be done about it (ADR-0084).
//!
//! A failed chat turn carries the agent's error. Yokai reports a run's halt by
//! its code, and a failed turn reaches it without the agent's words; a caller
//! then sends the same agent one tiny turn (a [`Probe`]) and reads the error it
//! returns. This module turns the code and the error into a cause, a sentence in
//! plain words, and the ways out that fit the cause: another model, another
//! agent, more effort, signing in, or trying again.

use super::Choice;
use tori::{TurnErrorKind, TurnSummary};

/// What can be chosen instead: the installed agents, and the chosen agent's
/// models (id and name), default model and effort levels.
#[derive(Clone, Debug, Default)]
pub struct Menu {
    pub agents: Vec<String>,
    pub models: Vec<(String, String)>,
    pub default_model: Option<String>,
    pub efforts: Vec<String>,
}

/// What the probe turn found.
#[derive(Clone, Debug, Default)]
pub struct Probe {
    /// The tiny turn went through: whatever failed is not failing now.
    pub ok: bool,
    pub error: Option<String>,
    pub kind: Option<tori::TurnErrorKind>,
    /// How to sign in, when the agent said it needs it (yokai's own wording).
    pub login: Option<String>,
}

impl Probe {
    /// What a finished turn says: whether it went through, and its error.
    pub fn of(summary: &TurnSummary) -> Self {
        Probe {
            ok: !summary.is_error,
            error: summary.error.clone(),
            kind: summary.error_kind,
            login: (summary.error_kind == Some(TurnErrorKind::AuthRequired))
                .then(|| crate::turn_policy::login_message(summary)),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cause {
    /// A usage limit, a free tier spent, a rate limit. `free` when it is the
    /// free tier: other models of the same agent are likely spent too.
    Quota {
        free: bool,
        minutes: Option<u64>,
    },
    /// The provider is overloaded for the moment.
    Overloaded,
    Login,
    /// The agent is not installed or does not start.
    Missing,
    /// The chosen model does not exist or is not available to this account.
    Model,
    Timeout,
    /// The agent's work did not pass its checks, after every iteration and
    /// recovery Yokai allows.
    Checks,
    Refusal,
    Budget,
    /// The probe went through: it was a passing failure.
    Passing,
    Unknown,
}

/// A way out, as the user chooses it.
#[derive(Clone, Debug, PartialEq)]
pub enum Remedy {
    Retry,
    SignedIn,
    Choose(Choice),
    Leave,
}

#[derive(Clone, Debug)]
pub struct Diagnosis {
    pub cause: Cause,
    pub title: String,
    pub summary: String,
    /// The agent's or Yokai's own words, for who wants them.
    pub detail: Option<String>,
    /// Each way out with its label; the first is the recommended one.
    pub remedies: Vec<(String, Remedy)>,
}

impl Diagnosis {
    pub fn remedy(&self, label: &str) -> Option<&Remedy> {
        self.remedies
            .iter()
            .find(|(name, _)| name == label)
            .map(|(_, remedy)| remedy)
    }
}

fn has(text: &str, words: &[&str]) -> bool {
    let text = text.to_lowercase();
    words.iter().any(|word| text.contains(word))
}

/// `"retryAfterMs": 4121000` → 69 minutes.
fn retry_minutes(text: &str) -> Option<u64> {
    let at = text.find("retryAfterMs")?;
    let digits: String = text[at..]
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    let ms: u64 = digits.parse().ok()?;
    Some(ms.div_ceil(60_000))
}

/// The cause, from Yokai's halt and, when a turn failed, the probe.
pub fn classify(code: &str, reason: &str, probe: Option<&Probe>) -> Cause {
    use tori::TurnErrorKind as Kind;
    if let Some(probe) = probe {
        if probe.ok {
            return Cause::Passing;
        }
        let error = probe.error.as_deref().unwrap_or_default();
        match probe.kind {
            Some(Kind::AuthRequired) => return Cause::Login,
            Some(Kind::AgentNotFound | Kind::StartFailed | Kind::ExitedDuringStartup)
            | Some(Kind::UnsupportedProtocolVersion) => return Cause::Missing,
            Some(Kind::Timeout) => return Cause::Timeout,
            _ => {}
        }
        if has(
            error,
            &[
                "usage limit",
                "free-limit",
                "free limit",
                "quota",
                "rate limit",
                "rate_limit",
                "too many requests",
                "credit balance",
                "insufficient credit",
                "limit reached",
                "\"status\": 429",
                " 429",
            ],
        ) {
            return Cause::Quota {
                free: has(error, &["free"]),
                minutes: retry_minutes(error),
            };
        }
        if has(error, &["overloaded", "529", "capacity"]) {
            return Cause::Overloaded;
        }
        if has(
            error,
            &[
                "unauthorized",
                "401",
                "not logged in",
                "log in",
                "login",
                "authenticat",
            ],
        ) {
            return Cause::Login;
        }
        if has(
            error,
            &[
                "model not found",
                "unknown model",
                "invalid model",
                "model is not available",
                "not offered by",
                "does not exist",
                "not supported",
            ],
        ) {
            return Cause::Model;
        }
        if !error.is_empty() {
            return Cause::Unknown;
        }
    }
    match code {
        "login-required" => Cause::Login,
        "refusal" => Cause::Refusal,
        "budget" => Cause::Budget,
        "contract-miss" | "not-converged" | "recovery-exhausted" | "stall" => Cause::Checks,
        _ if has(reason, &["timed out", "timeout"]) => Cause::Timeout,
        _ => Cause::Unknown,
    }
}

fn model_name(options: &Menu, id: &str) -> String {
    options
        .models
        .iter()
        .find(|(model, _)| model == id)
        .map(|(_, name)| name.clone())
        .unwrap_or_else(|| id.to_string())
}

/// Another model of the same agent: its default if a model was pinned, else
/// the first one that is not the one in use (and not a free one, when the free
/// tier is what ran out).
fn other_model(choice: &Choice, options: &Menu, avoid_free: bool) -> Option<(String, Choice)> {
    if choice.model.is_some() && !avoid_free {
        let name = options
            .default_model
            .as_deref()
            .map(|id| model_name(options, id))
            .unwrap_or_else(|| "its default model".into());
        return Some((
            name,
            Choice {
                model: None,
                ..choice.clone()
            },
        ));
    }
    let current = choice.model.as_deref().or(options.default_model.as_deref());
    options
        .models
        .iter()
        .filter(|(id, _)| Some(id.as_str()) != current)
        .find(|(id, _)| !avoid_free || !id.to_lowercase().contains("free"))
        .map(|(id, name)| {
            (
                name.clone(),
                Choice {
                    model: Some(id.clone()),
                    ..choice.clone()
                },
            )
        })
}

/// The other installed agents, each on its own defaults.
fn other_agents(choice: &Choice, options: &Menu) -> Vec<Choice> {
    options
        .agents
        .iter()
        .filter(|agent| **agent != choice.agent)
        .map(|agent| Choice {
            agent: agent.clone(),
            model: None,
            effort: None,
        })
        .collect()
}

/// The next effort up, if the agent offers one.
fn more_effort(choice: &Choice, options: &Menu) -> Option<String> {
    let levels = &options.efforts;
    match &choice.effort {
        Some(current) => {
            let at = levels.iter().position(|level| level == current)?;
            levels.get(at + 1).cloned()
        }
        None => levels
            .iter()
            .find(|level| *level == "high")
            .or(levels.last())
            .cloned(),
    }
}

/// A failed chat turn: its cause, what to say and the ways out.
pub fn turn(summary: &TurnSummary, choice: &Choice, options: &Menu) -> Diagnosis {
    diagnose(
        "turn-failed",
        "",
        Some(&Probe::of(summary)),
        choice,
        options,
    )
}

/// Everything about a halt: its cause, what to say, and the ways out.
pub fn diagnose(
    code: &str,
    reason: &str,
    probe: Option<&Probe>,
    choice: &Choice,
    options: &Menu,
) -> Diagnosis {
    let cause = classify(code, reason, probe);
    let agent = &choice.agent;
    let model = choice
        .model
        .as_deref()
        .map(|id| model_name(options, id))
        .unwrap_or_else(|| "its default model".into());
    let agents = other_agents(choice, options);
    let switch_agent = |remedies: &mut Vec<(String, Remedy)>, how_many: usize| {
        for other in agents.iter().take(how_many) {
            remedies.push((
                format!("Switch to {} and continue", other.agent),
                Remedy::Choose(other.clone()),
            ));
        }
    };
    let switch_model = |remedies: &mut Vec<(String, Remedy)>, avoid_free: bool| {
        if let Some((name, other)) = other_model(choice, options, avoid_free) {
            remedies.push((
                format!("Switch {agent} to {name} and continue"),
                Remedy::Choose(other),
            ));
        }
    };
    let mut remedies = Vec::new();
    let (title, summary) = match &cause {
        Cause::Quota { free, minutes } => {
            let when = minutes
                .map(|m| format!(" It opens again in about {m} minutes."))
                .unwrap_or_default();
            if *free {
                // The free tier is spent for every free model: another agent first.
                switch_agent(&mut remedies, 2);
                switch_model(&mut remedies, true);
            } else {
                switch_model(&mut remedies, false);
                switch_agent(&mut remedies, 2);
            }
            remedies.push(("Try again".into(), Remedy::Retry));
            (
                format!("{agent} ran out of quota"),
                format!(
                    "{agent} refused the turn: the {} limit of {model} is used up.{when} Nothing was lost; continue with another model or agent, or wait.",
                    if *free { "free usage" } else { "usage" }
                ),
            )
        }
        Cause::Overloaded => {
            remedies.push(("Try again".into(), Remedy::Retry));
            switch_model(&mut remedies, false);
            switch_agent(&mut remedies, 1);
            (
                format!("{agent}'s provider is overloaded"),
                "The provider is busy for the moment. Trying again in a minute usually works."
                    .into(),
            )
        }
        Cause::Login => {
            remedies.push(("I signed in: try again".into(), Remedy::SignedIn));
            switch_agent(&mut remedies, 2);
            let how = probe
                .and_then(|probe| probe.login.clone())
                .unwrap_or_else(|| format!("Sign in to {agent} in a terminal."));
            (format!("{agent} needs you to sign in"), how)
        }
        Cause::Missing => {
            remedies.push(("I fixed it: try again".into(), Remedy::Retry));
            switch_agent(&mut remedies, 2);
            (
                format!("{agent} did not start"),
                format!("The agent is not installed here, or it failed as it started. `koi agents install {agent}` installs or repairs it."),
            )
        }
        Cause::Model => {
            if choice.model.is_some() {
                remedies.push((
                    format!("Use {agent}'s default model and continue"),
                    Remedy::Choose(Choice {
                        model: None,
                        ..choice.clone()
                    }),
                ));
            } else {
                switch_model(&mut remedies, false);
            }
            switch_agent(&mut remedies, 1);
            (
                format!("{model} is not available"),
                format!("{agent} does not offer {model} to this account."),
            )
        }
        Cause::Timeout => {
            remedies.push(("Try again".into(), Remedy::Retry));
            switch_model(&mut remedies, false);
            switch_agent(&mut remedies, 1);
            (
                "The agent took too long".into(),
                format!("A turn of {agent} ran past its time limit. A faster model, or the same one again, usually gets through."),
            )
        }
        Cause::Checks => {
            if let Some(effort) = more_effort(choice, options) {
                remedies.push((
                    format!("Raise the effort to {effort} and continue"),
                    Remedy::Choose(Choice {
                        effort: Some(effort),
                        ..choice.clone()
                    }),
                ));
            }
            switch_model(&mut remedies, false);
            remedies.push(("Try again as it is".into(), Remedy::Retry));
            switch_agent(&mut remedies, 1);
            (
                "The phase did not pass its checks".into(),
                "The agent worked, but what it wrote did not pass the checks, after every iteration and recovery Yokai allows. More effort or a stronger model often gets it through.".into(),
            )
        }
        Cause::Refusal => {
            switch_model(&mut remedies, false);
            switch_agent(&mut remedies, 1);
            remedies.push(("Try again".into(), Remedy::Retry));
            (
                format!("{agent} refused the work"),
                "The model declined the work as it was asked. Another model or agent may take it."
                    .into(),
            )
        }
        Cause::Budget => {
            remedies.push(("Continue past the budget".into(), Remedy::Retry));
            (
                "The run reached its budget".into(),
                "Yokai stopped at the spending ceiling set for this run.".into(),
            )
        }
        Cause::Passing => {
            remedies.push(("Try again".into(), Remedy::Retry));
            switch_agent(&mut remedies, 1);
            (
                format!("A turn of {agent} failed once"),
                format!("{agent} answers again now, so it was a passing failure. Trying again should go through."),
            )
        }
        Cause::Unknown => {
            remedies.push(("Try again".into(), Remedy::Retry));
            switch_model(&mut remedies, false);
            switch_agent(&mut remedies, 1);
            (
                if code == "turn-failed" {
                    format!("A turn of {agent} failed")
                } else {
                    format!("Yokai stopped: {code}")
                },
                if reason.is_empty() {
                    "It stopped for a reason not recognised here. The detail is what was reported."
                        .into()
                } else {
                    reason.to_string()
                },
            )
        }
    };
    remedies.push(("Leave it stopped".into(), Remedy::Leave));
    // One label, one way out.
    let mut seen = std::collections::HashSet::new();
    remedies.retain(|(label, _)| seen.insert(label.clone()));
    let detail = probe
        .and_then(|probe| probe.error.clone())
        .or_else(|| (!reason.is_empty() && cause != Cause::Unknown).then(|| reason.to_string()))
        .map(|detail| {
            let mut detail = detail.split_whitespace().collect::<Vec<_>>().join(" ");
            if detail.chars().count() > 320 {
                detail = detail.chars().take(320).collect::<String>() + "…";
            }
            detail
        });
    Diagnosis {
        cause,
        title,
        summary,
        detail,
        remedies,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What opencode returned when its free tier ran out.
    const FREE_LIMIT: &str = "Internal error: Free usage limit reached. Connect a provider or subscribe to OpenCode Go to keep going, or switch models.: { \"service\": \"session\", \"errorName\": \"provider.free-limit\", \"status\": 429, \"retryAfterMs\": 4121000 }";

    fn options() -> Menu {
        let model = |id: &str, name: &str| (id.to_string(), name.to_string());
        Menu {
            agents: vec!["claude".into(), "opencode".into(), "codex".into()],
            models: vec![
                model("opencode/deepseek-v4.1-flash-free", "DeepSeek Flash (free)"),
                model("opencode/kimi-k3-free", "Kimi (free)"),
                model("anthropic/claude-sonnet", "Claude Sonnet"),
            ],
            default_model: Some("opencode/deepseek-v4.1-flash-free".into()),
            efforts: vec!["low".into(), "high".into(), "max".into()],
        }
    }

    fn failed(error: &str) -> Probe {
        Probe {
            ok: false,
            error: Some(error.into()),
            kind: Some(tori::TurnErrorKind::Other),
            login: None,
        }
    }

    #[test]
    fn a_spent_free_tier_offers_another_agent_first() {
        let choice = Choice {
            agent: "opencode".into(),
            model: Some("opencode/deepseek-v4.1-flash-free".into()),
            effort: None,
        };
        let d = diagnose(
            "turn-failed",
            "",
            Some(&failed(FREE_LIMIT)),
            &choice,
            &options(),
        );
        assert_eq!(
            d.cause,
            Cause::Quota {
                free: true,
                minutes: Some(69)
            }
        );
        let labels: Vec<&str> = d.remedies.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Switch to claude and continue",
                "Switch to codex and continue",
                "Switch opencode to Claude Sonnet and continue",
                "Try again",
                "Leave it stopped",
            ]
        );
        assert!(d.summary.contains("about 69 minutes"));
        assert!(d.detail.unwrap().contains("provider.free-limit"));
    }

    #[test]
    fn a_paid_limit_offers_another_model_first() {
        let choice = Choice {
            agent: "opencode".into(),
            model: Some("anthropic/claude-sonnet".into()),
            effort: None,
        };
        let d = diagnose(
            "turn-failed",
            "",
            Some(&failed("429 Too Many Requests: rate limit exceeded")),
            &choice,
            &options(),
        );
        assert_eq!(
            d.cause,
            Cause::Quota {
                free: false,
                minutes: None
            }
        );
        assert!(matches!(
            d.remedies[0].1,
            Remedy::Choose(Choice { model: None, .. })
        ));
    }

    #[test]
    fn failed_checks_offer_more_effort_then_another_model() {
        let choice = Choice {
            agent: "claude".into(),
            model: None,
            effort: Some("low".into()),
        };
        let d = diagnose(
            "not-converged",
            "tests still failing",
            None,
            &choice,
            &options(),
        );
        assert_eq!(d.cause, Cause::Checks);
        assert_eq!(d.remedies[0].0, "Raise the effort to high and continue");
        assert_eq!(d.detail.as_deref(), Some("tests still failing"));
    }

    #[test]
    fn the_cause_is_read_from_the_error_or_the_code() {
        let probe = |kind| Probe {
            ok: false,
            error: None,
            kind: Some(kind),
            login: None,
        };
        use tori::TurnErrorKind as Kind;
        assert_eq!(
            classify("turn-failed", "", Some(&probe(Kind::AuthRequired))),
            Cause::Login
        );
        assert_eq!(
            classify("turn-failed", "", Some(&probe(Kind::AgentNotFound))),
            Cause::Missing
        );
        assert_eq!(
            classify("turn-failed", "", Some(&probe(Kind::Timeout))),
            Cause::Timeout
        );
        assert_eq!(
            classify("turn-failed", "", Some(&failed("Unknown model: gpt-9"))),
            Cause::Model
        );
        assert_eq!(
            classify(
                "turn-failed",
                "",
                Some(&failed(
                    "model `x` not offered by `claude`; available: default, opus"
                ))
            ),
            Cause::Model
        );
        assert_eq!(
            classify(
                "turn-failed",
                "",
                Some(&Probe {
                    ok: true,
                    ..Default::default()
                })
            ),
            Cause::Passing
        );
        assert_eq!(classify("refusal", "", None), Cause::Refusal);
        assert_eq!(classify("board-action", "", None), Cause::Unknown);
    }

    #[test]
    fn a_failed_turn_is_read_from_its_own_error() {
        let summary = TurnSummary {
            is_error: true,
            error: Some(FREE_LIMIT.into()),
            ..TurnSummary::default()
        };
        let choice = Choice::agent("opencode");
        let d = turn(&summary, &choice, &options());
        assert!(matches!(d.cause, Cause::Quota { free: true, .. }));
        assert_eq!(d.remedies[0].0, "Switch to claude and continue");
    }
}
