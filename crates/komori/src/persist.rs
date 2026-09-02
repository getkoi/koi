//! Watch-file path, sibling lock, and JSON load/save under git-common-dir.

use crate::inbox::ThreadState;
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};

/// Persisted komori JSON for one PR. Snake_case; not the GraphQL envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchFile {
    pub host: String,
    pub owner: String,
    pub repo: String,
    pub pr: u32,
    #[serde(default)]
    pub threads: BTreeMap<String, ThreadRecord>,
}

/// One thread's persisted fields. `produced_commit` / `reply_id` filled after a host reply.
/// `reason` / `last_host_step` are nullable so watch JSON from before those fields still loads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreadRecord {
    pub state: ThreadState,
    pub seen_comment_id: String,
    pub seen_updated_at: String,
    pub baseline_oid: Option<String>,
    pub attempt: u32,
    pub produced_commit: Option<String>,
    pub reply_id: Option<String>,
    /// Fenced ` ```reply ` draft from the turn. Written as soon as extract succeeds.
    /// Cleared on `replied`. Left on parked / halted / working so resume can publish.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_draft: Option<String>,
    /// Park / halt cause (`no commit`, `red check`, `dirty tree we did not make`, …).
    /// Cleared on `replied` / `working`. `[r]` leaves it until the next dispatch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Last host step that ran (`verify`, `check`, `ff-push`, `oid`, `reply`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_host_step: Option<String>,
}

impl WatchFile {
    pub fn new(
        host: impl Into<String>,
        owner: impl Into<String>,
        repo: impl Into<String>,
        pr: u32,
    ) -> Self {
        Self {
            host: host.into(),
            owner: owner.into(),
            repo: repo.into(),
            pr,
            threads: BTreeMap::new(),
        }
    }
}

/// `{common_dir}/komori/{host}/{owner}/{repo}/{pr}.json`
pub fn watch_path(common_dir: &Path, host: &str, owner: &str, repo: &str, pr: u32) -> PathBuf {
    common_dir
        .join("komori")
        .join(host)
        .join(owner)
        .join(repo)
        .join(format!("{pr}.json"))
}

/// Sibling `{pr}.lock` next to the watch JSON.
pub fn lock_path(json_path: &Path) -> PathBuf {
    json_path.with_extension("lock")
}

/// Exclusive-create the sibling lock. Second acquire fails with [`LockHeld`].
#[derive(Debug)]
#[must_use = "dropping the lock releases it"]
pub struct WatchLock {
    path: PathBuf,
}

/// Second acquire on the same PR: lock file already exists.
#[derive(Debug)]
pub struct LockHeld {
    pub path: PathBuf,
}

impl std::fmt::Display for LockHeld {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "lock held at {}", self.path.display())
    }
}

impl std::error::Error for LockHeld {}

/// Create parent dirs and exclusive-create `{pr}.lock`. Does not steal an existing lock.
pub fn acquire(json_path: &Path) -> Result<WatchLock> {
    let path = lock_path(json_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(_) => Ok(WatchLock { path }),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Err(anyhow!(LockHeld { path })),
        Err(e) => Err(e).with_context(|| format!("creating lock {}", path.display())),
    }
}

impl Drop for WatchLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub fn save(path: &Path, watch: &WatchFile) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(watch).context("serializing watch file")?;
    fs::write(path, json).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

/// Flip every `parked` record to `unseen`. Keeps `seen_comment_id` /
/// `seen_updated_at`. Leaves `reason` / `last_host_step` / `reply_draft`
/// until the next dispatch (those clear when state becomes `working`).
/// Does not touch `halted` / `replied` / `working`.
pub fn retry_parked(watch: &mut WatchFile) -> usize {
    let mut n = 0;
    for rec in watch.threads.values_mut() {
        if rec.state == ThreadState::Parked {
            rec.state = ThreadState::Unseen;
            n += 1;
        }
    }
    n
}

pub fn load(path: &Path) -> Result<WatchFile> {
    let text = fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
}

