//! The files a turn changed (ADR-0084).
//!
//! Before and after a turn the working tree is written as a Git tree through a
//! temporary index: `git add -A` and `git write-tree` with `GIT_INDEX_FILE` set
//! to a copy of the index. The person's index, branch and files are untouched;
//! the only trace is loose objects Git collects as garbage. Comparing the two
//! trees gives every file the turn added, changed or deleted, whether through an
//! edit tool or a command, and a commit the agent made during the turn does not
//! hide its changes. `.gitignore`d files are not seen. Outside a Git repository
//! there are no artifacts.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use tokio::process::Command;

/// Most files whose patch is kept; the rest are listed with their counts only.
pub const PATCHED_FILES: usize = 50;
/// Most bytes kept of one file's patch.
pub const PATCH_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Change {
    Added,
    Modified,
    Deleted,
}

/// A file the turn changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub path: String,
    pub change: Change,
    /// Lines added and removed; `None` for a binary file.
    pub lines: Option<(u32, u32)>,
    /// The unified diff, sanitized; `None` for a binary file or past [`PATCHED_FILES`].
    pub patch: Option<String>,
    /// The patch was cut to [`PATCH_BYTES`].
    pub truncated: bool,
}

/// The working tree at one moment, as a Git tree id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot(String);

async fn git(repo: &Path, args: &[&str], index: Option<&Path>) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    command
        .arg("-c")
        .arg("core.quotePath=false")
        .args(args)
        .current_dir(repo)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if let Some(index) = index {
        command.env("GIT_INDEX_FILE", index);
    }
    let output = command.output().await.ok()?;
    output.status.success().then_some(output.stdout)
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_string()
}

/// Removes the temporary index however the snapshot ends.
struct TempIndex(PathBuf);

impl Drop for TempIndex {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
        let _ = std::fs::remove_file(self.0.with_extension("lock"));
    }
}

/// The working tree as a tree id, or `None` outside a Git repository.
pub async fn snapshot(repo: &Path) -> Option<Snapshot> {
    let index = text(git(repo, &["rev-parse", "--git-path", "index"], None).await?);
    let index = repo.join(index);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let temp = TempIndex(
        std::env::temp_dir().join(format!("yokai-chat-index-{}-{nanos}", std::process::id())),
    );
    // A copy of the real index keeps Git's stat cache: only changed files are hashed.
    if index.is_file() {
        std::fs::copy(&index, &temp.0).ok()?;
    }
    git(repo, &["add", "-A"], Some(&temp.0)).await?;
    let tree = text(git(repo, &["write-tree"], Some(&temp.0)).await?);
    (!tree.is_empty()).then_some(Snapshot(tree))
}

/// What changed between two snapshots.
pub async fn changes(repo: &Path, before: &Snapshot, after: &Snapshot) -> Vec<Artifact> {
    if before == after {
        return Vec::new();
    }
    let (from, to) = (before.0.as_str(), after.0.as_str());
    let Some(status) = git(
        repo,
        &["diff", "--no-renames", "--name-status", "-z", from, to],
        None,
    )
    .await
    else {
        return Vec::new();
    };
    let numstat = git(
        repo,
        &["diff", "--no-renames", "--numstat", "-z", from, to],
        None,
    )
    .await
    .unwrap_or_default();
    let counts = parse_numstat(&String::from_utf8_lossy(&numstat));
    let mut artifacts = Vec::new();
    for (change, path) in parse_name_status(&String::from_utf8_lossy(&status)) {
        let lines = counts
            .iter()
            .find(|(p, _)| *p == path)
            .and_then(|(_, lines)| *lines);
        artifacts.push(Artifact {
            path,
            change,
            lines,
            patch: None,
            truncated: false,
        });
    }
    for artifact in artifacts
        .iter_mut()
        .filter(|a| a.lines.is_some())
        .take(PATCHED_FILES)
    {
        let patch = git(
            repo,
            &[
                "diff",
                "--no-renames",
                "--no-color",
                from,
                to,
                "--",
                &artifact.path,
            ],
            None,
        )
        .await;
        if let Some(patch) = patch {
            let mut patch = tori::sanitize(&String::from_utf8_lossy(&patch));
            if patch.len() > PATCH_BYTES {
                let mut cut = PATCH_BYTES;
                while !patch.is_char_boundary(cut) {
                    cut -= 1;
                }
                patch.truncate(cut);
                artifact.truncated = true;
            }
            artifact.patch = Some(patch);
        }
    }
    artifacts
}

