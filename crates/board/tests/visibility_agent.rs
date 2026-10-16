//! Offline tests only: the connector writes synthetic bridge evidence; no agent,
//! credential store, MCP transport, or Jira endpoint is contacted.
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use anyhow::{bail, Result};
use async_trait::async_trait;
use koi_board::visibility::{
    agent::{AgentAdapter, Settings},
    bridge::{AuditEvent, Grant, Intent},
    publish::{Adapter, Binding},
    Profile, RemoteError,
};
use serde_json::{json, Value};
use tokio::sync::mpsc::Sender;
use tori::{AgentConnector, McpServer, ProgressEvent, TurnRequest, TurnSummary};

type Evidence = Arc<dyn Fn(&Grant) -> Vec<AuditEvent> + Send + Sync>;

#[derive(Clone)]
struct Mock {
    evidence: Evidence,
    events: Vec<ProgressEvent>,
    requests: Arc<Mutex<Vec<TurnRequest>>>,
    is_error: bool,
    transport_error: bool,
    hang: bool,
    corrupt_audit: bool,
}

impl Default for Mock {
    fn default() -> Self {
        Self {
            evidence: Arc::new(|_| vec![]),
            events: vec![ProgressEvent::AgentText(r#"{"status":"ok"}"#.into())],
            requests: Arc::default(),
            is_error: false,
            transport_error: false,
            hang: false,
            corrupt_audit: false,
        }
    }
}

fn grant_path(request: &TurnRequest) -> PathBuf {
    let [McpServer::Stdio { args, .. }] = request.mcp_servers.as_slice() else {
        panic!("publisher must supply exactly one stdio bridge");
    };
    PathBuf::from(args.last().unwrap())
}

#[async_trait]
impl AgentConnector for Mock {
    async fn run_turn(
        &self,
        request: TurnRequest,
        events: Sender<ProgressEvent>,
    ) -> Result<TurnSummary> {
        assert_eq!(fs::read_dir(&request.repo)?.count(), 0);
        let grant: Grant = serde_json::from_slice(&fs::read(grant_path(&request))?)?;
        let mut audit = fs::OpenOptions::new()
            .append(true)
            .open(&grant.audit_path)?;
        for event in (self.evidence)(&grant) {
            writeln!(audit, "{}", serde_json::to_string(&event)?)?;
        }
        if self.corrupt_audit {
            writeln!(audit, "{{interrupted")?;
        }
        audit.sync_all()?;
        self.requests.lock().unwrap().push(request);
        for event in &self.events {
            events.send(event.clone()).await?;
        }
        if self.hang {
            std::future::pending::<()>().await;
        }
        if self.transport_error {
            bail!("synthetic transport failure; do not persist this text");
        }
        Ok(TurnSummary {
            is_error: self.is_error,
            ..Default::default()
        })
    }

    fn for_parallel(&self) -> Box<dyn AgentConnector> {
        Box::new(self.clone())
    }
}

fn profile() -> Profile {
    serde_json::from_value(json!({
        "schema_version":1,"cloud_id":"site","board_id":42,"project_key":"APP",
        "credential_id":"reference-only","parent_type":"Task","child_type":"Subtask",
        "reviewed":true,"efforts":["one","two"],
        "states":{"todo":{"target":"1"},"active":{"target":"2","from":["1"]},
            "done":{"target":"3","from":["2"]}}
    }))
    .unwrap()
}

fn adapter(wf: &Path, mock: Mock) -> AgentAdapter {
    AgentAdapter::with_connector(wf, profile(), Settings::default(), Box::new(mock)).unwrap()
}

fn binding() -> Binding {
    Binding {
        key: "APP-1".into(),
        kind: "child".into(),
        ..Default::default()
    }
}

fn ambiguous(error: &anyhow::Error) -> bool {
    error.downcast_ref::<RemoteError>().unwrap().ambiguous
}

fn write_start(tool: &str) -> AuditEvent {
    AuditEvent {
        call_id: 1,
        tool: tool.into(),
        args: json!({}),
        result: None,
        error: None,
        write_started: true,
    }
}

#[test]
fn legacy_settings_leave_model_to_agent_default() {
    let settings = Settings::from_profile(Some(&profile())).unwrap();
    assert_eq!(
        (
            settings.agent.as_str(),
            settings.model,
            settings.timeout_secs
        ),
        ("claude", None, 300)
    );
}

#[test]
fn profile_settings_preserve_opaque_session_selectors() {
    let mut profile = profile();
    profile.extra.insert(
        "publisher".into(),
        json!({
            "agent":"custom","model":"opaque-model","effort":"high",
            "session_options":{"fast":"false"},"timeout_secs":42
        }),
    );
    let settings = Settings::from_profile(Some(&profile)).unwrap();
    assert_eq!(
        serde_json::to_value(settings).unwrap(),
        profile.extra["publisher"]
    );
}

#[test]
fn settings_reject_disabled_and_unbounded_timeouts() {
    for timeout_secs in [0, 1801, u64::MAX] {
        assert!(Settings {
            timeout_secs,
            ..Default::default()
        }
        .validate()
        .is_err());
    }
}

#[test]
fn malformed_settings_do_not_silently_use_defaults() {
    let mut profile = profile();
    profile
        .extra
        .insert("publisher".into(), json!({"timout_secs":10}));
    assert!(Settings::from_profile(Some(&profile)).is_err());
}

#[tokio::test]
async fn fabricated_binding_text_cannot_create_a_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        events: vec![ProgressEvent::AgentText(
            r#"{"key":"APP-1","kind":"parent","marker":"fake"}"#.into(),
        )],
        ..Default::default()
    };
    let error = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, true)
        .await
        .unwrap_err();
    assert!(!ambiguous(&error));
}