/// `git rev-parse --git-common-dir` from `cwd`. Relative output is joined to `cwd` and made absolute.
pub fn git_common_dir(cwd: &Path) -> Result<PathBuf> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--git-common-dir"])
        .current_dir(cwd)
        .output()
        .context("running git rev-parse --git-common-dir")?;
    if !out.status.success() {
        anyhow::bail!(
            "git rev-parse --git-common-dir failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    let printed = String::from_utf8_lossy(&out.stdout);
    let printed = printed.trim();
    if printed.is_empty() {
        anyhow::bail!("git rev-parse --git-common-dir printed nothing");
    }
    let path = Path::new(printed);
    if path.is_absolute() {
        Ok(path.to_path_buf())
    } else {
        let cwd = if cwd.is_absolute() {
            cwd.to_path_buf()
        } else {
            std::path::absolute(cwd).context("absolutizing cwd for git-common-dir")?
        };
        Ok(cwd.join(path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::ThreadState;

    fn sample_watch() -> WatchFile {
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", 51);
        watch.threads.insert(
            "PRRT_a".into(),
            ThreadRecord {
                state: ThreadState::Replied,
                seen_comment_id: "PRRC_a".into(),
                seen_updated_at: "2026-08-01T00:00:00Z".into(),
                baseline_oid: None,
                attempt: 2,
                produced_commit: None,
                reply_id: None,
                reply_draft: None,
                reason: None,
                last_host_step: None,
            },
        );
        watch.threads.insert(
            "PRRT_b".into(),
            ThreadRecord {
                state: ThreadState::Working,
                seen_comment_id: "PRRC_b".into(),
                seen_updated_at: "2026-08-01T01:00:00Z".into(),
                baseline_oid: Some("abc123".into()),
                attempt: 1,
                produced_commit: Some("def456".into()),
                reply_id: Some("PRRC_reply".into()),
                reply_draft: None,
                reason: None,
                last_host_step: None,
            },
        );
        watch
    }

    #[test]
    fn watch_path_string() {
        let path = watch_path(
            Path::new("/var/git/repo.git"),
            "github.com",
            "getkoi",
            "koi",
            51,
        );
        assert_eq!(
            path,
            PathBuf::from("/var/git/repo.git/komori/github.com/getkoi/koi/51.json")
        );
        assert_eq!(
            lock_path(&path),
            PathBuf::from("/var/git/repo.git/komori/github.com/getkoi/koi/51.lock")
        );
    }

    #[test]
    fn save_load_roundtrip_preserves_null_oids() {
        let dir = tempfile::tempdir().unwrap();
        let path = watch_path(dir.path(), "github.com", "getkoi", "koi", 51);
        let watch = sample_watch();
        save(&path, &watch).unwrap();
        assert!(path.is_file());
        let loaded = load(&path).unwrap();
        assert_eq!(loaded, watch);
        assert_eq!(loaded.host, "github.com");
        let a = &loaded.threads["PRRT_a"];
        assert_eq!(a.baseline_oid, None);
        assert_eq!(a.produced_commit, None);
        assert_eq!(a.reply_id, None);
        assert_eq!(a.attempt, 2);
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"baseline_oid\": null"));
        assert!(text.contains("\"state\": \"working\""));
    }

    #[test]
    fn lock_conflict_then_acquire_after_release() {
        let dir = tempfile::tempdir().unwrap();
        let path = watch_path(dir.path(), "github.com", "getkoi", "koi", 51);
        let first = acquire(&path).unwrap();
        let err = acquire(&path).unwrap_err();
        assert!(err.downcast_ref::<LockHeld>().is_some(), "{err}");
        drop(first);
        let second = acquire(&path).unwrap();
        drop(second);
    }

    #[test]
    fn git_init_common_dir_resolver() {
        let dir = tempfile::tempdir().unwrap();
        let out = std::process::Command::new("git")
            .args(["-c", "init.defaultBranch=main", "init"])
            .current_dir(dir.path())
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git init: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let common = git_common_dir(dir.path()).unwrap();
        assert!(common.is_absolute(), "{}", common.display());
        let expected = dir.path().join(".git");
        assert_eq!(
            common.canonicalize().unwrap(),
            expected.canonicalize().unwrap()
        );
    }

    fn rec(state: ThreadState, comment_id: &str, updated_at: &str) -> ThreadRecord {
        ThreadRecord {
            state,
            seen_comment_id: comment_id.into(),
            seen_updated_at: updated_at.into(),
            baseline_oid: None,
            attempt: 1,
            produced_commit: None,
            reply_id: None,
            reply_draft: None,
            reason: None,
            last_host_step: None,
        }
    }

    #[test]
    fn retry_parked_flips_parked_only_and_keeps_seen_version() {
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", 51);
        watch
            .threads
            .insert("p1".into(), rec(ThreadState::Parked, "c1", "t1"));
        watch
            .threads
            .insert("p2".into(), rec(ThreadState::Parked, "c2", "t2"));
        watch
            .threads
            .insert("p3".into(), rec(ThreadState::Parked, "c3", "t3"));
        watch
            .threads
            .insert("h1".into(), rec(ThreadState::Halted, "c4", "t4"));
        watch
            .threads
            .insert("r1".into(), rec(ThreadState::Replied, "c5", "t5"));
        watch
            .threads
            .insert("w1".into(), rec(ThreadState::Working, "c6", "t6"));
        assert_eq!(retry_parked(&mut watch), 3);
        assert_eq!(watch.threads["p1"].state, ThreadState::Unseen);
        assert_eq!(watch.threads["p1"].seen_comment_id, "c1");
        assert_eq!(watch.threads["p1"].seen_updated_at, "t1");
        assert_eq!(watch.threads["p2"].state, ThreadState::Unseen);
        assert_eq!(watch.threads["p3"].state, ThreadState::Unseen);
        assert_eq!(watch.threads["h1"].state, ThreadState::Halted);
        assert_eq!(watch.threads["r1"].state, ThreadState::Replied);
        assert_eq!(watch.threads["w1"].state, ThreadState::Working);
        assert_eq!(retry_parked(&mut watch), 0);
    }

    #[test]
    fn retry_parked_leaves_reason_until_next_dispatch() {
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", 51);
        let mut parked = rec(ThreadState::Parked, "c1", "t1");
        parked.reason = Some("no commit".into());
        parked.last_host_step = Some("verify".into());
        watch.threads.insert("p1".into(), parked);
        assert_eq!(retry_parked(&mut watch), 1);
        assert_eq!(watch.threads["p1"].state, ThreadState::Unseen);
        assert_eq!(watch.threads["p1"].reason.as_deref(), Some("no commit"));
        assert_eq!(
            watch.threads["p1"].last_host_step.as_deref(),
            Some("verify")
        );
    }

    #[test]
    fn load_old_watch_json_without_reason_or_last_host_step() {
        let json = r#"{
            "host": "github.com",
            "owner": "getkoi",
            "repo": "koi",
            "pr": 51,
            "threads": {
                "PRRT_a": {
                    "state": "parked",
                    "seen_comment_id": "PRRC_a",
                    "seen_updated_at": "2026-08-01T00:00:00Z",
                    "baseline_oid": null,
                    "attempt": 1,
                    "produced_commit": null,
                    "reply_id": null
                }
            }
        }"#;
        let watch: WatchFile = serde_json::from_str(json).unwrap();
        let rec = &watch.threads["PRRT_a"];
        assert_eq!(rec.state, ThreadState::Parked);
        assert_eq!(rec.reason, None);
        assert_eq!(rec.last_host_step, None);
        assert_eq!(rec.reply_draft, None);
    }

    #[test]
    fn parked_reason_roundtrips_and_omits_null_fields() {
        let dir = tempfile::tempdir().unwrap();
        let path = watch_path(dir.path(), "github.com", "getkoi", "koi", 51);
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", 51);
        let mut parked = rec(ThreadState::Parked, "c1", "t1");
        parked.reason = Some("red check".into());
        parked.last_host_step = Some("check".into());
        watch.threads.insert("p1".into(), parked);
        save(&path, &watch).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"reason\": \"red check\""), "{text}");
        assert!(text.contains("\"last_host_step\": \"check\""), "{text}");
        let loaded = load(&path).unwrap();
        assert_eq!(loaded.threads["p1"].reason.as_deref(), Some("red check"));
        assert_eq!(
            loaded.threads["p1"].last_host_step.as_deref(),
            Some("check")
        );
    }

    #[test]
    fn reply_draft_roundtrips_and_old_json_defaults_to_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = watch_path(dir.path(), "github.com", "getkoi", "koi", 51);
        let mut watch = WatchFile::new("github.com", "getkoi", "koi", 51);
        let mut working = rec(ThreadState::Working, "c1", "t1");
        working.reply_draft = Some("draft body".into());
        watch.threads.insert("w1".into(), working);
        save(&path, &watch).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"reply_draft\": \"draft body\""), "{text}");
        let loaded = load(&path).unwrap();
        assert_eq!(
            loaded.threads["w1"].reply_draft.as_deref(),
            Some("draft body")
        );
    }
}
