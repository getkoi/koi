//! Board-backed execution access, plus the explicit legacy Markdown importer.

#[cfg(test)]
use crate::domain::BuildStrategy;
use crate::domain::{Phase, PhaseStatus};
use anyhow::{bail, Context, Result};
use std::path::Path;

pub fn parse(path: &Path) -> Result<Vec<Phase>> {
    crate::board::phases(path.parent().context("summary has no working folder")?)
}

pub use koi_board::legacy::parse_str;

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
    crate::board::set_status(
        path.parent().context("summary has no working folder")?,
        id,
        status,
    )
}

/// Reset provisional completion after a failed supervisor contract.
pub fn unmark_done(path: &Path, id: &str) -> Result<bool> {
    let phases = parse(path)?;
    if !phases
        .iter()
        .any(|p| p.id == id && p.status == PhaseStatus::Done)
    {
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
        crate::board::test_write(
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
        crate::board::test_write(&path, "### [gated] [done] P9 - Delete old (2026-01-01)\n")
            .unwrap();
        assert!(unmark_done(&path, "P9").unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("### [gated] [todo] P9 - Delete old"),
            "{text}"
        );
    }

    #[test]
    fn unmark_done_noop_when_not_done() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        crate::board::test_write(&path, "### [todo] P0 - pending\n").unwrap();
        assert!(!unmark_done(&path, "P0").unwrap());
    }

    #[test]
    fn set_status_rewrites_act_tag() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        crate::board::test_write(&path, "### [todo] P0 - Port CLI\n").unwrap();
        assert!(set_status(&path, "P0", PhaseStatus::Planning).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("### [planning] P0 - Port CLI"));
    }

    #[test]
    fn status_changes_preserve_whitespace_annotations_and_user_prose() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        let source = "# Work\r\n\r\n  ###  [gated] [swarm] [high]   [todo]  P0 — Keep [todo] in title\r\nCustom text without final newline";
        crate::board::test_write(&path, source).unwrap();
        assert!(set_status(&path, "P0", PhaseStatus::Building).unwrap());
        let board = crate::board::read(&crate::board::path(dir.path())).unwrap();
        let card = &board.active().unwrap().cards[0];
        assert_eq!(card.status, PhaseStatus::Building);
        assert!(card.gated);
        assert_eq!(board.active().unwrap().extra["legacy_markdown"], source);
        assert!(card
            .description
            .contains("Custom text without final newline"));
    }

    #[test]
    fn set_status_keeps_gated_prefix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("BACKLOG.md");
        crate::board::test_write(&path, "### [gated] [todo] P9 - Delete old\n").unwrap();
        assert!(set_status(&path, "P9", PhaseStatus::Sealing).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("### [gated] [sealing] P9 - Delete old"));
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
        crate::board::test_write(&path, "### [swarm] [todo] P3 - Migrate\n").unwrap();
        assert!(set_status(&path, "P3", PhaseStatus::Building).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("### [swarm] [building] P3 - Migrate"));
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
}
