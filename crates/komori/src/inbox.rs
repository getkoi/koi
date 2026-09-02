//! Parse GraphQL `reviewThreads` and classify them against a watch file.

use crate::persist::WatchFile;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Persistable thread state. Quiet is derived (`is_quiet`), not a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThreadState {
    Unseen,
    Working,
    Replied,
    Parked,
    Halted,
}

/// Latest review-comment version: last `comments.nodes` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentVersion {
    pub id: String,
    pub updated_at: String,
    pub body: String,
    pub author_login: Option<String>,
    /// GraphQL `author.__typename` when present (`User`, `Bot`, …).
    pub author_typename: Option<String>,
}

/// One GraphQL `PullRequestReviewThread`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewThread {
    pub id: String,
    pub is_resolved: bool,
    pub path: Option<String>,
    pub line: Option<i32>,
    /// Last comment in GitHub's array order. `None` when `comments.nodes` is empty.
    pub latest: Option<CommentVersion>,
}

/// An unresolved thread with a comment version, after the state machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassifiedThread {
    pub id: String,
    pub state: ThreadState,
    pub version: CommentVersion,
    pub path: Option<String>,
    pub line: Option<i32>,
}

#[derive(Deserialize)]
struct Envelope {
    data: Option<Data>,
}

#[derive(Deserialize)]
struct Data {
    repository: Option<Repository>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    pull_request: Option<PullRequest>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PullRequest {
    review_threads: Option<Nodes<ReviewThreadNode>>,
}

#[derive(Deserialize)]
struct Nodes<T> {
    nodes: Option<Vec<T>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReviewThreadNode {
    id: String,
    is_resolved: bool,
    path: Option<String>,
    line: Option<i32>,
    comments: Option<Nodes<CommentNode>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CommentNode {
    id: String,
    #[serde(default)]
    updated_at: String,
    #[serde(default)]
    body: String,
    author: Option<Author>,
}

#[derive(Deserialize)]
struct Author {
    login: Option<String>,
    #[serde(default, rename = "__typename")]
    typename: Option<String>,
}

/// Parse `gh api graphql` stdout. Sibling PR `comments` / `issueComments` are ignored.
pub fn parse_review_threads(json: &str) -> Result<Vec<ReviewThread>> {
    let envelope: Envelope =
        serde_json::from_str(json).context("parsing reviewThreads GraphQL JSON")?;
    let nodes = envelope
        .data
        .and_then(|d| d.repository)
        .and_then(|r| r.pull_request)
        .and_then(|p| p.review_threads)
        .and_then(|c| c.nodes)
        .unwrap_or_default();

    Ok(nodes
        .into_iter()
        .map(|node| {
            let latest = node
                .comments
                .and_then(|c| c.nodes)
                .and_then(|comments| comments.into_iter().last())
                .map(|c| {
                    let (author_login, author_typename) = match c.author {
                        Some(a) => (a.login, a.typename),
                        None => (None, None),
                    };
                    CommentVersion {
                        id: c.id,
                        updated_at: c.updated_at,
                        body: c.body,
                        author_login,
                        author_typename,
                    }
                });
            ReviewThread {
                id: node.id,
                is_resolved: node.is_resolved,
                path: node.path,
                line: node.line,
                latest,
            }
        })
        .collect())
}

/// Drop resolved threads and threads with no comment version; apply wake / keep rules.
pub fn classify(threads: &[ReviewThread], watch: &WatchFile) -> Vec<ClassifiedThread> {
    threads
        .iter()
        .filter(|t| !t.is_resolved)
        .filter_map(|t| {
            let version = t.latest.clone()?;
            let state = match watch.threads.get(&t.id) {
                None => ThreadState::Unseen,
                Some(rec) if rec.state == ThreadState::Halted => ThreadState::Halted,
                // Host-posted reply as latest is not a reviewer version (ADR-0002).
                Some(rec) if rec.reply_id.as_deref() == Some(version.id.as_str()) => rec.state,
                Some(rec) => {
                    let same = rec.seen_comment_id == version.id
                        && rec.seen_updated_at == version.updated_at;
                    if same {
                        rec.state
                    } else {
                        ThreadState::Unseen
                    }
                }
            };
            Some(ClassifiedThread {
                id: t.id.clone(),
                state,
                version,
                path: t.path.clone(),
                line: t.line,
            })
        })
        .collect()
}

/// True when no classified thread is `unseen`. Parked may be `> 0`. Not an exit.
pub fn is_quiet(threads: &[ClassifiedThread]) -> bool {
    threads.iter().all(|t| t.state != ThreadState::Unseen)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persist::{ThreadRecord, WatchFile};
    use std::path::Path;

    const UNRESOLVED: &str = "PRRT_unseen_kw";
    const RESOLVED: &str = "PRRT_resolved_kw";
    const EMPTY: &str = "PRRT_empty_kw";
    const LAST_ID: &str = "PRRC_kw2";
    const LAST_AT: &str = "2026-08-01T00:00:00Z";

    fn fixture(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
    }

    fn empty_watch() -> WatchFile {
        WatchFile::new("github.com", "getkoi", "koi", 51)
    }

    fn record(state: ThreadState, comment_id: &str, updated_at: &str) -> ThreadRecord {
        ThreadRecord {
            state,
            seen_comment_id: comment_id.to_string(),
            seen_updated_at: updated_at.to_string(),
            baseline_oid: None,
            attempt: 0,
            produced_commit: None,
            reply_id: None,
            reply_draft: None,
            reason: None,
            last_host_step: None,
        }
    }

    fn watch_with(id: &str, rec: ThreadRecord) -> WatchFile {
        let mut watch = empty_watch();
        watch.threads.insert(id.to_string(), rec);
        watch
    }

    fn classified<'a>(threads: &'a [ClassifiedThread], id: &str) -> &'a ClassifiedThread {
        threads
            .iter()
            .find(|t| t.id == id)
            .unwrap_or_else(|| panic!("missing classified thread {id}"))
    }

