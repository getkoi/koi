use anyhow::Result;
use async_trait::async_trait;
use koi_board::{
    board::{self, Board},
    domain::PhaseStatus,
    operations,
    visibility::{
        self, commands,
        jira::Jira,
        mcp::ToolClient,
        publish::{self, Adapter, Binding, Receipts},
        Profile, RemoteError,
    },
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

fn fixture() -> (Board, Profile) {
    let board = board::from_markdown("### [todo] P0 - First\nScope\n").unwrap();
    let p=serde_json::from_value(json!({"schema_version":1,"cloud_id":"site","board_id":42,"project_key":"APP","credential_id":"test","parent_type":"Task","child_type":"Subtask","reviewed":true,"efforts":[board.active_effort],"states":{"todo":{"target":"1"},"active":{"target":"2","from":["1"]},"done":{"target":"3","from":["2"]}}})).unwrap();
    (board, p)
}
#[derive(Default)]
struct Memory {
    remote: BTreeMap<String, Binding>,
    created: Vec<(String, Option<String>)>,
    events: BTreeMap<String, (String, String)>,
    configured: Vec<String>,
    lose_response: bool,
    offline: bool,
}
#[async_trait]
impl Adapter for Memory {
    fn configure(&mut self, effort: &str) -> Result<()> {
        self.configured.push(effort.into());
        Ok(())
    }
    async fn ensure(
        &mut self,
        identity: &str,
        _title: &str,
        _description: &str,
        parent: Option<&Binding>,
        allow: bool,
    ) -> Result<Binding> {
        if let Some(binding) = self.remote.get(identity) {
            return Ok(binding.clone());
        }
        if !allow {
            return Err(RemoteError::new("uncertain", true).into());
        }
        let binding = Binding {
            key: format!("APP-{}", self.remote.len() + 1),
            ..Default::default()
        };
        self.remote.insert(identity.into(), binding.clone());
        self.created
            .push((identity.into(), parent.map(|p| p.key.clone())));
        if self.lose_response {
            self.lose_response = false;
            return Err(RemoteError::new("lost response", true).into());
        }
        Ok(binding)
    }
    async fn progress(
        &mut self,
        binding: &Binding,
        state: &str,
        _message: &str,
        marker: &str,
    ) -> Result<String> {
        if self.offline {
            return Err(RemoteError::new("offline", true).into());
        }
        self.events
            .insert(marker.into(), (binding.key.clone(), state.into()));
        Ok("delivered".into())
    }
}
#[tokio::test]
async fn lost_creation_response_is_reconciled_without_duplicate_issues() {
    let dir = tempfile::tempdir().unwrap();
    let (b, p) = fixture();
    let mut adapter = Memory {
        lose_response: true,
        ..Default::default()
    };
    assert!(publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .is_err());
    assert_eq!(Receipts::read(dir.path()).unwrap().creation.len(), 1);
    publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .unwrap();
    publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .unwrap();
    assert_eq!(adapter.created.len(), 2);
    assert_eq!(adapter.created[0].1, None);
    assert_eq!(adapter.created[1].1.as_deref(), Some("APP-1"));
}
#[tokio::test]
async fn provisional_done_never_publishes_completion_and_new_scope_invalidates_proof() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, p) = fixture();
    b.active_mut().unwrap().cards[0].status = PhaseStatus::Done;
    let mut adapter = Memory::default();
    publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .unwrap();
    assert!(!adapter.events.values().any(|e| e.1 == "done"));
    visibility::record_proof(dir.path(), &b, "P0", "abc").unwrap();
    publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .unwrap();
    assert_eq!(adapter.events.values().filter(|e| e.1 == "done").count(), 2);
    b.active_mut().unwrap().cards[0].description = "New, unverified scope".into();
    assert!(
        visibility::proof_for(dir.path(), &b.project_id, &b.active().unwrap().cards[0])
            .unwrap()
            .is_none()
    );
}
#[tokio::test]
async fn new_cards_publish_automatically_and_offline_operations_remain_pending() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, p) = fixture();
    let mut adapter = Memory::default();
    publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .unwrap();
    operations::apply(
        &mut b,
        &json!({"cards":[{"phase_id":"P1","title":"Discovered","description":"New scope"}]}),
    )
    .unwrap();
    adapter.offline = true;
    let state = publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .unwrap();
    assert_eq!(adapter.created.len(), 3);
    assert!(state.operations.values().any(|op| op.status == "pending"));
}
#[tokio::test]
async fn withdrawn_cards_post_comments_without_deleting_remote_work() {
    let dir = tempfile::tempdir().unwrap();
    let (mut b, p) = fixture();
    let mut adapter = Memory::default();
    publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .unwrap();
    operations::apply(
        &mut b,
        &json!({"remove":[{"phase_id":"P0","reason":"Merged into another card"}]}),
    )
    .unwrap();
    publish::sync(dir.path(), &mut adapter, &p, &b)
        .await
        .unwrap();
    assert_eq!(adapter.remote.len(), 2);
    assert!(adapter.events.values().any(|event| event.1 == "withdrawn"));
}
#[test]
fn effort_overrides_start_from_original_profile() {
    let (_, mut p) = fixture();
    p.effort_settings
        .insert("first".into(), json!({"child_type":"Bug"}));
    let first = p.for_effort("first").unwrap();
    let second = p.for_effort("second").unwrap();
    assert_eq!(first.child_type, "Bug");
    assert_eq!(second.child_type, "Subtask");
}
#[test]
fn uncertain_creation_requires_explicit_resolution() {
    let mut receipts = Receipts::default();
    receipts
        .creation
        .insert("card".into(), json!({"status":"inflight"}));
    assert!(commands::resolve(&mut receipts, "card", None, false, "marker", true).is_err());
    commands::resolve(&mut receipts, "card", Some("APP-42"), false, "marker", true).unwrap();
    assert!(receipts.creation.is_empty());
    assert_eq!(receipts.bindings["card"].key, "APP-42");
}
#[test]
fn existing_python_receipts_with_fractional_retry_times_are_readable() {
    let receipt:Receipts=serde_json::from_value(json!({"bindings":{},"operations":{"old":{"status":"pending","retry_at":1.5}},"creation":{}})).unwrap();
    assert_eq!(receipt.operations["old"].retry_at, 1.5);
}
#[derive(Default)]
struct Client {
    calls: Vec<(String, Value)>,
    repeat_cursor: bool,
}