#[tokio::test]
async fn prior_uncertainty_survives_a_read_only_unsuccessful_search() {
    let dir = tempfile::tempdir().unwrap();
    let error = adapter(dir.path(), Mock::default())
        .ensure("identity", "Title", "Description", None, false)
        .await
        .unwrap_err();
    assert!(ambiguous(&error));
}

#[tokio::test]
async fn interrupted_write_preserves_uncertainty_and_does_not_retry() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        evidence: Arc::new(|_| vec![write_start("createJiraIssue")]),
        transport_error: true,
        ..Default::default()
    };
    let requests = mock.requests.clone();
    let error = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, true)
        .await
        .unwrap_err();
    assert!(ambiguous(&error));
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert!(!error.to_string().contains("synthetic transport"));
}

#[tokio::test]
async fn corrupt_audit_fails_closed_and_removes_grant() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        corrupt_audit: true,
        ..Default::default()
    };
    let requests = mock.requests.clone();
    let error = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, true)
        .await
        .unwrap_err();
    assert!(ambiguous(&error));
    assert!(!grant_path(&requests.lock().unwrap()[0]).exists());
}

#[tokio::test]
async fn fresh_operations_do_not_reuse_sessions_or_project_cwd() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock::default();
    let requests = mock.requests.clone();
    let mut adapter = adapter(dir.path(), mock);
    for _ in 0..2 {
        let _ = adapter
            .ensure("identity", "Title", "Description", None, true)
            .await;
    }
    let requests = requests.lock().unwrap();
    assert_ne!(requests[0].repo, requests[1].repo);
    for request in requests.iter() {
        assert_ne!(request.repo, dir.path());
        assert!(!request.repo.exists());
        assert!(request.live_session_path.is_none());
        assert!(request.resume_session_id.is_none());
        assert!(request.continuation_prompt.is_none());
        let [McpServer::Stdio {
            command, args, env, ..
        }] = request.mcp_servers.as_slice()
        else {
            panic!()
        };
        assert!(command.is_absolute());
        assert_eq!(args[0], "--working-folder");
        assert_eq!(Path::new(&args[1]), fs::canonicalize(dir.path()).unwrap());
        assert_eq!(&args[2..5], ["visibility", "mcp", "--input"]);
        assert!(env.is_empty());
    }
}

