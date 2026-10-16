use anyhow::{bail, Result};
use async_trait::async_trait;
use koi_board::{
    board::{self, Board},
    visibility::{
        setup::{
            self, BoardLink, Candidate, Preparation, Question, ReadClient, ReadEvidence, Request,
        },
        Profile,
    },
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};

fn board() -> Board {
    board::from_markdown("### [todo] P0 - First\nScope\n### [todo] P1 - Second\nScope\n").unwrap()
}
fn request() -> Request {
    Request {
        board_url: "https://example.atlassian.net/jira/software/projects/KAN/boards/2?groupBy=none"
            .into(),
        answers: BTreeMap::new(),
    }
}
fn candidate(b: &Board) -> Candidate {
    Candidate {
        profile: Some(serde_json::from_value(json!({
            "schema_version":1, "cloud_id":"cloud", "board_id":2, "project_key":"KAN",
            "parent_type":"Initiative", "child_type":"Delivery", "hierarchy_mode":"epic_tasks",
            "states": {
                "todo":{"target":"10"},
                "active":{"target":"20","equivalent":["21"],"from":["10"]},
                "done":{"target":"30","from":["20","21"]}
            },
            "efforts":[b.active().unwrap().id], "credential_id":"agent-must-not-choose", "reviewed":false,
            "required_fields":{"child":{"labels":["web"]}},
            "metadata_args":{"child":{"issueTypeId":"delivery-type"}}
        })).unwrap()),
        summary: vec!["Agent checked the board filter and proposed its required labels.".into()],
        questions: vec![],
    }
}
fn read(tool: &str, args: Value, data: Value) -> ReadEvidence {
    ReadEvidence {
        tool: tool.into(),
        args,
        result: json!({"structuredContent":data}),
    }
}
fn evidence() -> Vec<ReadEvidence> {
    vec![
        read(
            "getAccessibleAtlassianResources",
            json!({}),
            json!([{"id":"cloud","url":"https://example.atlassian.net"}]),
        ),
        read(
            "getJiraBoardConfig",
            json!({"cloudId":"cloud","boardId":2}),
            json!({"data":{"id":2,"name":"Delivery board","filter":{"id":"12"}}}),
        ),
        read(
            "listJiraStatuses",
            json!({"cloudId":"cloud","mode":"project","projectKey":"KAN"}),
            json!({"data":[{"statuses":[
                {"id":"10","name":"Queued"}, {"id":"20","name":"Building"},
                {"id":"21","name":"Reviewing"}, {"id":"30","name":"Shipped"}
            ]}]}),
        ),
    ]
}
fn prepare(b: &Board, previous: Option<&Profile>) -> Preparation {
    setup::prepare(b, previous, request(), candidate(b), evidence()).unwrap()
}
struct Reader {
    expected: VecDeque<ReadEvidence>,
    called: usize,
    change: bool,
    fail: bool,
}
impl Reader {
    fn new(reads: &[ReadEvidence]) -> Self {
        Self {
            expected: reads.to_vec().into(),
            called: 0,
            change: false,
            fail: false,
        }
    }
}
#[async_trait]
impl ReadClient for Reader {
    async fn read(&mut self, tool: &str, args: Value) -> Result<Value> {
        self.called += 1;
        let expected = self
            .expected
            .pop_front()
            .expect("refresh must replay only recorded reads");
        assert_eq!(tool, expected.tool);
        assert_eq!(args, expected.args);
        if self.fail {
            bail!("simulated unavailable metadata");
        }
        let mut result = expected.result;
        if self.change {
            result["changed"] = json!(true);
        }
        Ok(result)
    }
}