#[derive(Default)]
struct LiveSchemaClient {
    compact_transitions: bool,
    duplicate_status_name: bool,
    transitioned: bool,
}
#[async_trait]
impl ToolClient for LiveSchemaClient {
    async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        assert_eq!(args["cloudId"], "site");
        Ok(match name {
            "searchJiraIssuesUsingJql" => json!({"issues":[]}),
            "createJiraIssue" => {
                assert_eq!(args["issueType"], "Task");
                assert!(args.get("issueTypeName").is_none());
                assert!(args["additional_fields"]["labels"].as_array().unwrap()[0]
                    .as_str()
                    .unwrap()
                    .starts_with("koi-"));
                json!({"key":"APP-1"})
            }
            "getJiraIssue" => {
                assert_eq!(args["view"], "full");
                assert_eq!(args["fields"], json!(["status"]));
                json!({"data":{"fields":{"status":{"id":if self.transitioned { "2" } else { "1" }}}}})
            }
            "listJiraIssueTransitions" if self.compact_transitions => {
                json!({"data":{"transitions":[{"id":"11","isAvailable":true,"to":{"name":"In Progress"}}]}})
            }
            "listJiraIssueTransitions" => json!({"transitions":[{"id":"11","to":{"id":"2"}}]}),
            "listJiraStatuses" => {
                assert_eq!(args["mode"], "project");
                assert_eq!(args["projectKey"], "APP");
                assert_eq!(args["issueType"], "Task");
                let mut statuses = vec![json!({"id":"2","name":"In Progress"})];
                if self.duplicate_status_name {
                    statuses.push(json!({"id":"9","name":"In Progress"}));
                }
                json!({"data":[{"id":"2","name":"Task","statuses":statuses}]})
            }
            "transitionJiraIssue" => {
                assert_eq!(args["transitionId"], "11");
                assert!(args.get("transition").is_none());
                self.transitioned = true;
                json!({"ok":true})
            }
            "listJiraIssueComments" => {
                assert_eq!(args["view"], "full");
                assert_eq!(args["maxResults"], 20);
                json!({"comments":[{"body":"Existing publication event-marker"}],"startAt":0,"total":1})
            }
            _ => panic!("unexpected tool or duplicate comment: {name}"),
        })
    }
}

