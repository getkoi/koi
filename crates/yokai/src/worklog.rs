//! Parse `WORKLOG.md` into a phase list. The worklog is the supervisor's source
//! of truth for "what's next" and "did the last phase land".

use crate::domain::{Phase, PhaseStatus};
use anyhow::{Context, Result};
use std::path::Path;

pub fn parse(path: &Path) -> Result<Vec<Phase>> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading worklog {}", path.display()))?;
    Ok(parse_str(&text))
}

/// A phase is any `###` heading carrying a status glyph and a `P<digits>` id:
///   `### ⬜ P0 — Port the CLI entrypoint`
///   `### 🔒 ⬜ P9 — Delete old compiler (gated)`
///   `### ✅ P0 — Port the CLI entrypoint (2026-01-01)`
pub fn parse_str(text: &str) -> Vec<Phase> {
    let mut phases = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("###") {
            continue;
        }
        let Some(status) = status_of(trimmed) else {
            continue;
        };
        let Some(id) = phase_id(trimmed) else {
            continue;
        };
        let gated = trimmed.contains('🔒');
        let title = title_of(trimmed, &id);
        phases.push(Phase {
            id,
            title,
            status,
            gated,
        });
    }
    phases
}

fn status_of(line: &str) -> Option<PhaseStatus> {
    if line.contains('✅') {
        Some(PhaseStatus::Done)
    } else if line.contains('🟡') {
        Some(PhaseStatus::InProgress)
    } else if line.contains('⬜') {
        Some(PhaseStatus::Pending)
    } else {
        None
    }
}

/// First whitespace/punctuation-delimited token shaped like `P<digits>`.
fn phase_id(line: &str) -> Option<String> {
    line.split(|c: char| !c.is_alphanumeric())
        .find(|tok| {
            let b = tok.as_bytes();
            b.len() >= 2 && b[0] == b'P' && b[1..].iter().all(u8::is_ascii_digit)
        })
        .map(|s| s.to_string())
}

fn title_of(line: &str, id: &str) -> String {
    if let Some(pos) = line.find(id) {
        line[pos + id.len()..]
            .trim_start_matches([' ', '—', '-', ':'])
            .trim()
            .to_string()
    } else {
        line.trim_start_matches('#').trim().to_string()
    }
}

/// First phase still pending — what the supervisor runs next.
pub fn first_pending(phases: &[Phase]) -> Option<&Phase> {
    phases.iter().find(|p| p.status == PhaseStatus::Pending)
}

/// Did `id` reach Done? (Used to verify a phase actually advanced.)
pub fn is_done(phases: &[Phase], id: &str) -> bool {
    phases
        .iter()
        .any(|p| p.id == id && p.status == PhaseStatus::Done)
}

/// Turn a done phase heading back to pending (ADR-0036). Leaves the file dirty —
/// no commit. Returns whether a heading was rewritten.
///
/// `### ✅ P0 — Title (2026-01-01)` → `### ⬜ P0 — Title`
/// `### 🔒 ✅ P9 — …` → `### 🔒 ⬜ P9 — …`
pub fn unmark_done(path: &Path, id: &str) -> Result<bool> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("reading worklog {}", path.display()))?;
    let mut changed = false;
    let mut out = String::with_capacity(text.len());
    for (i, line) in text.lines().enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("###")
            && trimmed.contains('✅')
            && phase_id(trimmed).as_deref() == Some(id)
        {
            changed = true;
            out.push_str(&unmark_heading_line(line));
        } else {
            out.push_str(line);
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

fn unmark_heading_line(line: &str) -> String {
    let mut s = line.replacen('✅', "⬜", 1);
    // Drop a trailing done-date suffix like ` (2026-01-01)`.
    if let Some(open) = s.rfind(" (") {
        let rest = &s[open + 2..];
        if let Some(inner) = rest.strip_suffix(')') {
            if !inner.is_empty()
                && inner.chars().all(|c| c.is_ascii_digit() || c == '-')
                && inner.contains('-')
            {
                s.truncate(open);
            }
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    const SAMPLE: &str = "\
# proj worklog

## Tasks

### ⬜ P0 — Port the CLI entrypoint
blah

### 🟡 P1 — first real slice
depends_on: P0.

### 🔒 ⬜ P9 — Delete the old implementation (gated)
GATED: human only.
";

    #[test]
    fn parses_statuses_ids_and_gating() {
        let phases = parse_str(SAMPLE);
        assert_eq!(phases.len(), 3);

        assert_eq!(phases[0].id, "P0");
        assert_eq!(phases[0].status, PhaseStatus::Pending);
        assert!(!phases[0].gated);

        assert_eq!(phases[1].id, "P1");
        assert_eq!(phases[1].status, PhaseStatus::InProgress);

        assert_eq!(phases[2].id, "P9");
        assert_eq!(phases[2].status, PhaseStatus::Pending);
        assert!(phases[2].gated);
    }

    #[test]
    fn first_pending_skips_in_progress() {
        let phases = parse_str(SAMPLE);
        assert_eq!(first_pending(&phases).unwrap().id, "P0");
    }

    #[test]
    fn title_strips_dash_and_glyphs() {
        let phases = parse_str("### ⬜ P3 — Wire the thing\n");
        assert_eq!(phases[0].title, "Wire the thing");
    }

    #[test]
    fn done_detection() {
        let phases = parse_str("### ✅ P0 — done (2026-01-01)\n");
        assert!(is_done(&phases, "P0"));
        assert!(!is_done(&phases, "P1"));
    }

    #[test]
    fn unmark_done_restores_pending_and_drops_date() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("WORKLOG.md");
        std::fs::write(
            &path,
            "### ✅ P5 — Generate-path clone churn (2026-07-23)\n\nnotes\n",
        )
        .unwrap();
        assert!(unmark_done(&path, "P5").unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("### ⬜ P5 — Generate-path clone churn\n"),
            "{text}"
        );
        assert!(!text.contains('✅'));
        assert!(!text.contains("2026-07-23"));
        let phases = parse_str(&text);
        assert!(!is_done(&phases, "P5"));
        assert_eq!(first_pending(&phases).unwrap().id, "P5");
    }

    #[test]
    fn unmark_done_preserves_gated_prefix() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("WORKLOG.md");
        std::fs::write(&path, "### 🔒 ✅ P9 — Delete old (2026-01-01)\n").unwrap();
        assert!(unmark_done(&path, "P9").unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("### 🔒 ⬜ P9 — Delete old"), "{text}");
    }

    #[test]
    fn unmark_done_noop_when_not_done() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("WORKLOG.md");
        std::fs::write(&path, "### ⬜ P0 — pending\n").unwrap();
        assert!(!unmark_done(&path, "P0").unwrap());
    }
}
