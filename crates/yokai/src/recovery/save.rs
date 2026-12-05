//! Recovery episode documents (saves) and the `RECOVERY.md` index (ADR-0044).

use crate::domain::RecoveryMode;
use anyhow::{Context, Result};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const INDEX_HEADER: &str = "# Recovery log\n\nDriver-owned index of recovery saves (ADR-0044). Episode bodies live in `saves/`. Removed at `consolidate`; git history is the archive.\n";

/// One recovery episode persisted as a save.
#[derive(Debug, Clone)]
pub struct Episode {
    pub phase: String,
    pub mode: RecoveryMode,
    pub miss: String,
    pub decision: String,
    pub why: String,
    pub outcome: String,
    pub pointer: Option<String>,
}

/// Allocate the next `NNNN.md`, write it, and append an index line to `RECOVERY.md`.
pub fn write_episode(saves_dir: &Path, index_path: &Path, ep: &Episode) -> Result<PathBuf> {
    fs::create_dir_all(saves_dir).with_context(|| format!("creating {}", saves_dir.display()))?;
    let n = next_ordinal(saves_dir)?;
    let name = format!("{n:04}.md");
    let path = saves_dir.join(&name);
    // Agent-derived prose lands in committed files: strip terminal control
    // sequences (`tori::sanitize`) so viewing them never drives a terminal.
    fs::write(&path, tori::sanitize(&render_body(n, ep)))
        .with_context(|| format!("writing {}", path.display()))?;
    append_index(index_path, n, ep)?;
    Ok(path)
}

/// Concatenate the last `limit` save bodies (oldest of that window first) for Diagnose.
pub fn recent_bodies(saves_dir: &Path, limit: usize) -> String {
    let mut nums = ordinals(saves_dir);
    if nums.len() > limit {
        nums = nums.split_off(nums.len() - limit);
    }
    let mut out = String::new();
    for n in nums {
        let p = saves_dir.join(format!("{n:04}.md"));
        if let Ok(body) = fs::read_to_string(&p) {
            if !out.is_empty() {
                out.push_str("\n---\n");
            }
            out.push_str(&body);
        }
    }
    out
}

fn ordinals(saves_dir: &Path) -> Vec<u32> {
    let mut nums = Vec::new();
    let Ok(entries) = fs::read_dir(saves_dir) else {
        return nums;
    };
    for e in entries.flatten() {
        let name = e.file_name();
        let Some(s) = name.to_str() else { continue };
        let Some(stem) = s.strip_suffix(".md") else {
            continue;
        };
        if let Ok(n) = stem.parse::<u32>() {
            nums.push(n);
        }
    }
    nums.sort_unstable();
    nums
}

fn next_ordinal(saves_dir: &Path) -> Result<u32> {
    Ok(ordinals(saves_dir)
        .last()
        .copied()
        .unwrap_or(0)
        .saturating_add(1))
}

fn render_body(n: u32, ep: &Episode) -> String {
    let mut s = format!(
        "# Save {n:04}\n\n**Phase:** {}\n\n**Mode:** {}\n\n**Miss:** {}\n\n**Decision:** {}\n\n**Why:** {}\n\n**Outcome:** {}\n",
        ep.phase,
        ep.mode.as_str(),
        ep.miss,
        ep.decision,
        ep.why,
        ep.outcome,
    );
    if let Some(p) = &ep.pointer {
        s.push_str(&format!("\n**Pointer:** {p}\n"));
    }
    s
}

fn append_index(index_path: &Path, n: u32, ep: &Episode) -> Result<()> {
    if let Some(parent) = index_path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    let fresh = !index_path.exists();
    let mut f = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(index_path)
        .with_context(|| format!("opening {}", index_path.display()))?;
    if fresh {
        write!(f, "{INDEX_HEADER}")?;
    }
    let line = format!(
        "\n- [{n:04}](saves/{n:04}.md) — {} {} — {}",
        ep.phase,
        ep.mode.as_str(),
        ep.decision
    );
    writeln!(f, "{}", tori::sanitize(&line))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_episode_numbers_and_indexes() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let index = dir.path().join("RECOVERY.md");
        let ep = Episode {
            phase: "P0".into(),
            mode: RecoveryMode::Diagnose,
            miss: "Build did not converge".into(),
            decision: "grant_build".into(),
            why: "missing fixture".into(),
            outcome: "unresolved".into(),
            pointer: Some("FEEDBACK.md".into()),
        };
        write_episode(&saves, &index, &ep).unwrap();
        write_episode(&saves, &index, &ep).unwrap();
        assert!(saves.join("0001.md").is_file());
        assert!(saves.join("0002.md").is_file());
        let idx = fs::read_to_string(&index).unwrap();
        assert!(idx.contains("# Recovery log"));
        assert!(idx.contains("[0001](saves/0001.md)"));
        assert!(idx.contains("[0002](saves/0002.md)"));
        let bodies = recent_bodies(&saves, 3);
        assert!(bodies.contains("# Save 0001"));
        assert!(bodies.contains("# Save 0002"));
    }

    #[test]
    fn saves_and_index_are_sanitized() {
        let dir = tempfile::tempdir().unwrap();
        let saves = dir.path().join("saves");
        let index = dir.path().join("RECOVERY.md");
        let ep = Episode {
            phase: "P0".into(),
            mode: RecoveryMode::Diagnose,
            miss: "auth failed: \u{1b}[31mred\u{1b}[0m".into(),
            decision: "fix \u{1b}]0;title\u{7}now".into(),
            why: "screen \u{9b}2Jcleared".into(),
            outcome: "unresolved".into(),
            pointer: None,
        };
        let path = write_episode(&saves, &index, &ep).unwrap();
        let body = fs::read_to_string(path).unwrap();
        let idx = fs::read_to_string(&index).unwrap();
        for text in [&body, &idx] {
            assert!(
                !text.contains(['\u{1b}', '\u{9b}', '\u{7}']) && !text.contains("title"),
                "{text:?}"
            );
        }
        assert!(body.contains("auth failed: red"), "{body}");
        assert!(body.contains("screen cleared"), "{body}");
        assert!(idx.contains("fix now"));
    }
}