#[test]
fn candidate_is_validated_without_recommending_or_mutating_the_board() {
    let b = board();
    let before = serde_json::to_value(&b).unwrap();
    let draft = prepare(&b, None);
    let profile = draft.profile.as_ref().unwrap();
    assert!(profile.credential_id.is_empty());
    assert_eq!(
        profile
            .for_effort(&b.active().unwrap().id)
            .unwrap()
            .parent_type,
        "Initiative"
    );
    assert_eq!(serde_json::to_value(&b).unwrap(), before);
    draft.verify(&b, None, &draft.approval_hash).unwrap();
    assert_eq!(prepare(&b, None).approval_hash, draft.approval_hash);
}
#[test]
fn host_summary_cannot_omit_destination_mapping_or_publication_authorization() {
    let b = board();
    let mut input = candidate(&b);
    input.summary.clear();
    let draft = setup::prepare(&b, None, request(), input, evidence()).unwrap();
    let summary = draft.summary.join("\n");
    for required in [
        "example.atlassian.net",
        "board 2",
        "project KAN",
        "cloud cloud",
        "Initiative",
        "Delivery",
        "target 30",
        "20, 21",
        "web",
        "Later accepted cards",
        "drafts never publish",
        "Done still requires verification",
    ] {
        assert!(
            summary.contains(required),
            "missing authorization detail {required}"
        );
    }
    assert!(summary.contains(&b.active().unwrap().id));
}
#[test]
fn approval_rejects_tampering_stale_boards_and_changed_connections() {
    let b = board();
    let draft = prepare(&b, None);
    let mut stale = b.clone();
    stale.revision += 1;
    assert!(draft.verify(&stale, None, &draft.approval_hash).is_err());
    stale = b.clone();
    stale.project_id = "another-project".into();
    assert!(draft.verify(&stale, None, &draft.approval_hash).is_err());
    assert!(draft
        .verify(&b, draft.profile.as_ref(), &draft.approval_hash)
        .is_err());
    assert!(draft.verify(&b, None, "yes").is_err());
    for key in ["profile", "summary", "evidence", "request"] {
        let mut value = serde_json::to_value(&draft).unwrap();
        match key {
            "profile" => value[key]["project_key"] = json!("OTHER"),
            "summary" => value[key] = json!(["Nothing will be published"]),
            "evidence" => value[key][1]["args"]["boardId"] = json!(3),
            "request" => value[key]["answers"]["publish"] = json!(false),
            _ => unreachable!(),
        }
        let changed: Preparation = serde_json::from_value(value).unwrap();
        assert!(
            changed.verify(&b, None, &draft.approval_hash).is_err(),
            "{key}"
        );
    }
}
#[test]
fn rehashing_an_incomplete_authorization_summary_does_not_make_it_valid() {
    let b = board();
    let mut draft = prepare(&b, None);
    draft.summary.clear();
    draft.approval_hash = draft.fingerprint().unwrap();
    assert!(draft.verify(&b, None, &draft.approval_hash).is_err());
}
#[test]
fn prior_configuration_other_efforts_and_omitted_defaults_are_preserved() {
    let b = board();
    let id = &b.active().unwrap().id;
    let mut prior = prepare(&b, None).profile.unwrap();
    prior
        .extra
        .insert("owned_elsewhere".into(), json!({"keep":true}));
    prior
        .metadata_args
        .insert("external".into(), json!({"keep":true}));
    prior.efforts.push("past-effort".into());
    prior
        .effort_settings
        .insert("past-effort".into(), json!({"parent_type":"Story"}));
    prior.effort_settings.get_mut(id).unwrap()["required_fields"]["child"]["components"] =
        json!([{"id":"7"}]);
    let draft = prepare(&b, Some(&prior));
    draft
        .verify(&b, Some(&prior), &draft.approval_hash)
        .unwrap();
    let saved = draft.profile.unwrap();
    assert_eq!(saved.extra, prior.extra);
    assert_eq!(
        saved.metadata_args["external"],
        prior.metadata_args["external"]
    );
    assert_eq!(saved.efforts, prior.efforts);
    assert_eq!(
        saved.effort_settings["past-effort"],
        prior.effort_settings["past-effort"]
    );
    assert_eq!(
        saved.for_effort(id).unwrap().required_fields["child"]["components"],
        json!([{"id":"7"}])
    );
}
#[test]
fn active_effort_changes_do_not_change_defaults_inherited_by_other_efforts() {
    let b = board();
    let mut prior = prepare(&b, None).profile.unwrap();
    prior.efforts.push("past-effort".into());
    let before = serde_json::to_value(prior.for_effort("past-effort").unwrap()).unwrap();
    let mut proposed = candidate(&b);
    proposed.profile.as_mut().unwrap().child_type = "Special delivery".into();
    let draft = setup::prepare(&b, Some(&prior), request(), proposed, evidence()).unwrap();
    let saved = draft.profile.unwrap();
    let old = saved.for_effort("past-effort").unwrap();
    assert_eq!(old.child_type, before["child_type"]);
    assert_eq!(
        saved
            .for_effort(&b.active().unwrap().id)
            .unwrap()
            .child_type,
        "Special delivery"
    );
}
#[test]
fn explicitly_disabled_transitions_are_preserved_and_shown() {
    let b = board();
    let mut proposed = candidate(&b);
    proposed
        .profile
        .as_mut()
        .unwrap()
        .states
        .get_mut("done")
        .unwrap()
        .from
        .clear();
    let draft = setup::prepare(&b, None, request(), proposed, evidence()).unwrap();
    assert!(draft
        .profile
        .as_ref()
        .unwrap()
        .for_effort(&b.active().unwrap().id)
        .unwrap()
        .states["done"]
        .from
        .is_empty());
    assert!(draft
        .summary
        .iter()
        .any(|s| s.contains("child done") && s.contains("automatic transition disabled")));
}
#[test]
fn existing_destination_and_unrelated_configuration_cannot_be_overwritten() {
    let b = board();
    let mut prior = prepare(&b, None).profile.unwrap();
    prior.extra.insert("owner".into(), json!("keep"));
    prior.efforts.push("past-effort".into());
    prior
        .effort_settings
        .insert("past-effort".into(), json!({"child_type":"Story"}));
    for field in [
        "cloud_id",
        "board_id",
        "project_key",
        "owner",
        "effort_settings",
    ] {
        let mut proposed = candidate(&b);
        let p = proposed.profile.as_mut().unwrap();
        match field {
            "cloud_id" => p.cloud_id = "other-cloud".into(),
            "board_id" => p.board_id = json!(3),
            "project_key" => p.project_key = "OTHER".into(),
            "owner" => {
                p.extra.insert("owner".into(), json!("replace"));
            }
            "effort_settings" => {
                p.effort_settings
                    .insert("past-effort".into(), json!({"child_type":"Task"}));
            }
            _ => unreachable!(),
        }
        assert!(
            setup::prepare(&b, Some(&prior), request(), proposed, evidence()).is_err(),
            "{field}"
        );
    }
}
#[test]
fn unknown_efforts_invalid_profiles_and_managed_defaults_are_rejected() {
    let b = board();
    for case in [
        "foreign",
        "missing",
        "duplicate",
        "schema",
        "states",
        "defaults",
        "settings",
    ] {
        let mut proposed = candidate(&b);
        let p = proposed.profile.as_mut().unwrap();
        match case {
            "foreign" => p.efforts.push("unaccepted".into()),
            "missing" => p.efforts.clear(),
            "duplicate" => p.efforts.push(p.efforts[0].clone()),
            "schema" => p.schema_version = 2,
            "states" => {
                p.states.remove("done");
            }
            "defaults" => {
                p.required_fields
                    .get_mut("child")
                    .unwrap()
                    .insert("project".into(), json!("OTHER"));
            }
            "settings" => {
                p.effort_settings
                    .insert(b.active().unwrap().id.clone(), json!({"cloud_id":"other"}));
            }
            _ => unreachable!(),
        }
        assert!(
            setup::prepare(&b, None, request(), proposed, evidence()).is_err(),
            "{case}"
        );
    }
}

