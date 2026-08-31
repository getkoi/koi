//! Machine-readable work-item list a split turn writes (ADR-0045).

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub const IMPLEMENT: &str = "implement";
pub const JUDGE: &str = "judge";
pub const ITEMS_FILE: &str = "items.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwarmKind {
    Implement,
    Judge,
}

impl SwarmKind {
    pub fn dir_name(self) -> &'static str {
        match self {
            Self::Implement => IMPLEMENT,
            Self::Judge => JUDGE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WorkItem {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Deserialize)]
struct WorkItemsFile {
    items: Vec<WorkItem>,
}

/// `{working_folder}/swarm/`
pub fn swarm_dir(working_folder: &Path) -> PathBuf {
    working_folder.join("swarm")
}

/// `{working_folder}/swarm/{kind}/`
pub fn kind_dir(working_folder: &Path, kind: SwarmKind) -> PathBuf {
    swarm_dir(working_folder).join(kind.dir_name())
}

pub fn items_path(working_folder: &Path, kind: SwarmKind) -> PathBuf {
    kind_dir(working_folder, kind).join(ITEMS_FILE)
}

pub fn scratch_dir(working_folder: &Path, kind: SwarmKind, id: &str) -> PathBuf {
    kind_dir(working_folder, kind).join(id)
}

/// Wipe `{working_folder}/swarm/{kind}/` if it exists, then recreate it (fail-closed).
pub fn reset_kind_dir(working_folder: &Path, kind: SwarmKind) -> Result<PathBuf> {
    let dir = kind_dir(working_folder, kind);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).with_context(|| format!("clearing {}", dir.display()))?;
    }
    std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
    Ok(dir)
}

/// Best-effort delete of `{working_folder}/swarm/{kind}/`. Drops empty `swarm/` too.
pub fn remove_kind_dir(working_folder: &Path, kind: SwarmKind) {
    let dir = kind_dir(working_folder, kind);
    let _ = std::fs::remove_dir_all(&dir);
    let parent = swarm_dir(working_folder);
    if parent.is_dir() {
        if let Ok(mut entries) = std::fs::read_dir(&parent) {
            if entries.next().is_none() {
                let _ = std::fs::remove_dir(&parent);
            }
        }
    }
}

/// Parse `items.json`. Fail-closed: missing, unreadable, empty, over-cap, or a bad `id`.
pub fn load(working_folder: &Path, kind: SwarmKind, max_workers: u32) -> Result<Vec<WorkItem>> {
    let path = items_path(working_folder, kind);
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading work items {}", path.display()))?;
    parse_str(&text, max_workers).with_context(|| format!("parsing {}", path.display()))
}

pub fn parse_str(text: &str, max_workers: u32) -> Result<Vec<WorkItem>> {
    let file: WorkItemsFile =
        serde_json::from_str(text).context("work items are not valid JSON")?;
    if file.items.is_empty() {
        bail!("work-item list is empty");
    }
    if file.items.len() as u32 > max_workers {
        bail!(
            "split emitted {} work items, over swarm.max_workers {max_workers}",
            file.items.len()
        );
    }
    let mut seen = std::collections::BTreeSet::new();
    for item in &file.items {
        validate_id(&item.id)?;
        if !seen.insert(item.id.as_str()) {
            bail!("duplicate work-item id `{}`", item.id);
        }
        if item.title.trim().is_empty() {
            bail!("work item `{}` has an empty title", item.id);
        }
    }
    Ok(file.items)
}

fn validate_id(id: &str) -> Result<()> {
    if id.is_empty() {
        bail!("work-item id is empty");
    }
    if id == "." || id == ".." || id.contains('/') || id.contains('\\') {
        bail!("work-item id `{id}` is not a safe directory name");
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_' || c == '-')
    {
        bail!("work-item id `{id}` is not a safe directory name");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_str_accepts_two_items_under_cap() {
        let items = parse_str(
            r#"{"items":[{"id":"a","title":"one"},{"id":"b","title":"two"}]}"#,
            8,
        )
        .unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "a");
    }

    #[test]
    fn parse_str_rejects_over_cap() {
        let err = parse_str(
            r#"{"items":[
                {"id":"1","title":"a"},{"id":"2","title":"b"},{"id":"3","title":"c"},
                {"id":"4","title":"d"},{"id":"5","title":"e"},{"id":"6","title":"f"},
                {"id":"7","title":"g"},{"id":"8","title":"h"},{"id":"9","title":"i"}
            ]}"#,
            8,
        )
        .unwrap_err();
        assert!(err.to_string().contains("max_workers"), "{err}");
    }

    #[test]
    fn parse_str_rejects_empty_list() {
        assert!(parse_str(r#"{"items":[]}"#, 8).is_err());
    }

    #[test]
    fn parse_str_rejects_unreadable_json() {
        assert!(parse_str("not json", 8).is_err());
    }

    #[test]
    fn parse_str_rejects_path_id() {
        assert!(parse_str(r#"{"items":[{"id":"../x","title":"no"}]}"#, 8).is_err());
        assert!(parse_str(r#"{"items":[{"id":"a/b","title":"no"}]}"#, 8).is_err());
    }

    #[test]
    fn parse_str_rejects_duplicate_ids() {
        assert!(parse_str(
            r#"{"items":[{"id":"a","title":"1"},{"id":"a","title":"2"}]}"#,
            8
        )
        .is_err());
    }

    #[test]
    fn reset_kind_dir_drops_stale_sibling_ids() {
        let dir = tempfile::tempdir().unwrap();
        let stale = scratch_dir(dir.path(), SwarmKind::Implement, "old");
        std::fs::create_dir_all(&stale).unwrap();
        std::fs::write(stale.join("NOTES.md"), "leftover").unwrap();
        reset_kind_dir(dir.path(), SwarmKind::Implement).unwrap();
        assert!(
            !stale.exists(),
            "prior-phase scratch must not survive reset"
        );
        assert!(kind_dir(dir.path(), SwarmKind::Implement).is_dir());
    }

    #[test]
    fn remove_kind_dir_drops_empty_swarm_parent() {
        let dir = tempfile::tempdir().unwrap();
        reset_kind_dir(dir.path(), SwarmKind::Implement).unwrap();
        std::fs::write(items_path(dir.path(), SwarmKind::Implement), "{}").unwrap();
        remove_kind_dir(dir.path(), SwarmKind::Implement);
        assert!(!kind_dir(dir.path(), SwarmKind::Implement).exists());
        assert!(!swarm_dir(dir.path()).exists());
    }

    #[test]
    fn remove_kind_dir_keeps_sibling_kind() {
        let dir = tempfile::tempdir().unwrap();
        reset_kind_dir(dir.path(), SwarmKind::Implement).unwrap();
        reset_kind_dir(dir.path(), SwarmKind::Judge).unwrap();
        remove_kind_dir(dir.path(), SwarmKind::Implement);
        assert!(!kind_dir(dir.path(), SwarmKind::Implement).exists());
        assert!(kind_dir(dir.path(), SwarmKind::Judge).is_dir());
        assert!(swarm_dir(dir.path()).is_dir());
    }
}