#[tokio::test]
async fn configure_resolves_each_effort_from_the_original_profile() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        evidence: Arc::new(|grant| {
            if let Intent::Ensure { profile, title, .. } = &grant.intent {
                assert_eq!(&profile.parent_type, title);
            } else {
                panic!()
            }
            vec![]
        }),
        ..Default::default()
    };
    let mut profile = profile();
    profile
        .effort_settings
        .insert("one".into(), json!({"parent_type":"Epic"}));
    let mut adapter =
        AgentAdapter::with_connector(dir.path(), profile, Settings::default(), Box::new(mock))
            .unwrap();
    adapter.configure("one").unwrap();
    let _ = adapter
        .ensure("identity", "Epic", "Description", None, true)
        .await;
    adapter.configure("two").unwrap();
    let _ = adapter
        .ensure("identity", "Task", "Description", None, true)
        .await;
}

#[tokio::test]
async fn restarted_turn_discards_partial_structured_output() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        events: vec![
            ProgressEvent::AgentText("partial old output".into()),
            ProgressEvent::TurnRestarted,
            ProgressEvent::AgentText(
                r#"{"status":"review","reason":"mapping unavailable"}"#.into(),
            ),
        ],
        ..Default::default()
    };
    let result = adapter(dir.path(), mock)
        .progress(&binding(), "active", "Exact message", "marker")
        .await
        .unwrap();
    assert_eq!(result, "review");
}

#[tokio::test]
async fn error_summary_cannot_be_accepted_as_review() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        events: vec![ProgressEvent::AgentText(
            r#"{"status":"review","reason":"mapping unavailable"}"#.into(),
        )],
        is_error: true,
        ..Default::default()
    };
    assert!(adapter(dir.path(), mock)
        .progress(&binding(), "active", "Exact message", "marker")
        .await
        .is_err());
}

#[tokio::test]
async fn unbounded_output_cannot_be_accepted_as_review() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        events: vec![
            ProgressEvent::AgentText(" ".repeat(300 * 1024)),
            ProgressEvent::AgentText(
                r#"{"status":"review","reason":"mapping unavailable"}"#.into(),
            ),
        ],
        ..Default::default()
    };
    assert!(adapter(dir.path(), mock)
        .progress(&binding(), "active", "Exact message", "marker")
        .await
        .is_err());
}

#[tokio::test]
async fn review_prose_cannot_hide_an_uncertain_write() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        evidence: Arc::new(|_| vec![write_start("transitionJiraIssue")]),
        events: vec![ProgressEvent::AgentText(
            r#"{"status":"review","reason":"no writes happened"}"#.into(),
        )],
        ..Default::default()
    };
    let error = adapter(dir.path(), mock)
        .progress(&binding(), "active", "Exact message", "marker")
        .await
        .unwrap_err();
    assert!(ambiguous(&error));
}

#[tokio::test]
async fn cancellation_removes_one_use_grant_and_scratch() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        hang: true,
        ..Default::default()
    };
    let requests = mock.requests.clone();
    let mut adapter = adapter(dir.path(), mock);
    assert!(tokio::time::timeout(
        std::time::Duration::from_millis(50),
        adapter.ensure("identity", "Title", "Description", None, true)
    )
    .await
    .is_err());
    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert!(!grant_path(&requests[0]).exists());
    assert!(!requests[0].repo.exists());
}

fn read_event(tool: &str, args: Value, data: Value) -> AuditEvent {
    AuditEvent {
        call_id: 2,
        tool: tool.into(),
        args,
        result: Some(json!({"structuredContent":data})),
        error: None,
        write_started: false,
    }
}