#[test]
fn completed_candidates_require_real_site_board_and_workflow_discovery() {
    let b = board();
    for missing in 0..3 {
        let mut reads = evidence();
        reads.remove(missing);
        assert!(
            setup::prepare(&b, None, request(), candidate(&b), reads).is_err(),
            "missing read {missing}"
        );
    }
    assert!(setup::prepare(&b, None, request(), candidate(&b), vec![]).is_err());
    for index in 0..3 {
        let mut reads = evidence();
        reads[index].result = json!({"structuredContent":{}});
        assert!(
            setup::prepare(&b, None, request(), candidate(&b), reads).is_err(),
            "empty read {index}"
        );
    }
}
#[test]
fn evidence_must_match_the_pasted_site_board_cloud_and_project() {
    let b = board();
    for case in [
        "site",
        "resource",
        "board_arg",
        "board_result",
        "board_cloud",
        "workflow_cloud",
        "project",
        "status",
    ] {
        let mut reads = evidence();
        match case {
            "site" => {
                reads[0].result["structuredContent"][0]["url"] =
                    json!("https://other.atlassian.net")
            }
            "resource" => reads[0].result["structuredContent"][0]["id"] = json!("other-cloud"),
            "board_arg" => reads[1].args["boardId"] = json!(3),
            "board_result" => reads[1].result["structuredContent"]["data"]["id"] = json!(3),
            "board_cloud" => reads[1].args["cloudId"] = json!("other-cloud"),
            "workflow_cloud" => reads[2].args["cloudId"] = json!("other-cloud"),
            "project" => reads[2].args["projectKey"] = json!("OTHER"),
            "status" => {
                reads[2].result["structuredContent"]["data"][0]["statuses"][3]["id"] =
                    json!("unrelated")
            }
            _ => unreachable!(),
        }
        assert!(
            setup::prepare(&b, None, request(), candidate(&b), reads).is_err(),
            "{case}"
        );
    }
}
#[test]
fn failed_unstructured_or_mutating_discovery_cannot_complete_a_candidate() {
    let b = board();
    for result in [
        json!({"isError":true,"structuredContent":{"id":2,"name":"board"}}),
        json!({"error":{"message":"denied"}}),
        json!({}),
        json!(null),
    ] {
        let mut reads = evidence();
        reads[1].result = result;
        assert!(setup::prepare(&b, None, request(), candidate(&b), reads).is_err());
    }
    for tool in [
        "createJiraIssue",
        "transitionJiraIssue",
        "deleteJiraIssue",
        "getAndDeleteJiraIssue",
        "unknownRead",
    ] {
        let mut reads = evidence();
        reads.push(read(tool, json!({}), json!({"ok":true})));
        assert!(
            setup::prepare(&b, None, request(), candidate(&b), reads).is_err(),
            "{tool}"
        );
    }
}
#[test]
fn evidence_count_and_size_are_bounded() {
    let b = board();
    let mut reads = evidence();
    reads.resize(setup::MAX_EVIDENCE + 1, reads[0].clone());
    assert!(setup::prepare(&b, None, request(), candidate(&b), reads).is_err());
    let mut reads = evidence();
    reads[0].result["padding"] = json!("x".repeat(setup::MAX_EVIDENCE_BYTES));
    assert!(setup::prepare(&b, None, request(), candidate(&b), reads).is_err());
}
#[test]
fn unresolved_questions_never_authorize_publication() {
    let b = board();
    for partial_profile in [false, true] {
        let mut proposed = candidate(&b);
        if !partial_profile {
            proposed.profile = None;
        }
        proposed.questions.push(Question {
            key: "hierarchy".into(),
            prompt: "Which grouping do you want?".into(),
            choices: vec![json!("initiative")],
        });
        let draft = setup::prepare(&b, None, request(), proposed, evidence()).unwrap();
        assert!(draft.verify(&b, None, &draft.approval_hash).is_err());
    }
}
#[test]
fn old_preparations_demand_fresh_discovery_without_invalidating_saved_profiles() {
    let b = board();
    let draft = prepare(&b, None);
    let profile = draft.profile.as_ref().unwrap();
    let mut old = serde_json::to_value(&draft).unwrap();
    old.as_object_mut().unwrap().remove("evidence");
    let mut old: Preparation = serde_json::from_value(old).unwrap();
    assert!(old.evidence.is_empty());
    old.approval_hash = old.fingerprint().unwrap();
    assert!(old
        .verify(&b, None, &old.approval_hash)
        .unwrap_err()
        .to_string()
        .contains("read evidence"));
    let saved: Profile = serde_json::from_value(serde_json::to_value(profile).unwrap()).unwrap();
    saved.validate().unwrap();
}
#[tokio::test]
async fn refresh_replays_exact_reads_without_recommending_again() {
    let b = board();
    let draft = prepare(&b, None);
    let original = serde_json::to_value(&draft).unwrap();
    let mut reader = Reader::new(&draft.evidence);
    setup::refresh(&mut reader, &draft).await.unwrap();
    assert_eq!(reader.called, draft.evidence.len());
    assert!(reader.expected.is_empty());
    assert_eq!(serde_json::to_value(&draft).unwrap(), original);
}
#[tokio::test]
async fn refresh_compares_json_text_canonically_and_plain_text_exactly() {
    let b = board();
    let mut reads = evidence();
    let data = reads[1].result["structuredContent"].clone();
    reads[1].result =
        json!({"content":[{"type":"text","text":serde_json::to_string_pretty(&data).unwrap()}]});
    reads.push(ReadEvidence {
        tool: "getJiraCurrentUser".into(),
        args: json!({"cloudId":"cloud"}),
        result: json!({"content":[{"type":"text","text":"Read-only identity details"}]}),
    });
    let draft = setup::prepare(&b, None, request(), candidate(&b), reads).unwrap();
    let mut reader = Reader::new(&draft.evidence);
    reader.expected[1].result["content"][0]["text"] = json!(serde_json::to_string(&data).unwrap());
    setup::refresh(&mut reader, &draft).await.unwrap();
    let mut reader = Reader::new(&draft.evidence);
    reader.expected[3].result["content"][0]["text"] = json!("Changed identity details");
    assert!(setup::refresh(&mut reader, &draft).await.is_err());
}
#[tokio::test]
async fn refresh_rejects_changed_failed_and_unavailable_reads() {
    let b = board();
    let draft = prepare(&b, None);
    for case in ["changed", "failed", "unavailable"] {
        let mut reader = Reader::new(&draft.evidence);
        match case {
            "changed" => reader.change = true,
            "failed" => reader.expected[0].result["isError"] = json!(true),
            "unavailable" => reader.fail = true,
            _ => unreachable!(),
        }
        assert!(setup::refresh(&mut reader, &draft).await.is_err(), "{case}");
    }
}
#[tokio::test]
async fn refresh_rejects_all_write_evidence_before_replaying_any_read() {
    let b = board();
    let mut draft = prepare(&b, None);
    draft
        .evidence
        .push(read("createJiraIssue", json!({}), json!({"key":"KAN-1"})));
    draft.approval_hash = draft.fingerprint().unwrap();
    let mut reader = Reader::new(&draft.evidence);
    assert!(setup::refresh(&mut reader, &draft).await.is_err());
    assert_eq!(reader.called, 0);
}
#[tokio::test]
async fn cli_rejects_stale_and_raw_approvals_before_credential_access() {
    use koi_board::visibility::commands::{self, Action, Args};
    let repo = tempfile::tempdir().unwrap();
    let wf = repo.path().join(".koi/run");
    let mut b = board();
    let draft = prepare(&b, None);
    b.revision += 1;
    board::atomic_write(&board::path(&wf), &serde_json::to_vec(&b).unwrap()).unwrap();
    let input = repo.path().join("prepared.json");
    std::fs::write(&input, serde_json::to_vec(&draft).unwrap()).unwrap();
    let mut args = Args::new(Action::Review);
    args.input = Some(input.clone());
    args.approve = Some(draft.approval_hash);
    let error = commands::run_at(&wf, args.clone(), repo.path())
        .await
        .unwrap_err();
    assert!(
        error.to_string().contains("changed during review"),
        "{error}"
    );
    std::fs::write(input, serde_json::to_vec(&draft.profile).unwrap()).unwrap();
    let error = commands::run_at(&wf, args, repo.path()).await.unwrap_err();
    assert!(
        error
            .to_string()
            .contains("requires an agent-prepared connection"),
        "{error}"
    );
    assert!(!repo.path().join(".koi/adapters/jira.json").exists());
}
#[test]
fn empty_efforts_and_mismatching_url_projects_are_rejected() {
    let mut b = board();
    let proposed = candidate(&b);
    b.efforts[0].cards.clear();
    assert!(setup::prepare(&b, None, request(), proposed, evidence()).is_err());
    let b = board();
    let mut r = request();
    r.board_url = r.board_url.replace("/KAN/", "/OTHER/");
    assert!(setup::prepare(&b, None, r, candidate(&b), evidence()).is_err());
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
        "https://example.atlassian.net:444/boards/2",
        "https://example.atlassian.net/boards/not-a-number",
        "https://example.atlassian.net/boards/0",
        "https://example.atlassian.net.evil.example/boards/2",
    ] {
        assert!(BoardLink::parse(url).is_err(), "{url}");
    }
}

