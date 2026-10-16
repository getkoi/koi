use anyhow::{bail, Result};
use async_trait::async_trait;
use koi_board::{
    board::{self, Board},
    visibility::{
        mcp::ToolClient,
        setup::{self, BoardLink, Request},
        Profile,
    },
};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Default)]
struct Metadata {
    custom_required: bool,
    custom_filter: bool,
    user_unavailable: bool,
    unknown_categories: bool,
    no_subtasks: bool,
    missing_statuses: bool,
}
fn statuses(unknown: bool) -> Value {
    let category = |s| if unknown { "unknown" } else { s };
    json!([
        {"id":"10000","name":"To Do","statusCategory":{"key":category("new")}},
        {"id":"10001","name":"In Progress","statusCategory":{"key":category("indeterminate")}},
        {"id":"10002","name":"In Review","statusCategory":{"key":category("indeterminate")}},
        {"id":"10003","name":"Done","statusCategory":{"key":category("done")}}
    ])
}
#[async_trait]
impl ToolClient for Metadata {
    async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        assert_eq!(args["cloudId"], "cloud");
        Ok(match name {
            "getJiraBoardConfig" => {
                json!({"data":{"id":2,"name":"KAN board","filter":{"id":"12"},"columnConfig":{"columns":[
                    {"name":"To Do","statuses":[{"id":"10000"}]},
                    {"name":"In Progress","statuses":[{"id":"10001"}]},
                    {"name":"In Review","statuses":[{"id":"10002"}]},
                    {"name":"Done","statuses":[{"id":"10003"}]}
                ]}}})
            }
            "listJiraProjects" => {
                json!({"values":[{"id":"10010","key":"KAN","name":"Pokedex"}],"isLast":true})
            }
            "listJiraProjectIssueTypesMetadata" => {
                let mut types = vec![
                    json!({"id":"10001","name":"Epic","subtask":false,"hierarchyLevel":1}),
                    json!({"id":"10004","name":"Task","subtask":false,"hierarchyLevel":0}),
                    json!({"id":"10005","name":"Story","subtask":false,"hierarchyLevel":0}),
                ];
                if !self.no_subtasks {
                    types.push(
                        json!({"id":"10006","name":"Subtask","subtask":true,"hierarchyLevel":-1}),
                    );
                }
                json!({"issueTypes":types})
            }
            "getJiraCurrentUser" => {
                if self.user_unavailable {
                    bail!("missing current-user tool");
                }
                json!({"data":{"accountId":"current-user","displayName":"Matheus"}})
            }
            "getJiraIssueTypeMetaWithFields" => {
                let mut fields = vec![
                    json!({"fieldId":"summary","required":true}),
                    json!({"fieldId":"reporter","name":"Reporter","required":true,"schema":{"type":"user"}}),
                    json!({"fieldId":"priority","name":"Priority","required":true,"hasDefaultValue":true}),
                ];
                if self.custom_required {
                    fields.push(json!({"fieldId":"components","name":"Component","required":true,"schema":{"type":"array","items":"component"},"allowedValues":[{"id":"7","name":"Web"},{"id":"8","name":"Mobile"}]}));
                }
                json!({"fields":fields})
            }
            "listJiraStatuses" => {
                assert_eq!(args["mode"], "project");
                assert!(["10001", "10004", "10006"].contains(&args["issueType"].as_str().unwrap()));
                json!({"data":[{"issueType":{"id":args["issueType"]},"statuses":if self.missing_statuses {json!([])} else {statuses(self.unknown_categories)}}]})
            }
            "listJiraFilters" => {
                json!({"values":[{"id":"12","jql":if self.custom_filter { "project = KAN AND labels = web ORDER BY Rank ASC" } else { "project = KAN ORDER BY Rank ASC" }}],"isLast":true})
            }
            _ => panic!("preparation must not call a write tool: {name}"),
        })
    }
}
fn board() -> Board {
    board::from_markdown("### [todo] P0 - First\nScope\n### [todo] P1 - Second\nScope\n").unwrap()
}
fn request() -> Request {
    Request {
        board_url:
            "https://example.atlassian.net/jira/software/projects/KAN/boards/2?filter=&groupBy=none"
                .into(),
        answers: BTreeMap::new(),
    }
}
fn sites() -> Value {
    json!([{"id":"cloud","url":"https://example.atlassian.net"}])
}
async fn prepare(
    meta: Metadata,
    b: &Board,
    previous: Option<&Profile>,
    request: Request,
) -> setup::Preparation {
    setup::prepare(meta, &sites(), b, previous, request, "credential")
        .await
        .unwrap()
}
#[tokio::test]
async fn board_link_is_enough_for_a_complete_read_only_preparation() {
    let b = board();
    let before = serde_json::to_value(&b).unwrap();
    let draft = prepare(Metadata::default(), &b, None, request()).await;
    assert!(draft.questions.is_empty(), "{:?}", draft.questions);
    let p = draft
        .profile
        .as_ref()
        .unwrap()
        .for_effort(&b.active().unwrap().id)
        .unwrap();
    assert_eq!(p.parent_type, "Epic");
    assert_eq!(p.child_type, "Task");
    assert_eq!(p.project_key, "KAN");
    assert_eq!(
        p.required_fields["parent"]["reporter"],
        json!({"accountId":"current-user"})
    );
    assert_eq!(
        p.required_fields["child"]["reporter"],
        json!({"accountId":"current-user"})
    );
    assert!(!p.required_fields["parent"].contains_key("priority"));
    assert_eq!(p.states["active"].target, "10001");
    assert_eq!(p.states["active"].equivalent, vec!["10002"]);
    assert_eq!(p.states["done"].from, vec!["10001", "10002"]);
    assert!(draft
        .summary
        .iter()
        .any(|s| s.contains("Reporter: Matheus")));
    draft.verify(&b, None, &draft.approval_hash).unwrap();
    assert_eq!(serde_json::to_value(&b).unwrap(), before);
}
#[tokio::test]
async fn single_card_recommends_supported_issue_subtasks_but_can_be_overridden() {
    let mut b = board();
    b.efforts[0].cards.truncate(1);
    let d = prepare(Metadata::default(), &b, None, request()).await;
    assert_eq!(d.profile.unwrap().parent_type, "Task");
    let mut r = request();
    r.answers.insert("hierarchy".into(), json!("epic_tasks"));
    let d = prepare(Metadata::default(), &b, None, r).await;
    assert_eq!(d.profile.unwrap().parent_type, "Epic");
    let d = prepare(
        Metadata {
            no_subtasks: true,
            ..Default::default()
        },
        &b,
        None,
        request(),
    )
    .await;
    assert_eq!(d.profile.unwrap().parent_type, "Epic");
}
#[tokio::test]
async fn ambiguous_required_fields_return_named_questions_then_accept_valid_answers() {
    let b = board();
    let d = prepare(
        Metadata {
            custom_required: true,
            ..Default::default()
        },
        &b,
        None,
        request(),
    )
    .await;
    assert!(d.profile.is_none());
    assert_eq!(
        d.questions
            .iter()
            .map(|q| q.key.as_str())
            .collect::<Vec<_>>(),
        vec!["parent.components", "child.components"]
    );
    assert_eq!(
        d.questions[0].choices[0],
        json!({"label":"Web","value":[{"id":"7"}]})
    );
    let mut r = request();
    for kind in ["parent", "child"] {
        r.answers
            .insert(format!("{kind}.components"), json!([{"id":"7"}]));
    }
    let ready = prepare(
        Metadata {
            custom_required: true,
            ..Default::default()
        },
        &b,
        None,
        r.clone(),
    )
    .await;
    assert!(ready.questions.is_empty());
    r.answers
        .insert("parent.components".into(), json!([{"id":"not-an-option"}]));
    assert!(prepare(
        Metadata {
            custom_required: true,
            ..Default::default()
        },
        &b,
        None,
        r
    )
    .await
    .profile
    .is_none());
}
#[tokio::test]
async fn unavailable_identity_and_unknown_status_categories_are_not_guessed() {
    let b = board();
    let d = prepare(
        Metadata {
            user_unavailable: true,
            unknown_categories: true,
            ..Default::default()
        },
        &b,
        None,
        request(),
    )
    .await;
    assert!(d.profile.is_none());
    assert!(d.questions.iter().any(|q| q.key == "parent.reporter"));
    assert!(d.questions.iter().any(|q| q.key == "child.done"));
}
#[tokio::test]
async fn custom_board_filters_require_a_defaults_check() {
    let b = board();
    let d = prepare(
        Metadata {
            custom_filter: true,
            ..Default::default()
        },
        &b,
        None,
        request(),
    )
    .await;
    assert_eq!(d.questions[0].key, "filter_reviewed");
    let mut r = request();
    r.answers.insert("filter_reviewed".into(), json!(true));
    r.answers
        .insert("child.defaults".into(), json!({"labels":["web"]}));
    r.answers
        .insert("parent.defaults".into(), json!({"labels":["web"]}));
    let d = prepare(
        Metadata {
            custom_filter: true,
            ..Default::default()
        },
        &b,
        None,
        r,
    )
    .await;
    assert_eq!(
        d.profile.unwrap().required_fields["child"]["labels"],
        json!(["web"])
    );
}
#[tokio::test]
async fn approval_rejects_tampering_stale_boards_and_changed_connections() {
    let b = board();
    let d = prepare(Metadata::default(), &b, None, request()).await;
    let mut stale = b.clone();
    stale.revision += 1;
    assert!(d.verify(&stale, None, &d.approval_hash).is_err());
    let mut tampered = d.clone();
    tampered.profile.as_mut().unwrap().project_key = "OTHER".into();
    assert!(tampered.verify(&b, None, &d.approval_hash).is_err());
    assert!(d.verify(&b, d.profile.as_ref(), &d.approval_hash).is_err());
    assert!(d.verify(&b, None, "yes").is_err());
    let mut client = Metadata::default();
    let fresh = setup::prepare(&mut client, &sites(), &b, None, request(), "credential")
        .await
        .unwrap();
    assert_eq!(fresh.approval_hash, d.approval_hash);
    client.custom_filter = true;
    let changed = setup::prepare(&mut client, &sites(), &b, None, request(), "credential")
        .await
        .unwrap();
    assert_ne!(changed.approval_hash, d.approval_hash);
}
#[tokio::test]
async fn existing_profile_preserves_unknown_fields_and_other_effort_settings() {
    let b = board();
    let mut p = prepare(Metadata::default(), &b, None, request())
        .await
        .profile
        .unwrap();
    p.extra
        .insert("owned_elsewhere".into(), json!({"keep":true}));
    p.efforts.push("past-effort".into());
    p.effort_settings
        .insert("past-effort".into(), json!({"parent_type":"Story"}));
    p.effort_settings.get_mut(&b.active().unwrap().id).unwrap()["required_fields"]["child"]
        ["labels"] = json!(["keep"]);
    let d = prepare(Metadata::default(), &b, Some(&p), request()).await;
    let saved = d.profile.unwrap();
    assert_eq!(saved.extra["owned_elsewhere"], p.extra["owned_elsewhere"]);
    assert_eq!(
        saved.effort_settings["past-effort"],
        p.effort_settings["past-effort"]
    );
    assert_eq!(saved.efforts, p.efforts);
    assert_eq!(
        saved.effort_settings[&b.active().unwrap().id]["required_fields"]["child"]["labels"],
        json!(["keep"])
    );
}
#[tokio::test]
async fn explicitly_disabled_transitions_remain_disabled_and_are_shown() {
    let b = board();
    let mut p = prepare(Metadata::default(), &b, None, request())
        .await
        .profile
        .unwrap();
    p.effort_settings.get_mut(&b.active().unwrap().id).unwrap()["states"]["done"]["from"] =
        json!([]);
    let d = prepare(Metadata::default(), &b, Some(&p), request()).await;
    assert!(d
        .profile
        .as_ref()
        .unwrap()
        .for_effort(&b.active().unwrap().id)
        .unwrap()
        .states["done"]
        .from
        .is_empty());
    assert!(d
        .summary
        .iter()
        .any(|s| s == "child done allowed from: none (automatic transition disabled)"));
}
#[tokio::test]
async fn missing_workflow_metadata_rejects_even_previously_valid_targets() {
    let b = board();
    let p = prepare(Metadata::default(), &b, None, request())
        .await
        .profile
        .unwrap();
    let e = setup::prepare(
        Metadata {
            missing_statuses: true,
            ..Default::default()
        },
        &sites(),
        &b,
        Some(&p),
        request(),
        "credential",
    )
    .await
    .unwrap_err();
    assert!(e.to_string().contains("no board statuses"));
}
#[tokio::test]
async fn cli_rejects_stale_and_raw_approvals_before_credential_access() {
    use koi_board::visibility::commands::{self, Action, Args};
    let repo = tempfile::tempdir().unwrap();
    let wf = repo.path().join(".koi/run");
    let mut b = board();
    let d = prepare(Metadata::default(), &b, None, request()).await;
    b.revision += 1;
    board::atomic_write(&board::path(&wf), &serde_json::to_vec(&b).unwrap()).unwrap();
    let input = repo.path().join("prepared.json");
    std::fs::write(&input, serde_json::to_vec(&d).unwrap()).unwrap();
    let mut args = Args::new(Action::Review);
    args.input = Some(input.clone());
    args.approve = Some(d.approval_hash);
    let e = commands::run_at(&wf, args.clone(), repo.path())
        .await
        .unwrap_err();
    assert!(e.to_string().contains("changed during review"), "{e}");
    std::fs::write(input, serde_json::to_vec(&d.profile).unwrap()).unwrap();
    let e = commands::run_at(&wf, args, repo.path()).await.unwrap_err();
    assert!(
        e.to_string()
            .contains("requires a generated Jira preparation"),
        "{e}"
    );
    assert!(!repo.path().join(".koi/adapters/jira.json").exists());
}
#[tokio::test]
async fn empty_efforts_and_wrong_sites_are_rejected_before_publication() {
    let mut b = board();
    b.efforts[0].cards.clear();
    assert!(setup::prepare(
        Metadata::default(),
        &sites(),
        &b,
        None,
        request(),
        "credential"
    )
    .await
    .is_err());
    let mut r = request();
    r.board_url = r
        .board_url
        .replace("example.atlassian.net", "other.atlassian.net");
    assert!(setup::prepare(
        Metadata::default(),
        &sites(),
        &board(),
        None,
        r,
        "credential"
    )
    .await
    .is_err());
}
#[test]
fn board_urls_parse_project_keys_and_classic_links_without_accepting_credentials() {
    let link = BoardLink::parse(&request().board_url).unwrap();
    assert_eq!(link.board_id, 2);
    assert_eq!(link.project_key.as_deref(), Some("KAN"));
    assert_eq!(
        BoardLink::parse("https://example.atlassian.net/secure/RapidBoard.jspa?rapidView=3")
            .unwrap()
            .board_id,
        3
    );
    for url in [
        "http://example.atlassian.net/boards/2",
        "https://user:secret@example.atlassian.net/boards/2",
        "https://evil.example/boards/2",
        "https://example.atlassian.net/browse/KAN-2",
    ] {
        assert!(BoardLink::parse(url).is_err());
    }
}