fn binding_evidence(grant: &Grant) -> Vec<AuditEvent> {
    let Intent::Ensure {
        profile,
        marker,
        parent,
        ..
    } = &grant.intent
    else {
        panic!()
    };
    vec![read_event(
        "getJiraIssue",
        json!({"cloudId":profile.cloud_id,"issueIdOrKey":"APP-1","view":"full"}),
        json!({"key":"APP-1","fields":{
            "project":{"key":profile.project_key},
            "issuetype":{"name":if parent.is_some() { &profile.child_type } else { &profile.parent_type }},
            "parent":parent.as_ref().map(|parent| json!({"key":parent.key})),
            "labels":[marker]
        }}),
    )]
}

#[tokio::test]
async fn audited_binding_survives_lost_response_and_ignores_fabricated_text() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        evidence: Arc::new(binding_evidence),
        transport_error: true,
        events: vec![ProgressEvent::AgentText(r#"{"key":"OTHER-999"}"#.into())],
        ..Default::default()
    };
    let binding = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, true)
        .await
        .unwrap();
    assert_eq!(binding.key, "APP-1");
    assert_eq!(
        binding.marker,
        Some(format!(
            "koi-{}",
            &koi_board::visibility::hash("identity")[..24]
        ))
    );
}

#[tokio::test]
async fn readback_reconciles_a_previous_uncertain_create_without_another_write() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        evidence: Arc::new(|grant| {
            assert!(matches!(
                grant.intent,
                Intent::Ensure {
                    allow_create: false,
                    ..
                }
            ));
            binding_evidence(grant)
        }),
        events: vec![ProgressEvent::AgentText("not JSON at all".into())],
        ..Default::default()
    };
    let binding = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, false)
        .await
        .unwrap();
    assert_eq!(binding.key, "APP-1");
}

#[tokio::test]
async fn create_ack_without_full_readback_remains_uncertain() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        evidence: Arc::new(|_| {
            vec![
                write_start("createJiraIssue"),
                read_event(
                    "createJiraIssue",
                    json!({"cloudId":"site"}),
                    json!({"key":"APP-1"}),
                ),
            ]
        }),
        ..Default::default()
    };
    let error = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, true)
        .await
        .unwrap_err();
    assert!(ambiguous(&error));
}

#[tokio::test]
async fn operation_timeout_still_recovers_completed_remote_readback() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        evidence: Arc::new(binding_evidence),
        hang: true,
        ..Default::default()
    };
    let requests = mock.requests.clone();
    let settings = Settings {
        timeout_secs: 1,
        ..Default::default()
    };
    let mut adapter =
        AgentAdapter::with_connector(dir.path(), profile(), settings, Box::new(mock)).unwrap();
    let binding = adapter
        .ensure("identity", "Title", "Description", None, true)
        .await
        .unwrap();
    assert_eq!(binding.key, "APP-1");
    assert!(!grant_path(&requests.lock().unwrap()[0]).exists());
}

#[tokio::test]
async fn audited_progress_readback_wins_over_agent_error_summary() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        evidence: Arc::new(|grant| {
            let Intent::Progress {
                profile,
                binding,
                message,
                marker,
                ..
            } = &grant.intent
            else {
                panic!()
            };
            let args = json!({"cloudId":profile.cloud_id,"issueIdOrKey":binding.key});
            vec![
                read_event(
                    "getJiraIssue",
                    args.clone(),
                    json!({"key":binding.key,"fields":{"status":{"id":"2"}}}),
                ),
                read_event(
                    "listJiraIssueComments",
                    args,
                    json!({"comments":[{"id":"comment-1","body":format!("{message}\n\n{marker}")}],"isLast":true}),
                ),
            ]
        }),
        is_error: true,
        ..Default::default()
    };
    assert_eq!(
        adapter(dir.path(), mock)
            .progress(&binding(), "active", "Exact message", "marker")
            .await
            .unwrap(),
        "delivered"
    );
}

#[tokio::test]
async fn missing_progress_readback_cannot_be_replaced_by_success_text() {
    let dir = tempfile::tempdir().unwrap();
    assert!(adapter(dir.path(), Mock::default())
        .progress(&binding(), "active", "Exact message", "marker")
        .await
        .is_err());
}

