//! Parse `BACKLOG.md` into a phase list. The backlog is the supervisor's source
//! of truth for "what's next" and "did the last phase land".

use crate::domain::{BuildStrategy, Phase, PhaseStatus};
use anyhow::{bail, Context, Result};
use std::path::Path;

pub fn parse(path: &Path) -> Result<Vec<Phase>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading backlog {}", path.display()))?;
    Ok(parse_str(&text))
}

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

/// The body under phase `id`'s heading, up to the next heading of level three or
/// higher. `None` when no such phase heading exists; an empty body is `Some("")`.
pub fn section<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    let mut lines = text.split_inclusive('\n');
    let mut start = 0;
    lines.by_ref().find(|line| {
        start += line.len();
        parse_heading(line).is_some_and(|p| p.id == id)
    })?;
    let mut end = start;
    for line in lines {
        if is_section_break(line) {
            break;
        }
        end += line.len();
    }
    Some(text[start..end].trim())
}

/// `#`, `##` or `###` followed by a space: deeper headings stay inside a phase body.
fn is_section_break(line: &str) -> bool {
    let hashes = line.trim_start().bytes().take_while(|b| *b == b'#').count();
    (1..=3).contains(&hashes) && line.trim_start()[hashes..].starts_with([' ', '\t', '\n', '\r'])
}

/// First in-flight phase, else first `[todo]`. Two in-flight phases fail closed.
pub fn first_runnable(phases: &[Phase]) -> Result<Option<&Phase>> {
    let inflight: Vec<&Phase> = phases.iter().filter(|p| p.status.is_inflight()).collect();
    if inflight.len() > 1 {
        let ids: Vec<&str> = inflight.iter().map(|p| p.id.as_str()).collect();
        bail!(
            "multiple in-flight backlog phases ({}) — edit BACKLOG so only one is [planning], [building], or [sealing]",
            ids.join(", ")
        );
    }
    if let Some(p) = inflight.first() {
        return Ok(Some(*p));
    }
    Ok(phases.iter().find(|p| p.status == PhaseStatus::Todo))
}

/// Did `id` reach Done? (Used to verify a phase actually advanced.)
pub fn is_done(phases: &[Phase], id: &str) -> bool {
    phases
        .iter()
        .any(|p| p.id == id && p.status == PhaseStatus::Done)
}

/// Rewrite one heading's status tag. Keeps `[gated]`, the strategy tag, and the title. Preserves
/// user text, including any trailing date. Returns whether a heading
/// was rewritten.
pub fn set_status(path: &Path, id: &str, status: PhaseStatus) -> Result<bool> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading backlog {}", path.display()))?;
    let mut changed = false;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        match parse_heading(line) {
            Some(phase) if phase.id == id => {
                // Replace only the status token before the phase ID. Preserve all
                // annotations, punctuation, dates, indentation and line endings.
                let prefix_end = line.find(&phase.id).unwrap_or(line.len());
                if let Some(start) = line[..prefix_end].find(phase.status.tag()) {
                    out.push_str(&line[..start]);
                    out.push_str(status.tag());
                    out.push_str(&line[start + phase.status.tag().len()..]);
                    changed = true;
                } else {
                    out.push_str(line);
                }
            }
            _ => out.push_str(line),
        }
    }
    if changed {
        std::fs::write(path, out).with_context(|| format!("writing backlog {}", path.display()))?;
    }
    Ok(changed)
}

