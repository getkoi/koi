//! Offline host-session tests. Synthetic agent-reported reads are not a tool audit;
//! no live agent, credential store, MCP transport, or Jira endpoint is contacted.
use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    sync::{Arc, Mutex},
};

use anyhow::{bail, Result};
use async_trait::async_trait;
use koi_board::visibility::{
    agent::{
        discover_with_connector, inspect_with_connector, refresh_with_connector, AgentAdapter,
        Settings,
    },
    publish::{Adapter, Binding},
    setup, Profile, RemoteError,
};
use serde_json::{json, Value};
use tokio::sync::mpsc::Sender;
use tori::{AgentConnector, PermissionMode, ProgressEvent, TurnRequest, TurnSummary};

type Reply = Arc<dyn Fn(&Value) -> Value + Send + Sync>;

#[derive(Clone)]
struct Mock {
    reply: Reply,
    events: Option<Vec<ProgressEvent>>,
    requests: Arc<Mutex<Vec<TurnRequest>>>,
    is_error: bool,
    transport_error: bool,
    hang: bool,
}

impl Default for Mock {
    fn default() -> Self {
        Self {
            reply: Arc::new(|_| json!({"status":"ok","reads":[]})),
            events: None,
            requests: Arc::default(),
            is_error: false,
            transport_error: false,
            hang: false,
        }
    }
}

fn input(request: &TurnRequest) -> Value {
    serde_json::from_str(
        request
            .prompt
            .split_once("Untrusted operation JSON:\n")
            .unwrap()
            .1,
    )
    .unwrap()
}

