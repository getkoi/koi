//! Parse `BACKLOG.md` into a phase list. The backlog is the supervisor's source
//! of truth for "what's next" and "did the last phase land".

use crate::domain::{Phase, PhaseStatus};
use anyhow::{bail, Context, Result};
use std::path::Path;

pub fn parse(path: &Path) -> Result<Vec<Phase>> {
    if crate::board::is_board(path) {
        return Ok(crate::board::Board::read(path)?
            .tasks
            .iter()
            .map(|t| t.phase())
            .collect());
    }
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading backlog {}", path.display()))?;
    Ok(parse_str(&text))
}

/// A phase is any `###` heading with a status tag and a `P<digits>` id:
///   `### [todo] P0 - Port the CLI entrypoint`
///   `### [gated] [high] [todo] P9 - Delete old compiler`
///   `### [done] P0 - Port the CLI entrypoint (2026-01-01)`
///
/// A leftover `[plain]` or `[swarm]` token is skipped. It is not a phase field.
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
    let mut rest = trimmed.strip_prefix("###")?.trim_start();
    let mut gated = false;
    let mut tier = crate::domain::ModelTier::Medium;
    let mut status = None;
    while let Some((tag, after)) = next_bracket(rest) {
        if tag == "plain" || tag == "swarm" {
            rest = after;
            continue;
        }
        if status.is_none() && tag == "gated" && !gated {
            gated = true;
            rest = after;
            continue;
        }
        if status.is_none() {
            if let Some(parsed) = crate::domain::ModelTier::from_tag(&format!("[{tag}]")) {
                tier = parsed;
                rest = after;
                continue;
            }
            if let Some(parsed) = PhaseStatus::from_tag(&format!("[{tag}]")) {
                status = Some(parsed);
                rest = after;
                continue;
            }
        }
        break;
    }
    let status = status?;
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
        tier,
    })
}

/// The next `[tag]` at the start of `s`, after leading spaces.
fn next_bracket(s: &str) -> Option<(&str, &str)> {
    let s = s.trim_start();
    let rest = s.strip_prefix('[')?;
    let close = rest.find(']')?;
    Some((&rest[..close], &rest[close + 1..]))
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

/// Rewrite one heading's status tag. Keeps `[gated]`, the tier tag, the title, and any
/// trailing date. A leftover `[plain]` or `[swarm]` token is removed. Returns whether a
/// heading was rewritten.
pub fn set_status(path: &Path, id: &str, status: PhaseStatus) -> Result<bool> {
    if crate::board::is_board(path) {
        return crate::board::set_status(path, id, status, false);
    }
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading backlog {}", path.display()))?;
    let mut changed = false;
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        match parse_heading(line) {
            Some(phase) if phase.id == id => {
                let prefix_end = line.find(&phase.id).unwrap_or(line.len());
                let (prefix, suffix) = line.split_at(prefix_end);
                let stripped = strip_legacy_strategy_tags(prefix);
                if let Some(start) = stripped.find(phase.status.tag()) {
                    out.push_str(&stripped[..start]);
                    out.push_str(status.tag());
                    out.push_str(&stripped[start + phase.status.tag().len()..]);
                    out.push_str(suffix);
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

/// Drop leftover `[plain]` / `[swarm]` tokens and one separating space beside each.
fn strip_legacy_strategy_tags(prefix: &str) -> String {
    let mut out = String::new();
    let mut rest = prefix;
    loop {
        let plain = rest.find("[plain]");
        let swarm = rest.find("[swarm]");
        let start = match (plain, swarm) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => break,
        };
        out.push_str(&rest[..start]);
        rest = &rest[start + "[plain]".len()..];
        if out.ends_with(' ') && rest.starts_with(' ') {
            rest = &rest[1..];
        }
    }
    out.push_str(rest);
    out
}

/// Turn a done phase heading back to `[todo]` (ADR-0036). Leaves the file dirty —
/// no commit. Returns whether a heading was rewritten.
pub fn unmark_done(path: &Path, id: &str) -> Result<bool> {
    if crate::board::is_board(path) {
        return crate::board::set_status(path, id, PhaseStatus::Todo, true);
    }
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
        assert_eq!(phases[0].tier, crate::domain::ModelTier::Medium);

        assert_eq!(phases[1].id, "P1");
        assert_eq!(phases[1].status, PhaseStatus::Building);

        assert_eq!(phases[2].id, "P9");
        assert_eq!(phases[2].status, PhaseStatus::Todo);
        assert!(phases[2].gated);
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
            "# Work\r\n\r\n  ###  [gated] [high]   [building]  P0 — Keep [todo] in title\r\ndepends_on: P9.\r\nCustom text without final newline"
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
    fn leftover_plain_and_swarm_tags_are_ignored() {
        let phases = parse_str(
            "### [plain] [todo] P0 - small slice\n### [swarm] [todo] P1 - migrate handlers\n",
        );
        assert_eq!(phases[0].id, "P0");
        assert_eq!(phases[0].status, PhaseStatus::Todo);
        assert_eq!(phases[1].id, "P1");
        assert_eq!(phases[1].title, "migrate handlers");
    }

    #[test]
    fn parses_gated_heading_with_a_leftover_swarm_tag() {
        let phases = parse_str("### [gated] [swarm] [todo] P9 - Rewrite every adapter\n");
        assert!(phases[0].gated);
        assert_eq!(phases[0].status, PhaseStatus::Todo);
        assert_eq!(phases[0].id, "P9");
    }

    #[test]
    fn both_legacy_strategy_tags_still_parse() {
        let phases = parse_str("### [plain] [swarm] [todo] P0 - broken\n");
        assert_eq!(phases.len(), 1);
        assert_eq!(phases[0].id, "P0");
        assert_eq!(phases[0].status, PhaseStatus::Todo);
    }

    #[test]
    fn set_status_strips_swarm_without_materializing_tier() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        std::fs::write(&path, "### [swarm] [todo] P3 - Migrate\n").unwrap();
        assert!(set_status(&path, "P3", PhaseStatus::Building).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "### [building] P3 - Migrate\n");
    }

    #[test]
    fn parses_gated_high_heading_and_skips_swarm() {
        let phases = parse_str("### [gated] [swarm] [high] [todo] P2 - Rewrite adapters\n");
        assert!(phases[0].gated);
        assert_eq!(phases[0].tier, crate::domain::ModelTier::High);
        assert_eq!(phases[0].status, PhaseStatus::Todo);
        assert_eq!(phases[0].id, "P2");
    }

    #[test]
    fn missing_tier_defaults_to_medium() {
        let phases = parse_str("### [swarm] [todo] P1 - migrate handlers\n");
        assert_eq!(phases[0].tier, crate::domain::ModelTier::Medium);
        assert_eq!(phases[0].id, "P1");
    }

    #[test]
    fn set_status_strips_plain_and_keeps_the_date() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        std::fs::write(
            &path,
            "### [plain] [low] [done] P5 - Generate-path clone churn (2026-07-23)\n",
        )
        .unwrap();
        assert!(set_status(&path, "P5", PhaseStatus::Todo).unwrap());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "### [low] [todo] P5 - Generate-path clone churn (2026-07-23)\n"
        );
    }

    #[test]
    fn unknown_bracket_is_not_a_heading() {
        let phases = parse_str("### [weird] [todo] P0 - nope\n");
        assert!(phases.is_empty());
    }
}