#[test]
fn another_issue_types_workflow_cannot_authorize_the_candidate() {
    let b = board();
    let mut reads = evidence();
    reads[2].args["issueType"] = json!("Unrelated type");
    assert!(setup::prepare(&b, None, request(), candidate(&b), reads).is_err());
    let mut reads = evidence();
    reads[2].result["structuredContent"]["data"][0]["issueType"] = json!({"name":"Unrelated type"});
    assert!(setup::prepare(&b, None, request(), candidate(&b), reads).is_err());
}
#[test]
fn issue_type_ids_in_workflow_reads_resolve_through_discovered_metadata() {
    let b = board();
    let mut reads = evidence();
    reads[2].args["issueType"] = json!("initiative-type");
    reads[2].result["structuredContent"]["data"][0]["issueType"] = json!({"id":"initiative-type"});
    let mut child = reads[2].clone();
    child.args["issueType"] = json!("delivery-type");
    child.result["structuredContent"]["data"][0]["issueType"] = json!({"id":"delivery-type"});
    reads.push(child);
    assert!(setup::prepare(&b, None, request(), candidate(&b), reads.clone()).is_err());
    reads.push(read(
        "listJiraProjectIssueTypesMetadata",
        json!({"cloudId":"cloud","projectIdOrKey":"KAN"}),
        json!({"issueTypes":[
            {"id":"initiative-type","name":"Initiative"}, {"id":"delivery-type","name":"Delivery"}
        ]}),
    ));
    let draft = setup::prepare(&b, None, request(), candidate(&b), reads).unwrap();
    draft.verify(&b, None, &draft.approval_hash).unwrap();
}