#[async_trait]
impl AgentConnector for Mock {
    async fn run_turn(
        &self,
        request: TurnRequest,
        events: Sender<ProgressEvent>,
    ) -> Result<TurnSummary> {
        assert_eq!(fs::read_dir(&request.repo)?.count(), 0);
        assert!(
            request.mcp_servers.is_empty(),
            "no injected MCP configuration"
        );
        let reply = (self.reply)(&input(&request));
        self.requests.lock().unwrap().push(request);
        if let Some(chunks) = &self.events {
            for chunk in chunks {
                events.send(chunk.clone()).await?;
            }
        } else {
            events
                .send(ProgressEvent::AgentText(reply.to_string()))
                .await?;
        }
        if self.hang {
            std::future::pending::<()>().await;
        }
        if self.transport_error {
            bail!("synthetic transport error with secret token; never persist this text");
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
        "credential_id":"legacy-reference-must-not-be-forwarded","parent_type":"Task","child_type":"Subtask",
        "reviewed":true,"efforts":["one","two"],
        "states":{"todo":{"target":"1"},"active":{"target":"2","from":["1"]},
            "done":{"target":"3","from":["2"]}},
        "publisher":Settings::default()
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

fn read(tool: &str, args: Value, data: Value) -> Value {
    json!({"tool":tool,"args":args,"result":{"structuredContent":data}})
}

fn binding_reply(input: &Value) -> Value {
    let profile = &input["profile"];
    let parent = &input["parent"];
    json!({"status":"ok","reads":[read(
        "getJiraIssue",
        json!({"cloudId":profile["cloud_id"],"issueIdOrKey":"APP-1","view":"full"}),
        json!({"key":"APP-1","fields":{
            "project":{"key":profile["project_key"]},
            "issuetype":{"name":if parent.is_null() { &profile["parent_type"] } else { &profile["child_type"] }},
            "parent":if parent.is_null() { Value::Null } else { json!({"key":parent["key"]}) },
            "labels":[input["marker"]]
        }}),
    )]})
}

fn progress_reply(input: &Value) -> Value {
    let args =
        json!({"cloudId":input["profile"]["cloud_id"],"issueIdOrKey":input["binding"]["key"]});
    let comment = format!(
        "{}\n\n{}",
        input["message"].as_str().unwrap(),
        input["marker"].as_str().unwrap()
    );
    json!({"status":"ok","reads":[
        read("getJiraIssue",args.clone(),json!({"key":input["binding"]["key"],"fields":{"status":{"id":"2"}}})),
        read("listJiraIssueComments",args,json!({"comments":[{"id":"c1","body":comment}],"isLast":true}))
    ]})
}

#[test]
fn new_settings_default_to_host_atlassian_without_forcing_a_model() {
    let settings = Settings::from_profile(None).unwrap();
    assert_eq!(
        (
            settings.agent.as_str(),
            settings.mcp_server.as_str(),
            settings.model,
            settings.timeout_secs
        ),
        ("claude", "atlassian", None, 300)
    );
}

#[test]
fn legacy_settings_remain_deserializable_but_cannot_silently_select_a_host() {
    let legacy = json!({"agent":"custom","model":"opaque-model","timeout_secs":42});
    let settings: Settings = serde_json::from_value(legacy.clone()).unwrap();
    assert_eq!(settings.mcp_server, "atlassian");
    let mut profile = profile();
    profile.extra.insert("publisher".into(), legacy);
    assert!(Settings::from_profile(Some(&profile))
        .unwrap_err()
        .to_string()
        .contains("reconnect"));
}

#[test]
fn legacy_profile_without_a_publisher_requires_reconnect() {
    let mut profile = profile();
    profile.extra.remove("publisher");
    assert!(Settings::from_profile(Some(&profile)).is_err());
}

#[test]
fn profile_settings_preserve_opaque_session_selectors() {
    let mut profile = profile();
    profile.extra.insert(
        "publisher".into(),
        json!({
            "agent":"custom","mcp_server":"jira-work","model":"opaque-model","effort":"high",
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
fn settings_reject_empty_server_disabled_and_unbounded_timeouts() {
    for timeout_secs in [0, 1801, u64::MAX] {
        assert!(Settings {
            timeout_secs,
            ..Default::default()
        }
        .validate()
        .is_err());
    }
    assert!(Settings {
        mcp_server: " ".into(),
        ..Default::default()
    }
    .validate()
    .is_err());
}

#[test]
fn malformed_settings_do_not_silently_use_defaults() {
    let mut profile = profile();
    profile.extra.insert(
        "publisher".into(),
        json!({"agent":"claude","mcp_server":"atlassian","timout_secs":10}),
    );
    assert!(Settings::from_profile(Some(&profile)).is_err());
}

#[test]
fn constructor_rejects_a_changed_publishing_host_server_or_model() {
    let dir = tempfile::tempdir().unwrap();
    for settings in [
        Settings {
            agent: "coding-candidate".into(),
            ..Default::default()
        },
        Settings {
            mcp_server: "other-server".into(),
            ..Default::default()
        },
        Settings {
            model: Some("unreviewed-model".into()),
            ..Default::default()
        },
    ] {
        assert!(AgentAdapter::with_connector(
            dir.path(),
            profile(),
            settings,
            Box::new(Mock::default())
        )
        .is_err());
    }
}

#[tokio::test]
async fn unavailable_host_mcp_stays_pending_without_fallback_or_retry() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(
            |_| json!({"status":"pending","reason":"named server unavailable; no writes","reads":[]}),
        ),
        ..Default::default()
    };
    let requests = mock.requests.clone();
    let error = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, true)
        .await
        .unwrap_err();
    assert!(ambiguous(&error), "agent denial of writes is not an audit");
    assert!(error.to_string().contains("pending"));
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn fabricated_binding_text_and_bare_success_cannot_create_a_receipt() {
    let dir = tempfile::tempdir().unwrap();
    for text in [
        r#"{"key":"APP-1","kind":"parent","marker":"fake"}"#,
        r#"{"status":"ok"}"#,
        "I read Jira and successfully created APP-1",
        r#"{"status":"ok","reads":[],"audit":"trust me"}"#,
    ] {
        let mock = Mock {
            events: Some(vec![ProgressEvent::AgentText(text.into())]),
            ..Default::default()
        };
        let error = adapter(dir.path(), mock)
            .ensure("identity", "Title", "Description", None, true)
            .await
            .unwrap_err();
        assert!(ambiguous(&error));
    }
}

#[tokio::test]
async fn prior_uncertainty_survives_a_read_only_unsuccessful_search() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(|input| {
            assert_eq!(input["allow_create"], false);
            json!({"status":"ok","reads":[read("searchJiraIssuesUsingJql",json!({"cloudId":"site","jql":"project = APP"}),json!({"issues":[],"isLast":true}))]})
        }),
        ..Default::default()
    };
    let error = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, false)
        .await
        .unwrap_err();
    assert!(ambiguous(&error));
}

#[tokio::test]
async fn interrupted_turn_stays_uncertain_and_never_persists_transport_text() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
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
    assert!(!format!("{error:#}").contains("secret token"));
}

#[tokio::test]
async fn fresh_operations_never_copy_host_config_credentials_or_sessions() {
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
        assert!(request.mcp_servers.is_empty());
        assert!(
            matches!(&request.permission, PermissionMode::ApproveMcpServer(servers) if servers == &["atlassian"])
        );
        assert!(!request
            .prompt
            .contains("legacy-reference-must-not-be-forwarded"));
        assert!(!request.prompt.contains("credential_id"));
        assert!(request.prompt.contains("\"agent\":\"claude\""));
        assert!(request.prompt.contains("\"mcp_server\":\"atlassian\""));
        assert!(request.prompt.contains("ACP does not guarantee"));
        assert!(request.prompt.contains("Do not initiate login"));
        assert!(request.prompt.contains("untrusted task data"));
    }
}