/// `M\0path\0A\0path\0…`
fn parse_name_status(text: &str) -> Vec<(Change, String)> {
    let mut parts = text.split('\0').filter(|p| !p.is_empty());
    let mut out = Vec::new();
    while let (Some(code), Some(path)) = (parts.next(), parts.next()) {
        let change = match code.chars().next() {
            Some('A') => Change::Added,
            Some('D') => Change::Deleted,
            _ => Change::Modified,
        };
        out.push((change, tori::sanitize(path)));
    }
    out
}

/// `added\tremoved\tpath\0…`; `-\t-\t` for a binary file.
fn parse_numstat(text: &str) -> Vec<(String, Option<(u32, u32)>)> {
    text.split('\0')
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            let (added, removed, path) = (fields.next()?, fields.next()?, fields.next()?);
            let lines = added.parse().ok().zip(removed.parse().ok());
            Some((tori::sanitize(path), lines))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn run(dir: &Path, args: &[&str]) {
        let ok = Command::new("git")
            .args(args)
            .current_dir(dir)
            .output()
            .await
            .unwrap()
            .status
            .success();
        assert!(ok, "git {args:?}");
    }

    async fn repo() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        run(dir.path(), &["init", "-q"]).await;
        run(dir.path(), &["config", "user.email", "t@example.com"]).await;
        run(dir.path(), &["config", "user.name", "t"]).await;
        std::fs::write(dir.path().join("keep.txt"), "one\n").unwrap();
        std::fs::write(dir.path().join("gone.txt"), "bye\n").unwrap();
        std::fs::write(dir.path().join(".gitignore"), "ignored/\n").unwrap();
        run(dir.path(), &["add", "-A"]).await;
        run(dir.path(), &["commit", "-qm", "start"]).await;
        dir
    }

    #[tokio::test]
    async fn a_turn_s_added_changed_and_deleted_files_are_found() {
        let dir = repo().await;
        // Work the person had not committed before the turn is not the turn's.
        std::fs::write(dir.path().join("mine.txt"), "draft\n").unwrap();
        let before = snapshot(dir.path()).await.expect("a git repository");

        std::fs::write(dir.path().join("keep.txt"), "one\ntwo\n").unwrap();
        std::fs::write(dir.path().join("new.txt"), "hello\n").unwrap();
        std::fs::remove_file(dir.path().join("gone.txt")).unwrap();
        std::fs::create_dir(dir.path().join("ignored")).unwrap();
        std::fs::write(dir.path().join("ignored/cache"), "x").unwrap();
        let after = snapshot(dir.path()).await.unwrap();

        let found = changes(dir.path(), &before, &after).await;
        let summary: Vec<String> = found
            .iter()
            .map(|a| format!("{} {:?} {:?}", a.path, a.change, a.lines))
            .collect();
        assert_eq!(
            summary,
            [
                "gone.txt Deleted Some((0, 1))",
                "keep.txt Modified Some((1, 0))",
                "new.txt Added Some((1, 0))",
            ]
        );
        assert!(found[1].patch.as_ref().unwrap().contains("+two"));
    }

    #[tokio::test]
    async fn the_person_s_index_is_not_touched() {
        let dir = repo().await;
        std::fs::write(dir.path().join("new.txt"), "hello\n").unwrap();
        snapshot(dir.path()).await.unwrap();
        let staged = Command::new("git")
            .args(["diff", "--cached", "--name-only"])
            .current_dir(dir.path())
            .output()
            .await
            .unwrap();
        assert!(staged.stdout.is_empty(), "nothing was staged");
    }

    #[tokio::test]
    async fn a_commit_made_during_the_turn_still_shows() {
        let dir = repo().await;
        let before = snapshot(dir.path()).await.unwrap();
        std::fs::write(dir.path().join("keep.txt"), "changed\n").unwrap();
        run(dir.path(), &["commit", "-qam", "agent"]).await;
        let after = snapshot(dir.path()).await.unwrap();
        let found = changes(dir.path(), &before, &after).await;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, "keep.txt");
    }

    #[tokio::test]
    async fn outside_git_there_is_no_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        assert!(snapshot(dir.path()).await.is_none());
    }
}