    #[test]
    fn unresolved_first_seen_is_unseen() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        let got = classify(&threads, &empty_watch());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].id, UNRESOLVED);
        assert_eq!(got[0].state, ThreadState::Unseen);
        assert_eq!(got[0].version.id, LAST_ID);
        assert_eq!(got[0].version.updated_at, LAST_AT);
        assert!(!is_quiet(&got));
    }

    #[test]
    fn resolved_thread_is_dropped() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        assert!(threads.iter().any(|t| t.id == RESOLVED && t.is_resolved));
        let got = classify(&threads, &empty_watch());
        assert!(got.iter().all(|t| t.id != RESOLVED));
    }

    #[test]
    fn empty_comments_are_omitted() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        assert!(threads.iter().any(|t| t.id == EMPTY && t.latest.is_none()));
        let got = classify(&threads, &empty_watch());
        assert!(got.iter().all(|t| t.id != EMPTY));
    }

    #[test]
    fn latest_comment_is_last_node_not_max_updated_at() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        let t = threads.iter().find(|t| t.id == UNRESOLVED).unwrap();
        let latest = t.latest.as_ref().unwrap();
        assert_eq!(latest.id, LAST_ID);
        assert_eq!(latest.updated_at, LAST_AT);
        assert_ne!(latest.updated_at, "2026-08-02T00:00:00Z");
    }

    #[test]
    fn same_version_stays_replied() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        let watch = watch_with(UNRESOLVED, record(ThreadState::Replied, LAST_ID, LAST_AT));
        let got = classify(&threads, &watch);
        assert_eq!(classified(&got, UNRESOLVED).state, ThreadState::Replied);
        assert!(is_quiet(&got));
    }

    #[test]
    fn wake_on_new_comment_id() {
        let threads = parse_review_threads(&fixture("graphql_new_comment.json")).unwrap();
        let watch = watch_with(UNRESOLVED, record(ThreadState::Replied, LAST_ID, LAST_AT));
        let got = classify(&threads, &watch);
        let t = classified(&got, UNRESOLVED);
        assert_eq!(t.state, ThreadState::Unseen);
        assert_eq!(t.version.id, "PRRC_kw3");
    }

    #[test]
    fn host_reply_as_latest_keeps_replied_and_quiet_when_seen_id_is_previous_reviewer_comment() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        let mut rec = record(ThreadState::Replied, "PRRC_kw1", LAST_AT);
        rec.reply_id = Some(LAST_ID.to_string());
        let watch = watch_with(UNRESOLVED, rec);
        let got = classify(&threads, &watch);
        assert_eq!(classified(&got, UNRESOLVED).state, ThreadState::Replied);
        assert!(is_quiet(&got));
    }

    #[test]
    fn reviewer_follow_up_wakes_replied_when_latest_id_differs_from_reply_id() {
        let threads = parse_review_threads(&fixture("graphql_new_comment.json")).unwrap();
        let mut rec = record(ThreadState::Replied, LAST_ID, LAST_AT);
        rec.reply_id = Some("PRRC_host_reply".to_string());
        let watch = watch_with(UNRESOLVED, rec);
        let got = classify(&threads, &watch);
        let t = classified(&got, UNRESOLVED);
        assert_eq!(t.state, ThreadState::Unseen);
        assert_eq!(t.version.id, "PRRC_kw3");
    }

    #[test]
    fn wake_on_same_id_new_updated_at() {
        let threads = parse_review_threads(&fixture("graphql_edited_comment.json")).unwrap();
        let watch = watch_with(UNRESOLVED, record(ThreadState::Parked, LAST_ID, LAST_AT));
        let got = classify(&threads, &watch);
        let t = classified(&got, UNRESOLVED);
        assert_eq!(t.state, ThreadState::Unseen);
        assert_eq!(t.version.id, LAST_ID);
        assert_eq!(t.version.updated_at, "2026-08-01T12:00:00Z");
    }

    #[test]
    fn parked_same_version_stays_parked_and_quiet() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        let watch = watch_with(UNRESOLVED, record(ThreadState::Parked, LAST_ID, LAST_AT));
        let got = classify(&threads, &watch);
        assert_eq!(classified(&got, UNRESOLVED).state, ThreadState::Parked);
        assert!(is_quiet(&got));
    }

    #[test]
    fn halted_does_not_wake_on_new_comment() {
        let threads = parse_review_threads(&fixture("graphql_new_comment.json")).unwrap();
        let watch = watch_with(UNRESOLVED, record(ThreadState::Halted, LAST_ID, LAST_AT));
        let got = classify(&threads, &watch);
        assert_eq!(classified(&got, UNRESOLVED).state, ThreadState::Halted);
        assert!(is_quiet(&got));
    }

    #[test]
    fn matching_version_keeps_working() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        let watch = watch_with(UNRESOLVED, record(ThreadState::Working, LAST_ID, LAST_AT));
        let got = classify(&threads, &watch);
        assert_eq!(classified(&got, UNRESOLVED).state, ThreadState::Working);
    }

    #[test]
    fn issue_comment_sibling_is_ignored() {
        let threads = parse_review_threads(&fixture("graphql_mixed.json")).unwrap();
        let ids: Vec<&str> = threads.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(ids, [UNRESOLVED, RESOLVED, EMPTY]);
        assert!(!ids.iter().any(|id| id.starts_with("IC_")));
        let json = fixture("graphql_mixed.json");
        assert!(json.contains("IC_conversation"));
        assert!(json.contains("IC_issue"));
    }

    #[test]
    fn outdated_unresolved_thread_is_kept() {
        let json = fixture("graphql_mixed.json");
        assert!(json.contains("\"isOutdated\": true"));
        let threads = parse_review_threads(&json).unwrap();
        let got = classify(&threads, &empty_watch());
        assert!(got.iter().any(|t| t.id == UNRESOLVED));
    }

    #[test]
    fn serde_thread_state_is_snake_case() {
        let json = serde_json::to_string(&ThreadState::Unseen).unwrap();
        assert_eq!(json, "\"unseen\"");
        let back: ThreadState = serde_json::from_str("\"halted\"").unwrap();
        assert_eq!(back, ThreadState::Halted);
    }

    #[test]
    fn author_typename_is_parsed_when_present_and_classify_keeps_bots() {
        let json = r#"{
          "data": {
            "repository": {
              "pullRequest": {
                "reviewThreads": {
                  "nodes": [{
                    "id": "PRRT_bot",
                    "isResolved": false,
                    "path": "x.rs",
                    "line": 1,
                    "comments": {
                      "nodes": [{
                        "id": "PRRC_bot",
                        "updatedAt": "2026-08-01T00:00:00Z",
                        "body": "from a bot",
                        "author": {
                          "__typename": "Bot",
                          "login": "copilot-pull-request-reviewer"
                        }
                      }]
                    }
                  }]
                }
              }
            }
          }
        }"#;
        let threads = parse_review_threads(json).unwrap();
        let latest = threads[0].latest.as_ref().unwrap();
        assert_eq!(
            latest.author_login.as_deref(),
            Some("copilot-pull-request-reviewer")
        );
        assert_eq!(latest.author_typename.as_deref(), Some("Bot"));
        let got = classify(&threads, &empty_watch());
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].state, ThreadState::Unseen);
        assert_eq!(got[0].id, "PRRT_bot");
    }
}