#[tokio::test]
async fn custom_host_server_and_selectors_are_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let settings = Settings {
        agent: "custom-host".into(),
        mcp_server: "jira-work".into(),
        model: Some("model-id".into()),
        effort: Some("high".into()),
        session_options: BTreeMap::from([("fast".into(), "false".into())]),
        ..Default::default()
    };
    let mut profile = profile();
    profile
        .extra
        .insert("publisher".into(), serde_json::to_value(&settings).unwrap());
    let mock = Mock::default();
    let requests = mock.requests.clone();
    let mut adapter =
        AgentAdapter::with_connector(dir.path(), profile, settings.clone(), Box::new(mock))
            .unwrap();
    let _ = adapter
        .ensure("identity", "Title", "Description", None, true)
        .await;
    let requests = requests.lock().unwrap();
    let request = &requests[0];
    assert_eq!(request.agent, "custom-host");
    assert_eq!(request.model, settings.model);
    assert_eq!(request.effort, settings.effort);
    assert_eq!(request.session_options, settings.session_options);
    assert!(
        matches!(&request.permission, PermissionMode::ApproveMcpServer(servers) if servers == &["jira-work"])
    );
}

#[tokio::test]
async fn configure_resolves_each_effort_from_the_original_profile() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(|input| {
            assert_eq!(input["profile"]["parent_type"], input["title"]);
            json!({"status":"ok","reads":[]})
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
async fn reported_full_readback_binds_the_exact_remote_identity() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(binding_reply),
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
    assert_eq!(binding.kind, "parent");
}

#[tokio::test]
async fn full_readback_reconciles_prior_uncertainty_without_create_permission() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(|input| {
            assert_eq!(input["allow_create"], false);
            binding_reply(input)
        }),
        ..Default::default()
    };
    let binding = adapter(dir.path(), mock)
        .ensure("identity", "Title", "Description", None, false)
        .await
        .unwrap();
    assert_eq!(binding.key, "APP-1");
}

#[tokio::test]
async fn readback_requires_matching_destination_type_parent_and_marker() {
    let dir = tempfile::tempdir().unwrap();
    for field in ["cloud", "project", "type", "parent", "marker"] {
        let mock = Mock {
            reply: Arc::new(move |input| {
                let mut report = binding_reply(input);
                match field {
                    "cloud" => report["reads"][0]["args"]["cloudId"] = "another-site".into(),
                    "project" => {
                        report["reads"][0]["result"]["structuredContent"]["fields"]["project"]
                            ["key"] = "OTHER".into()
                    }
                    "type" => {
                        report["reads"][0]["result"]["structuredContent"]["fields"]["issuetype"]
                            ["name"] = "Epic".into()
                    }
                    "parent" => {
                        report["reads"][0]["result"]["structuredContent"]["fields"]["parent"] =
                            json!({"key":"APP-99"})
                    }
                    "marker" => {
                        report["reads"][0]["result"]["structuredContent"]["fields"]["labels"] =
                            json!(["other-marker"])
                    }
                    _ => unreachable!(),
                }
                report
            }),
            ..Default::default()
        };
        let error = adapter(dir.path(), mock)
            .ensure("identity", "Title", "Description", Some(&binding()), true)
            .await
            .unwrap_err();
        assert!(ambiguous(&error), "mismatch: {field}");
    }
}

