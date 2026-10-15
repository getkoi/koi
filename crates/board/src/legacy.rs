//! Explicit legacy Markdown import, never startup execution input.
use crate::domain::{BuildStrategy, Phase, PhaseStatus};

/// A phase is any `###` heading with a status tag and a `P<digits>` id:
///   `### [todo] P0 - Port the CLI entrypoint`
///   `### [plain] [todo] P0 - Port the CLI entrypoint`
///   `### [gated] [swarm] [todo] P9 - Delete old compiler`
///   `### [done] P0 - Port the CLI entrypoint (2026-01-01)`
pub fn parse_str(text: &str) -> Vec<Phase> {
    let mut phases = Vec::new();
    for line in text.lines() {
        if let Some(phase) = parse_heading(line) {
            phases.push(phase);
        }
    }
    phases
}

fn parse_heading(line: &str) -> Option<Phase> {
    let trimmed = line.trim_start();
    let rest = trimmed.strip_prefix("###")?.trim_start();
    let (gated, rest) = if let Some(rest) = rest.strip_prefix("[gated]") {
        (true, rest.trim_start())
    } else {
        (false, rest)
    };
    let (strategy, rest) = take_strategy_tag(rest);
    let (tier, rest) = take_tier_tag(rest.trim_start());
    let (status, rest) = take_status_tag(rest.trim_start())?;
    let rest = rest.trim_start();
    let (id, rest) = take_phase_id(rest)?;
    let title = rest
        .trim_start()
        .strip_prefix('-')
        .unwrap_or(rest)
        .trim()
        .to_string();
    Some(Phase {
        id,
        title,
        status,
        gated,
        strategy,
        tier,
    })
}

fn take_strategy_tag(s: &str) -> (BuildStrategy, &str) {
    let Some(rest) = s.strip_prefix('[') else {
        return (BuildStrategy::Plain, s);
    };
    let Some(close) = rest.find(']') else {
        return (BuildStrategy::Plain, s);
    };
    let tag = format!("[{}]", &rest[..close]);
    match BuildStrategy::from_tag(&tag) {
        Some(strategy) => (strategy, &rest[close + 1..]),
        None => (BuildStrategy::Plain, s),
    }
}

fn take_tier_tag(s: &str) -> (crate::domain::ModelTier, &str) {
    let Some(rest) = s.strip_prefix('[') else {
        return (crate::domain::ModelTier::Medium, s);
    };
    let Some(close) = rest.find(']') else {
        return (crate::domain::ModelTier::Medium, s);
    };
    let tag = format!("[{}]", &rest[..close]);
    match crate::domain::ModelTier::from_tag(&tag) {
        Some(tier) => (tier, &rest[close + 1..]),
        None => (crate::domain::ModelTier::Medium, s),
    }
}

fn take_status_tag(s: &str) -> Option<(PhaseStatus, &str)> {
    let rest = s.strip_prefix('[')?;
    let close = rest.find(']')?;
    let tag = format!("[{}]", &rest[..close]);
    let status = PhaseStatus::from_tag(&tag)?;
    Some((status, &rest[close + 1..]))
}

/// First `P<digits>` token at the start of `s`.
fn take_phase_id(s: &str) -> Option<(String, &str)> {
    let s = s.trim_start();
    if !s.starts_with('P') {
        return None;
    }
    let digits_end = s[1..]
        .find(|c: char| !c.is_ascii_digit())
        .map(|i| i + 1)
        .unwrap_or(s.len());
    if digits_end == 1 {
        return None;
    }
    Some((s[..digits_end].to_string(), &s[digits_end..]))
}