#[test]
fn existing_metadata_arguments_are_merged_field_by_field() {
    let b = board();
    let mut prior = prepare(&b, None).profile.unwrap();
    prior.metadata_args.get_mut("child").unwrap()["requiredElsewhere"] = json!("keep");
    let draft = prepare(&b, Some(&prior));
    draft
        .verify(&b, Some(&prior), &draft.approval_hash)
        .unwrap();
    assert_eq!(
        draft.profile.unwrap().metadata_args["child"]["requiredElsewhere"],
        "keep"
    );
}
#[test]
fn malformed_mcp_success_flags_are_not_accepted_as_read_evidence() {
    let b = board();
    for flag in [json!(true), json!("false"), json!(null), json!({})] {
        let mut reads = evidence();
        reads[1].result["isError"] = flag;
        assert!(setup::prepare(&b, None, request(), candidate(&b), reads).is_err());
    }
}

#[test]
fn reviewed_reconnect_can_change_publisher_and_normalize_the_same_board_url() {
    let b = board();
    let mut previous = prepare(&b, None).profile.unwrap();
    previous
        .extra
        .insert("publisher".into(), json!({"agent":"claude"}));
    previous.extra.insert(
        "board_url".into(),
        json!("https://example.atlassian.net/boards/2"),
    );
    previous.extra.insert("user_note".into(), json!("preserve"));
    let mut proposed = candidate(&b);
    let p = proposed.profile.as_mut().unwrap();
    p.extra.insert("publisher".into(), json!({"agent":"codex"}));
    p.extra
        .insert("board_url".into(), json!(request().board_url));
    let draft = setup::prepare(&b, Some(&previous), request(), proposed, evidence()).unwrap();
    draft
        .verify(&b, Some(&previous), &draft.approval_hash)
        .unwrap();
    let profile = draft.profile.unwrap();
    assert_eq!(profile.extra["publisher"]["agent"], "codex");
    assert_eq!(profile.extra["user_note"], "preserve");
    assert_eq!(profile.cloud_id, previous.cloud_id);
}

#[test]
fn host_identity_and_direct_mcp_trust_are_bound_to_the_approval_summary() {
    let b = board();
    let mut proposed = candidate(&b);
    proposed.profile.as_mut().unwrap().extra.insert(
        "publisher".into(),
        json!({"agent":"claude","mcp_server":"team-jira","model":"reviewed-model"}),
    );
    let draft = setup::prepare(&b, None, request(), proposed, evidence()).unwrap();
    draft.verify(&b, None, &draft.approval_hash).unwrap();
    let summary = draft.summary.join("\n");
    assert!(summary.contains("Publishing host: claude"));
    assert!(summary.contains("team-jira"));
    assert!(summary.contains("reviewed-model"));
    assert!(summary.contains("not an independent Koi transport audit"));
    let mut refreshed = draft.evidence.clone();
    setup::refresh_evidence(&draft, &refreshed).unwrap();
    refreshed[0].args = json!({"changed":true});
    assert!(setup::refresh_evidence(&draft, &refreshed).is_err());
}