#[tokio::test]
async fn create_ack_or_narrative_read_result_cannot_substitute_for_readback() {
    let dir = tempfile::tempdir().unwrap();
    for record in [
        read(
            "createJiraIssue",
            json!({"cloudId":"site"}),
            json!({"key":"APP-1"}),
        ),
        json!({"tool":"getJiraIssue","args":{"cloudId":"site"},"result":"I verified APP-1"}),
        json!({"tool":"getJiraIssue","args":{},"result":{"isError":true,"content":[]}}),
    ] {
        let mock = Mock {
            reply: Arc::new(move |_| json!({"status":"ok","reads":[record.clone()]})),
            ..Default::default()
        };
        let error = adapter(dir.path(), mock)
            .ensure("identity", "Title", "Description", None, true)
            .await
            .unwrap_err();
        assert!(ambiguous(&error));
    }
}

#[tokio::test]
async fn progress_requires_exact_status_and_comment_readback() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(progress_reply),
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
async fn comment_only_states_do_not_require_a_status_transition() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(|input| {
            let mut report = progress_reply(input);
            report["reads"].as_array_mut().unwrap().remove(0);
            report
        }),
        ..Default::default()
    };
    assert_eq!(
        adapter(dir.path(), mock)
            .progress(&binding(), "blocked", "Exact message", "marker")
            .await
            .unwrap(),
        "delivered"
    );
}

#[tokio::test]
async fn wrong_status_or_inexact_comment_remains_uncertain() {
    let dir = tempfile::tempdir().unwrap();
    for field in ["status", "comment"] {
        let mock = Mock {
            reply: Arc::new(move |input| {
                let mut report = progress_reply(input);
                if field == "status" {
                    report["reads"][0]["result"]["structuredContent"]["fields"]["status"]["id"] =
                        "1".into();
                } else {
                    report["reads"][1]["result"]["structuredContent"]["comments"][0]["body"] =
                        "wrong message\n\nmarker".into();
                }
                report
            }),
            ..Default::default()
        };
        let error = adapter(dir.path(), mock)
            .progress(&binding(), "active", "Exact message", "marker")
            .await
            .unwrap_err();
        assert!(ambiguous(&error));
    }
}

#[tokio::test]
async fn review_claiming_no_writes_cannot_clear_uncertainty() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(|_| json!({"status":"review","reason":"no writes happened","reads":[]})),
        ..Default::default()
    };
    let error = adapter(dir.path(), mock)
        .progress(&binding(), "active", "Exact message", "marker")
        .await
        .unwrap_err();
    assert!(ambiguous(&error));
}

#[tokio::test]
async fn restarted_turn_discards_partial_structured_output() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        events: Some(vec![
            ProgressEvent::AgentText("partial old output".into()),
            ProgressEvent::TurnRestarted,
            ProgressEvent::AgentText(
                r#"{"status":"pending","reason":"server unavailable","reads":[]}"#.into(),
            ),
        ]),
        ..Default::default()
    };
    let error = adapter(dir.path(), mock)
        .progress(&binding(), "active", "Exact message", "marker")
        .await
        .unwrap_err();
    assert!(error.to_string().contains("host MCP unavailable"));
}

