//! Parse `WORKLOG.md` into a phase list. The worklog is the supervisor's source
//! of truth for "what's next" and "did the last phase land".

use crate::domain::{Phase, PhaseStatus};
use anyhow::{bail, Context, Result};
use std::path::Path;

pub fn parse(path: &Path) -> Result<Vec<Phase>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading worklog {}", path.display()))?;
    Ok(parse_str(&text))
}

/// A phase is any `###` heading with a status tag and a `P<digits>` id:
///   `### [todo] P0 - Port the CLI entrypoint`
///   `### [gated] [todo] P9 - Delete old compiler`
///   `### [done] P0 - Port the CLI entrypoint (2026-01-01)`
///
/// Glyph headings (`⬜` / `🟡` / `✅` / `🔒`) are not phases.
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
    let (status, rest) = take_status_tag(rest)?;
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
    })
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

/// First in-flight phase, else first `[todo]`. Two in-flight phases fail closed.
pub fn first_runnable(phases: &[Phase]) -> Result<Option<&Phase>> {
    let inflight: Vec<&Phase> = phases.iter().filter(|p| p.status.is_inflight()).collect();
    if inflight.len() > 1 {
        let ids: Vec<&str> = inflight.iter().map(|p| p.id.as_str()).collect();
        bail!(
            "multiple in-flight worklog phases ({}) — edit WORKLOG so only one is [planning], [building], or [sealing]",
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

/// Rewrite one heading's status tag. Keeps `[gated]` and the title. Leaving
/// `[done]` drops a trailing `(YYYY-MM-DD)` date. Returns whether a heading
/// was rewritten.
pub fn set_status(path: &Path, id: &str, status: PhaseStatus) -> Result<bool> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading worklog {}", path.display()))?;
    let mut changed = false;
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.lines().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        match parse_heading(line) {
            Some(phase) if phase.id == id => {
                let title = if status == PhaseStatus::Done {
                    phase.title
                } else {
                    strip_done_date(&phase.title).to_string()
                };
                let heading = format_heading(phase.gated, status, &phase.id, &title);
                let indent_len = line.len() - line.trim_start().len();
                out.push_str(&line[..indent_len]);
                out.push_str(&heading);
                changed = true;
            }
            _ => out.push_str(line),
        }
    }
    if text.ends_with('\n') {
        out.push('\n');
    }
    if changed {
        std::fs::write(path, out).with_context(|| format!("writing worklog {}", path.display()))?;
    }
    Ok(changed)
}

fn format_heading(gated: bool, status: PhaseStatus, id: &str, title: &str) -> String {
    if gated {
        format!("### [gated] {} {id} - {title}", status.tag())
    } else {
        format!("### {} {id} - {title}", status.tag())
    }
}

fn strip_done_date(title: &str) -> &str {
    if let Some(open) = title.rfind(" (") {
        let rest = &title[open + 2..];
        if let Some(inner) = rest.strip_suffix(')') {
            if !inner.is_empty()
                && inner.chars().all(|c| c.is_ascii_digit() || c == '-')
                && inner.contains('-')
            {
                return title[..open].trim_end();
            }
        }
    }
    title
}

/// Turn a done phase heading back to `[todo]` (ADR-0036). Leaves the file dirty —
/// no commit. Returns whether a heading was rewritten.
pub fn unmark_done(path: &Path, id: &str) -> Result<bool> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading worklog {}", path.display()))?;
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
# proj worklog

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

        assert_eq!(phases[1].id, "P1");
        assert_eq!(phases[1].status, PhaseStatus::Building);

        assert_eq!(phases[2].id, "P9");
        assert_eq!(phases[2].status, PhaseStatus::Todo);
        assert!(phases[2].gated);
    }

    #[test]
    fn glyph_headings_are_not_phases() {
        let phases = parse_str("### ⬜ P0 — Port the CLI\n### ✅ P1 — done\n");
        assert!(phases.is_empty());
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
    fn unmark_done_restores_todo_and_drops_date() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("WORKLOG.md");
        std::fs::write(
            &path,
            "### [done] P5 - Generate-path clone churn (2026-07-23)\n\nnotes\n",
        )
        .unwrap();
        assert!(unmark_done(&path, "P5").unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("### [todo] P5 - Generate-path clone churn\n"),
            "{text}"
        );
        assert!(!text.contains("[done]"));
        assert!(!text.contains("2026-07-23"));
        let phases = parse_str(&text);
        assert!(!is_done(&phases, "P5"));
        assert_eq!(first_runnable(&phases).unwrap().unwrap().id, "P5");
    }

    #[test]
    fn unmark_done_preserves_gated_prefix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("WORKLOG.md");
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
        let path = dir.path().join("WORKLOG.md");
        std::fs::write(&path, "### [todo] P0 - pending\n").unwrap();
        assert!(!unmark_done(&path, "P0").unwrap());
    }

    #[test]
    fn set_status_rewrites_act_tag() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("WORKLOG.md");
        std::fs::write(&path, "### [todo] P0 - Port CLI\n").unwrap();
        assert!(set_status(&path, "P0", PhaseStatus::Planning).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "### [planning] P0 - Port CLI\n");
    }

    #[test]
    fn set_status_keeps_gated_prefix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("WORKLOG.md");
        std::fs::write(&path, "### [gated] [todo] P9 - Delete old\n").unwrap();
        assert!(set_status(&path, "P9", PhaseStatus::Sealing).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text, "### [gated] [sealing] P9 - Delete old\n");
    }
}
