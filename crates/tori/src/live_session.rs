//! Crash-safe handle for an in-flight ACP session (ADR-0041).
//!
//! Written the moment `session/new` / `session/resume` / `session/load` returns an
//! id, so an abort, drop, or power-off can reattach on the next turn. Cleared only
//! when that turn finishes without error — a completed conversation stays 1:1 with
//! a fresh session.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// How to open the ACP session for this turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReattachKind {
    /// `session/resume` — reconnect without replaying history.
    Resume,
    /// `session/load` — reconnect and replay (only if resume is unavailable).
    Load,
    /// `session/new`.
    New,
}

/// On-disk record of the session that was in flight when the last turn was
/// interrupted. Reattach is keyed on `agent` + `role`; a record written before
/// roles were stored (`role` absent) never matches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveSession {
    pub session_id: String,
    pub agent: String,
    /// Caller role label (`coder`, `judge`, …). `None` in pre-role files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub role: Option<String>,
}

/// Pick the ACP method for this turn from the stored id (if any) and the agent's
/// advertised capabilities. Missing id, missing capability, or a later RPC miss
/// all fall through to [`ReattachKind::New`].
pub fn reattach_kind(want_id: Option<&str>, can_resume: bool, can_load: bool) -> ReattachKind {
    if want_id.is_none() {
        return ReattachKind::New;
    }
    if can_resume {
        ReattachKind::Resume
    } else if can_load {
        ReattachKind::Load
    } else {
        ReattachKind::New
    }
}

/// Read the live-session file. Missing or corrupt ⇒ `None` (open a new session).
pub fn read(path: &Path) -> Option<LiveSession> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Persist `rec` atomically (write to a sibling temp, then rename). On Unix the
/// file is created with mode `0600`: only the owner can read the session id.
pub fn write_atomic(path: &Path, rec: &LiveSession) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("creating {}", parent.display()))?;
    }
    let tmp = path.with_extension("json.tmp");
    let body = serde_json::to_vec(rec)?;
    write_private(&tmp, &body).with_context(|| format!("writing {}", tmp.display()))?;
    std::fs::rename(&tmp, path)
        .with_context(|| format!("renaming {} → {}", tmp.display(), path.display()))?;
    Ok(())
}

/// Write `body` to `path`, owner-only (`0600`) on Unix.
fn write_private(path: &Path, body: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
        opts.mode(0o600);
        // A leftover temp from an older build may carry wider bits.
        if let Ok(meta) = std::fs::metadata(path) {
            if meta.permissions().mode() & 0o077 != 0 {
                std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            }
        }
    }
    let mut f = opts.open(path)?;
    f.write_all(body)
}

/// Remove the live-session file. Missing is fine.
pub fn clear(path: &Path) {
    let _ = std::fs::remove_file(path);
}

/// Drop the handle after a successful turn. Keep it on error so the next
/// attempt can reattach.
pub fn clear_if_finished(path: &Path, is_error: bool) {
    if !is_error {
        clear(path);
    }
}

/// Id to reattach, if the stored agent **and role** match this turn. Another
/// agent, another role (coder vs judge vs plan) or a pre-role record is stale:
/// the file is cleared and the caller opens a new session.
pub fn resume_id_for(path: &Path, agent: &str, role: &str) -> Option<String> {
    match read(path) {
        Some(s) if s.agent == agent && s.role.as_deref() == Some(role) => Some(s.session_id),
        Some(_) => {
            clear(path);
            None
        }
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp(name: &str) -> std::path::PathBuf {
        let n = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("koi-live-session-{name}-{n}.json"))
    }

    #[test]
    fn reattach_kind_new_without_id() {
        assert_eq!(reattach_kind(None, true, true), ReattachKind::New);
    }

    #[test]
    fn reattach_kind_prefers_resume() {
        assert_eq!(reattach_kind(Some("s1"), true, true), ReattachKind::Resume);
    }

    #[test]
    fn reattach_kind_falls_back_to_load() {
        assert_eq!(reattach_kind(Some("s1"), false, true), ReattachKind::Load);
    }

    #[test]
    fn reattach_kind_new_when_agent_cannot_reattach() {
        assert_eq!(reattach_kind(Some("s1"), false, false), ReattachKind::New);
    }

    #[test]
    fn write_read_round_trip() {
        let path = tmp("round");
        let rec = LiveSession {
            session_id: "abc".into(),
            agent: "claude".into(),
            role: Some("coder".into()),
        };
        write_atomic(&path, &rec).unwrap();
        assert_eq!(read(&path).as_ref(), Some(&rec));
        clear(&path);
        assert!(read(&path).is_none());
    }

    #[test]
    fn resume_id_matches_agent() {
        let path = tmp("match");
        write_atomic(
            &path,
            &LiveSession {
                session_id: "s".into(),
                agent: "claude".into(),
                role: Some("coder".into()),
            },
        )
        .unwrap();
        assert_eq!(
            resume_id_for(&path, "claude", "coder").as_deref(),
            Some("s")
        );
        assert!(path.is_file(), "matching agent keeps the file");
        clear(&path);
    }

    #[test]
    fn resume_id_clears_on_agent_mismatch() {
        let path = tmp("mismatch");
        write_atomic(
            &path,
            &LiveSession {
                session_id: "s".into(),
                agent: "claude".into(),
                role: Some("coder".into()),
            },
        )
        .unwrap();
        assert!(resume_id_for(&path, "cursor", "coder").is_none());
        assert!(!path.is_file(), "mismatch must drop the stale handle");
    }

    #[test]
    fn resume_id_clears_on_role_mismatch() {
        let path = tmp("role");
        write_atomic(
            &path,
            &LiveSession {
                session_id: "s".into(),
                agent: "claude".into(),
                role: Some("coder".into()),
            },
        )
        .unwrap();
        assert!(resume_id_for(&path, "claude", "judge").is_none());
        assert!(!path.is_file(), "another role's handle must be dropped");
    }

    #[test]
    fn pre_role_file_reads_but_never_matches() {
        let path = tmp("legacy");
        std::fs::write(&path, r#"{"session_id":"old","agent":"claude"}"#).unwrap();
        let rec = read(&path).expect("old handle still parses");
        assert_eq!(rec.role, None);
        assert!(resume_id_for(&path, "claude", "coder").is_none());
        assert!(!path.is_file(), "an unkeyed handle is stale");
    }

    #[cfg(unix)]
    #[test]
    fn handle_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let path = tmp("mode");
        let rec = LiveSession {
            session_id: "s".into(),
            agent: "claude".into(),
            role: Some("plan".into()),
        };
        write_atomic(&path, &rec).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        // Rewriting over a wider leftover temp still lands at 0600.
        let tmp_path = path.with_extension("json.tmp");
        std::fs::write(&tmp_path, "x").unwrap();
        std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o644)).unwrap();
        write_atomic(&path, &rec).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        clear(&path);
    }

    #[test]
    fn corrupt_file_is_absent() {
        let path = tmp("corrupt");
        std::fs::write(&path, "not-json").unwrap();
        assert!(read(&path).is_none());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn keep_file_when_turn_errors() {
        let path = tmp("keep");
        write_atomic(
            &path,
            &LiveSession {
                session_id: "s".into(),
                agent: "claude".into(),
                role: Some("coder".into()),
            },
        )
        .unwrap();
        clear_if_finished(&path, true);
        assert!(path.is_file(), "error turn must keep the handle");
        clear_if_finished(&path, false);
        assert!(!path.is_file(), "finished turn must drop the handle");
    }
}