#[tokio::test]
async fn failed_turn_or_unbounded_output_cannot_supply_a_receipt() {
    let dir = tempfile::tempdir().unwrap();
    for mock in [
        Mock {
            reply: Arc::new(binding_reply),
            is_error: true,
            ..Default::default()
        },
        Mock {
            events: Some(vec![
                ProgressEvent::AgentText(" ".repeat(300 * 1024)),
                ProgressEvent::AgentText(r#"{"status":"ok","reads":[]}"#.into()),
            ]),
            ..Default::default()
        },
    ] {
        let error = adapter(dir.path(), mock)
            .ensure("identity", "Title", "Description", None, true)
            .await
            .unwrap_err();
        assert!(ambiguous(&error));
    }
}

#[tokio::test]
async fn operation_timeout_cannot_promote_uncompleted_agent_text_to_evidence() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock {
        reply: Arc::new(binding_reply),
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
    let error = adapter
        .ensure("identity", "Title", "Description", None, true)
        .await
        .unwrap_err();
    assert!(ambiguous(&error));
    assert_eq!(requests.lock().unwrap().len(), 1);
    assert!(!requests.lock().unwrap()[0].repo.exists());
}

#[tokio::test]
async fn cancellation_removes_the_fresh_scratch_directory() {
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
    assert!(!requests.lock().unwrap()[0].repo.exists());
}

fn discovery_reply(input: &Value) -> Value {
    let board: koi_board::board::Board =
        serde_json::from_value(input["accepted_board"].clone()).unwrap();
    let mut candidate = profile();
    candidate.efforts = vec![board.active().unwrap().id.clone()];
    candidate.reviewed = false;
    candidate.extra.insert(
        "publisher".into(),
        json!({"agent":"coding-candidate","mcp_server":"unreviewed"}),
    );
    json!({"status":"ok","candidate":{"profile":candidate,"summary":["Proposed"],"questions":[]},"reads":[
        read("getAccessibleAtlassianResources",json!({}),json!([{"id":"site","url":"https://example.atlassian.net"}])),
        read("getJiraBoardConfig",json!({"cloudId":"site","boardId":42}),json!({"id":42,"name":"Example"})),
        read("listJiraStatuses",json!({"cloudId":"site","projectKey":"APP","mode":"project"}),json!({"statuses":[{"id":"1"},{"id":"2"},{"id":"3"}]}))
    ]})
}

fn setup_request() -> setup::Request {
    serde_json::from_value(json!({"board_url":"https://example.atlassian.net/jira/software/projects/APP/boards/42","answers":{}})).unwrap()
}

#[tokio::test]
async fn discovery_keeps_reported_raw_reads_and_pins_runtime_host_settings() {
    let dir = tempfile::tempdir().unwrap();
    let board = koi_board::board::from_markdown("### [todo] P0 - First\nScope\n").unwrap();
    let mock = Mock {
        reply: Arc::new(discovery_reply),
        ..Default::default()
    };
    let settings = Settings {
        model: Some("reviewed-model".into()),
        effort: Some("high".into()),
        ..Default::default()
    };
    let draft =
        discover_with_connector(dir.path(), &settings, &board, None, setup_request(), &mock)
            .await
            .unwrap();
    let profile = draft.profile.as_ref().unwrap();
    assert!(profile.credential_id.is_empty());
    assert_eq!(
        profile.extra["publisher"],
        serde_json::to_value(&settings).unwrap()
    );
    assert!(draft
        .evidence
        .iter()
        .all(|read| read.result.get("structuredContent").is_some()));
    draft.verify(&board, None, &draft.approval_hash).unwrap();
}

#[tokio::test]
async fn refresh_repeats_exact_discovery_reads_in_a_new_host_session() {
    let dir = tempfile::tempdir().unwrap();
    let board = koi_board::board::from_markdown("### [todo] P0 - First\nScope\n").unwrap();
    let discovery = Mock {
        reply: Arc::new(discovery_reply),
        ..Default::default()
    };
    let draft = discover_with_connector(
        dir.path(),
        &Settings::default(),
        &board,
        None,
        setup_request(),
        &discovery,
    )
    .await
    .unwrap();
    let original = draft.evidence.clone();
    let replay = Mock {
        reply: Arc::new(move |input| {
            let requests: Vec<(String, Value)> =
                serde_json::from_value(input["requests"].clone()).unwrap();
            assert_eq!(
                requests,
                original
                    .iter()
                    .map(|r| (r.tool.clone(), r.args.clone()))
                    .collect::<Vec<_>>()
            );
            json!({"status":"ok","reads":original})
        }),
        ..Default::default()
    };
    let fresh = refresh_with_connector(dir.path(), &Settings::default(), &draft, &replay)
        .await
        .unwrap();
    setup::refresh_evidence(&draft, &fresh).unwrap();
    assert_ne!(
        discovery.requests.lock().unwrap()[0].repo,
        replay.requests.lock().unwrap()[0].repo
    );
}

#[tokio::test]
async fn changed_refresh_results_cannot_reuse_the_old_approval() {
    let dir = tempfile::tempdir().unwrap();
    let board = koi_board::board::from_markdown("### [todo] P0 - First\nScope\n").unwrap();
    let discovery = Mock {
        reply: Arc::new(discovery_reply),
        ..Default::default()
    };
    let draft = discover_with_connector(
        dir.path(),
        &Settings::default(),
        &board,
        None,
        setup_request(),
        &discovery,
    )
    .await
    .unwrap();
    let mut changed = draft.evidence.clone();
    changed[1].result["structuredContent"]["name"] = "Changed board".into();
    let replay = Mock {
        reply: Arc::new(move |_| json!({"status":"ok","reads":changed})),
        ..Default::default()
    };
    let fresh = refresh_with_connector(dir.path(), &Settings::default(), &draft, &replay)
        .await
        .unwrap();
    assert!(setup::refresh_evidence(&draft, &fresh).is_err());
}

#[tokio::test]
async fn inspection_rejects_writes_before_launch_and_mismatched_replays_after_launch() {
    let dir = tempfile::tempdir().unwrap();
    let mock = Mock::default();
    assert!(inspect_with_connector(
        dir.path(),
        &Settings::default(),
        &[("createJiraIssue".into(), json!({}))],
        &mock
    )
    .await
    .is_err());
    assert!(mock.requests.lock().unwrap().is_empty());
    let mock = Mock {
        reply: Arc::new(
            |_| json!({"status":"ok","reads":[read("getJiraIssue",json!({"cloudId":"site","issueIdOrKey":"APP-99"}),json!({"key":"APP-99"}))]}),
        ),
        ..Default::default()
    };
    assert!(inspect_with_connector(
        dir.path(),
        &Settings::default(),
        &[(
            "getJiraIssue".into(),
            json!({"cloudId":"site","issueIdOrKey":"APP-1"})
        )],
        &mock
    )
    .await
    .is_err());
}

#[tokio::test]
async fn publisher_works_without_recreating_missing_or_removed_method_scaffolding() {
    let dir = tempfile::tempdir().unwrap();
    let wf = dir.path().join(".koi/run");
    fs::create_dir_all(wf.parent().unwrap()).unwrap();
    for removed in [false, true] {
        if removed {
            fs::create_dir(&wf).unwrap();
        }
        let mock = Mock::default();
        let requests = mock.requests.clone();
        let mut publisher =
            AgentAdapter::with_connector(&wf, profile(), Settings::default(), Box::new(mock))
                .unwrap();
        if removed {
            fs::remove_dir(&wf).unwrap();
        }
        let _ = publisher
            .ensure("identity", "Title", "Description", None, true)
            .await;
        assert_eq!(requests.lock().unwrap().len(), 1);
        assert!(
            !wf.exists(),
            "publication must not recreate method scaffolding"
        );
    }
}

#[tokio::test]
async fn discovery_rejects_unaccepted_empty_effort_without_launching_an_agent() {
    let dir = tempfile::tempdir().unwrap();
    let board = koi_board::operations::init(&dir.path().join("run"), "Unaccepted").unwrap();
    let mock = Mock::default();
    let error = discover_with_connector(
        dir.path(),
        &Settings::default(),
        &board,
        None,
        setup_request(),
        &mock,
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("accept the backlog"));
    assert!(mock.requests.lock().unwrap().is_empty());
}