#[tokio::test]
async fn jira_creation_and_transitions_match_live_schemas_and_read_full_comment_markers() {
    for compact_transitions in [false, true] {
        let (_, profile) = fixture();
        let mut jira = Jira::new(
            LiveSchemaClient {
                compact_transitions,
                ..Default::default()
            },
            profile,
        );
        let binding = jira
            .ensure("local-card", "Scope", "Description", None, true)
            .await
            .unwrap();
        assert_eq!(binding.key, "APP-1");
        assert_eq!(
            jira.progress(&binding, "active", "Started", "event-marker")
                .await
                .unwrap(),
            "delivered"
        );
        assert!(jira.client.transitioned);
    }
}

#[tokio::test]
async fn name_only_transitions_cannot_select_an_ambiguous_status() {
    let (_, profile) = fixture();
    let mut jira = Jira::new(
        LiveSchemaClient {
            compact_transitions: true,
            duplicate_status_name: true,
            ..Default::default()
        },
        profile,
    );
    let binding = Binding {
        key: "APP-1".into(),
        kind: "parent".into(),
        ..Default::default()
    };
    assert_eq!(
        jira.progress(&binding, "active", "Started", "event-marker")
            .await
            .unwrap(),
        "review"
    );
    assert!(!jira.client.transitioned);
}
#[async_trait]
impl ToolClient for Client {
    async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        self.calls.push((name.into(), args.clone()));
        Ok(match name {
            "searchJiraIssuesUsingJql" => {
                if args.get("nextPageToken").is_none() || self.repeat_cursor {
                    json!({"issues":[],"nextPageToken":"second"})
                } else {
                    json!({"issues":[],"isLast":true})
                }
            }
            "getJiraIssue" => json!({"fields":{"status":{"id":"human-edited"}}}),
            "listJiraIssueComments" => json!({"comments":[],"startAt":0,"total":0}),
            "addOrEditJiraIssueComment" => json!({"id":"comment"}),
            _ => panic!("unexpected write/tool: {name}"),
        })
    }
}
#[tokio::test]
async fn human_workflow_edits_receive_comments_without_forced_transition() {
    let (_, p) = fixture();
    let mut jira = Jira::new(Client::default(), p);
    let result = jira
        .progress(
            &Binding {
                key: "APP-1".into(),
                kind: "child".into(),
                ..Default::default()
            },
            "done",
            "Completed",
            "marker",
        )
        .await
        .unwrap();
    assert_eq!(result, "review");
    assert!(jira
        .client
        .calls
        .iter()
        .any(|(name, _)| name == "addOrEditJiraIssueComment"));
    assert!(!jira
        .client
        .calls
        .iter()
        .any(|(name, _)| name == "transitionJiraIssue"));
}
#[tokio::test]
async fn cursor_pagination_reads_all_pages_and_rejects_loops() {
    let (_, p) = fixture();
    let mut jira = Jira::new(Client::default(), p);
    let pages = jira
        .pages("searchJiraIssuesUsingJql", json!({"jql":"labels = koi"}))
        .await
        .unwrap();
    assert_eq!(pages.as_array().unwrap().len(), 2);
    assert_eq!(jira.client.calls[1].1["nextPageToken"], "second");
    jira.client.repeat_cursor = true;
    assert!(jira
        .pages("searchJiraIssuesUsingJql", json!({}))
        .await
        .is_err());
}

#[tokio::test]
async fn proposals_never_publish_until_accepted_and_empty_efforts_publish_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path().join("run");
    let (b, p) = fixture();
    board::atomic_write(&board::path(&wf), &serde_json::to_vec(&b).unwrap()).unwrap();
    let draft = serde_json::from_value(json!({"cards":[{"existing":"P0"},{"label":"draft-only","title":"New accepted later","description":"Candidate scope"}]})).unwrap();
    let (pending, saved) = koi_board::proposal::propose(&wf, b.revision, draft).unwrap();
    let mut adapter = Memory::default();
    publish::sync(dir.path(), &mut adapter, &p, &pending)
        .await
        .unwrap();
    assert_eq!(adapter.created.len(), 2);
    assert!(adapter.remote.keys().all(|key| !key.contains("draft-only")));
    let accepted = koi_board::proposal::accept(&wf, pending.revision, &saved.id).unwrap();
    publish::sync(dir.path(), &mut adapter, &p, &accepted)
        .await
        .unwrap();
    assert_eq!(adapter.created.len(), 3);

    let empty = tempfile::tempdir().unwrap();
    let b = operations::init(&empty.path().join("run"), "Unaccepted effort").unwrap();
    let mut profile = p;
    profile.efforts = vec![b.active_effort.clone().unwrap()];
    let mut adapter = Memory::default();
    publish::sync(empty.path(), &mut adapter, &profile, &b)
        .await
        .unwrap();
    assert!(adapter.created.is_empty());
}