/// Turn a done phase heading back to `[todo]` (ADR-0036). Leaves the file dirty —
/// no commit. Returns whether a heading was rewritten.
pub fn unmark_done(path: &Path, id: &str) -> Result<bool> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading backlog {}", path.display()))?;
    let Some(phase) = parse_str(&text).into_iter().find(|p| p.id == id) else {
        return Ok(false);
    };
    if phase.status != PhaseStatus::Done {
        return Ok(false);
    }
    set_status(path, id, PhaseStatus::Todo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const SAMPLE: &str = "\
# proj backlog

## Tasks

### [todo] P0 - Port the CLI entrypoint
blah

### [building] P1 - first real slice
depends_on: P0.

### [gated] [todo] P9 - Delete the old implementation
GATED: human only.
";

    #[test]
    fn parses_tags_ids_and_gating() {
        let phases = parse_str(SAMPLE);
        assert_eq!(phases.len(), 3);

        assert_eq!(phases[0].id, "P0");
        assert_eq!(phases[0].status, PhaseStatus::Todo);
        assert!(!phases[0].gated);
        assert_eq!(phases[0].strategy, BuildStrategy::Plain);
        assert_eq!(phases[0].tier, crate::domain::ModelTier::Medium);

        assert_eq!(phases[1].id, "P1");
        assert_eq!(phases[1].status, PhaseStatus::Building);
        assert_eq!(phases[1].strategy, BuildStrategy::Plain);

        assert_eq!(phases[2].id, "P9");
        assert_eq!(phases[2].status, PhaseStatus::Todo);
        assert!(phases[2].gated);
        assert_eq!(phases[2].strategy, BuildStrategy::Plain);
    }

    #[test]
    fn first_runnable_prefers_inflight() {
        let phases = parse_str(SAMPLE);
        assert_eq!(first_runnable(&phases).unwrap().unwrap().id, "P1");
    }

    #[test]
    fn first_runnable_falls_back_to_todo() {
        let phases = parse_str("### [done] P0 - x\n### [todo] P1 - y\n");
        assert_eq!(first_runnable(&phases).unwrap().unwrap().id, "P1");
    }

    #[test]
    fn first_runnable_fails_on_two_inflight() {
        let phases = parse_str("### [planning] P0 - a\n### [building] P1 - b\n");
        assert!(first_runnable(&phases).is_err());
    }

    #[test]
    fn title_strips_ascii_dash() {
        let phases = parse_str("### [todo] P3 - Wire the thing\n");
        assert_eq!(phases[0].title, "Wire the thing");
    }

    #[test]
    fn parses_planning_sealing_and_done() {
        let phases = parse_str(
            "### [planning] P0 - a\n### [sealing] P1 - b\n### [done] P2 - c (2026-08-22)\n",
        );
        assert_eq!(phases[0].status, PhaseStatus::Planning);
        assert_eq!(phases[1].status, PhaseStatus::Sealing);
        assert_eq!(phases[2].status, PhaseStatus::Done);
        assert_eq!(phases[2].title, "c (2026-08-22)");
    }

    #[test]
    fn done_detection() {
        let phases = parse_str("### [done] P0 - done (2026-01-01)\n");
        assert!(is_done(&phases, "P0"));
        assert!(!is_done(&phases, "P1"));
    }

    #[test]
    fn unmark_done_restores_todo_and_preserves_date() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        std::fs::write(
            &path,
            "### [done] P5 - Generate-path clone churn (2026-07-23)\n\nnotes\n",
        )
        .unwrap();
        assert!(unmark_done(&path, "P5").unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("### [todo] P5 - Generate-path clone churn (2026-07-23)\n"),
            "{text}"
        );
        assert!(!text.contains("[done]"));
        assert!(text.contains("2026-07-23"));
        let phases = parse_str(&text);
        assert!(!is_done(&phases, "P5"));
        assert_eq!(first_runnable(&phases).unwrap().unwrap().id, "P5");
    }

    #[test]
    fn unmark_done_preserves_gated_prefix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        std::fs::write(&path, "### [gated] [done] P9 - Delete old (2026-01-01)\n").unwrap();
        assert!(unmark_done(&path, "P9").unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("### [gated] [todo] P9 - Delete old"),
            "{text}"
        );
    }

    #[test]
    fn unmark_done_noop_when_not_done() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        std::fs::write(&path, "### [todo] P0 - pending\n").unwrap();
        assert!(!unmark_done(&path, "P0").unwrap());
    }

    #[test]
    fn set_status_rewrites_act_tag() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        std::fs::write(&path, "### [todo] P0 - Port CLI\n").unwrap();
        assert!(set_status(&path, "P0", PhaseStatus::Planning).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "### [planning] P0 - Port CLI\n");
    }

    #[test]
    fn status_changes_preserve_whitespace_annotations_and_user_prose() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        let source = "# Work\r\n\r\n  ###  [gated] [swarm] [high]   [todo]  P0 — Keep [todo] in title\r\ndepends_on: P9.\r\nCustom text without final newline";
        std::fs::write(&path, source).unwrap();
        assert!(set_status(&path, "P0", PhaseStatus::Building).unwrap());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            source.replacen("[todo]", "[building]", 1)
        );
    }

    #[test]
    fn set_status_keeps_gated_prefix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        std::fs::write(&path, "### [gated] [todo] P9 - Delete old\n").unwrap();
        assert!(set_status(&path, "P9", PhaseStatus::Sealing).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "### [gated] [sealing] P9 - Delete old\n");
    }

    #[test]
    fn parses_plain_and_swarm_strategy_tags() {
        let phases = parse_str(
            "### [plain] [todo] P0 - small slice\n### [swarm] [todo] P1 - migrate handlers\n",
        );
        assert_eq!(phases[0].strategy, BuildStrategy::Plain);
        assert_eq!(phases[1].strategy, BuildStrategy::Swarm);
        assert_eq!(phases[1].id, "P1");
    }

    #[test]
    fn parses_gated_swarm_heading() {
        let phases = parse_str("### [gated] [swarm] [todo] P9 - Rewrite every adapter\n");
        assert!(phases[0].gated);
        assert_eq!(phases[0].strategy, BuildStrategy::Swarm);
        assert_eq!(phases[0].status, PhaseStatus::Todo);
    }

    #[test]
    fn both_strategy_tags_are_not_a_heading() {
        let phases = parse_str("### [plain] [swarm] [todo] P0 - broken\n");
        assert!(phases.is_empty());
    }

    #[test]
    fn set_status_preserves_swarm_without_materializing_tier() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        std::fs::write(&path, "### [swarm] [todo] P3 - Migrate\n").unwrap();
        assert!(set_status(&path, "P3", PhaseStatus::Building).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "### [swarm] [building] P3 - Migrate\n");
    }

    #[test]
    fn parses_gated_swarm_high_heading() {
        let phases = parse_str("### [gated] [swarm] [high] [todo] P2 - Rewrite adapters\n");
        assert!(phases[0].gated);
        assert_eq!(phases[0].strategy, BuildStrategy::Swarm);
        assert_eq!(phases[0].tier, crate::domain::ModelTier::High);
        assert_eq!(phases[0].status, PhaseStatus::Todo);
        assert_eq!(phases[0].id, "P2");
    }

    #[test]
    fn missing_tier_defaults_to_medium() {
        let phases = parse_str("### [swarm] [todo] P1 - migrate handlers\n");
        assert_eq!(phases[0].tier, crate::domain::ModelTier::Medium);
        assert_eq!(phases[0].strategy, BuildStrategy::Swarm);
    }

    #[test]
    fn unknown_bracket_is_not_a_heading() {
        let phases = parse_str("### [weird] [todo] P0 - nope\n");
        assert!(phases.is_empty());
    }

    #[test]
    fn section_returns_the_body_up_to_the_next_phase() {
        assert_eq!(section(SAMPLE, "P0"), Some("blah"));
    }

    #[test]
    fn section_keeps_deeper_headings_inside_the_body() {
        let text = "### [done] P0 - a\nDid it.\n#### Notes\nmore\n## Carry-forward\nx\n";
        assert_eq!(section(text, "P0"), Some("Did it.\n#### Notes\nmore"));
    }

    #[test]
    fn section_is_empty_for_a_bare_heading() {
        assert_eq!(
            section("### [todo] P0 - a\n### [todo] P1 - b\n", "P0"),
            Some("")
        );
    }

    #[test]
    fn section_is_none_for_an_unknown_phase() {
        assert_eq!(section(SAMPLE, "P4"), None);
    }
}