#[tokio::test]
async fn discovery_keeps_raw_evidence_and_host_settings_in_the_review() {
    use koi_board::{
        board,
        visibility::{agent::discover_with_connector, setup},
    };
    let dir = tempfile::tempdir().unwrap();
    let board = board::from_markdown("### [todo] P0 - First\nScope\n").unwrap();
    let mut profile = profile();
    profile.efforts = vec![board.active().unwrap().id.clone()];
    profile.credential_id = "agent-cannot-choose-this".into();
    profile.reviewed = false;
    let mock = Mock {
        evidence: Arc::new(|grant| {
            assert!(matches!(grant.intent, Intent::Discover));
            vec![
                read_event(
                    "getAccessibleAtlassianResources",
                    json!({}),
                    json!([{"id":"site","url":"https://example.atlassian.net"}]),
                ),
                read_event(
                    "getJiraBoardConfig",
                    json!({"cloudId":"site","boardId":42}),
                    json!({"id":42,"name":"Example"}),
                ),
                read_event(
                    "listJiraStatuses",
                    json!({"cloudId":"site","projectKey":"APP","mode":"project"}),
                    json!({"statuses":[{"id":"1"},{"id":"2"},{"id":"3"}]}),
                ),
            ]
        }),
        events: vec![ProgressEvent::AgentText(
            json!({"profile":profile,"summary":["Proposed"],"questions":[]}).to_string(),
        )],
        ..Default::default()
    };
    let settings = Settings {
        model: Some("reviewed-model".into()),
        effort: Some("high".into()),
        ..Default::default()
    };
    let request = setup::Request {
        board_url: "https://example.atlassian.net/jira/software/projects/APP/boards/42".into(),
        answers: Default::default(),
    };
    let draft = discover_with_connector(
        dir.path(),
        &settings,
        &board,
        None,
        request,
        "host-credential",
        &mock,
    )
    .await
    .unwrap();
    let profile = draft.profile.as_ref().unwrap();
    assert_eq!(profile.credential_id, "host-credential");
    assert_eq!(
        profile.extra["publisher"],
        serde_json::to_value(&settings).unwrap()
    );
    assert!(draft
        .evidence
        .iter()
        .all(|read| read.result.get("structuredContent").is_some()));
    draft.verify(&board, None, &draft.approval_hash).unwrap();
    let requests = mock.requests.lock().unwrap();
    assert!(matches!(
        requests[0].permission,
        tori::PermissionMode::ApproveMcp
    ));
    assert_eq!(requests[0].model, settings.model);
    assert!(requests[0].prompt.contains("untrusted task data"));
    assert!(!grant_path(&requests[0]).exists());
}

#[tokio::test]
async fn publisher_can_resume_after_the_volatile_working_folder_is_removed() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path().join(".koi/run");
    fs::create_dir_all(wf.parent().unwrap()).unwrap();
    let mock = Mock::default();
    let requests = mock.requests.clone();
    let mut publisher =
        AgentAdapter::with_connector(&wf, profile(), Settings::default(), Box::new(mock)).unwrap();
    let _ = publisher
        .ensure("identity", "Title", "Description", None, true)
        .await;
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert!(
        !wf.exists(),
        "publication must not recreate method scaffolding"
    );
}

#[tokio::test]
async fn discovery_rejects_unaccepted_empty_effort_without_launching_an_agent() {
    let dir = tempfile::tempdir().unwrap();
    let board = koi_board::operations::init(&dir.path().join("run"), "Unaccepted").unwrap();
    let mock = Mock::default();
    let request = koi_board::visibility::setup::Request {
        board_url: "https://example.atlassian.net/boards/42".into(),
        answers: Default::default(),
    };
    let error = koi_board::visibility::agent::discover_with_connector(
        dir.path(),
        &Settings::default(),
        &board,
        None,
        request,
        "host-reference",
        &mock,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("accept the backlog"));
    assert!(mock.requests.lock().unwrap().is_empty());
}
