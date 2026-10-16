//! Pure checks of agent-reported Jira readbacks, not an independent remote audit.
//!
//! The trusted host agent supplies tool names, arguments and raw MCP results. These
//! checks cannot prove their provenance, intercept writes, or prove write ordering.
use super::{
    publish::Binding,
    setup::{self, ReadEvidence},
    Profile,
};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// Explicit read-only policy; unknown tools are denied even with read-only hints.
pub fn is_read_only_tool(name: &str) -> bool {
    matches!(
        name,
        "getAccessibleAtlassianResources"
            | "atlassianUserInfo"
            | "getJiraBoardConfig"
            | "getJiraCurrentUser"
            | "getJiraIssue"
            | "getJiraIssueTypeMetaWithFields"
            | "listJiraFilters"
            | "listJiraIssueComments"
            | "listJiraIssueTransitions"
            | "listJiraProjectIssueTypesMetadata"
            | "listJiraProjects"
            | "listJiraStatuses"
            | "searchJiraIssuesUsingJql"
            | "getVisibleJiraProjects"
            | "getJiraProjectIssueTypesMetadata"
            | "getJiraIssueRemoteIssueLinks"
            | "lookupJiraAccountId"
    )
}

struct Read<'a> {
    tool: &'a str,
    args: &'a Value,
    payloads: Vec<Value>,
}
fn reads<'a>(profile: &Profile, evidence: &'a [ReadEvidence]) -> Result<Vec<Read<'a>>> {
    profile.validate()?;
    if evidence.len() > setup::MAX_EVIDENCE
        || serde_json::to_vec(evidence)?.len() > setup::MAX_EVIDENCE_BYTES
    {
        bail!("Jira read evidence exceeds the bounded review limit");
    }
    let mut reads = Vec::new();
    for read in evidence {
        if !is_read_only_tool(&read.tool) || !read.args.is_object() {
            bail!("evidence requires an explicitly supported read-only Jira tool");
        }
        if read
            .args
            .get("cloudId")
            .is_some_and(|id| id != &profile.cloud_id)
            || (!matches!(
                read.tool.as_str(),
                "getAccessibleAtlassianResources" | "atlassianUserInfo"
            ) && read.args["cloudId"] != profile.cloud_id)
        {
            bail!("Jira read evidence belongs to a different or unspecified cloud");
        }
        let raw = &read.result;
        if !raw.is_object()
            || raw
                .get("isError")
                .is_some_and(|v| v.as_bool() != Some(false))
            || !raw["error"].is_null()
            || (raw.get("structuredContent").is_none() && !raw["content"].is_array())
        {
            bail!("evidence must contain a successful raw MCP tool result");
        }
        let mut payloads: Vec<Value> = raw["content"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|block| block["type"] == "text")
            .filter_map(|block| {
                block["text"]
                    .as_str()
                    .and_then(|s| serde_json::from_str(s).ok())
            })
            .collect();
        payloads.extend(
            raw.get("structuredContent")
                .filter(|v| !v.is_null())
                .cloned(),
        );
        reads.push(Read {
            tool: &read.tool,
            args: &read.args,
            payloads,
        });
    }
    for read in &reads {
        for field in ["projectKey", "projectIdOrKey", "projectId", "project"] {
            if read
                .args
                .get(field)
                .is_some_and(|v| !project(v, profile, &reads))
            {
                bail!("Jira read arguments target a different or unresolved project");
            }
        }
    }
    Ok(reads)
}

// Only server envelopes are traversed, never descriptions, bodies or custom fields.
fn nodes(value: &Value) -> Vec<&Value> {
    let mut out = Vec::new();
    match value {
        Value::Array(values) => out.extend(values.iter().flat_map(nodes)),
        Value::Object(map) => {
            out.push(value);
            for key in [
                "data",
                "result",
                "results",
                "values",
                "issue",
                "issues",
                "projects",
                "issueTypes",
                "statuses",
                "comments",
            ] {
                if let Some(value) = map.get(key) {
                    out.extend(nodes(value));
                }
            }
        }
        _ => {}
    }
    out
}
fn objects<'a>(read: &'a Read<'_>) -> impl Iterator<Item = &'a Value> {
    read.payloads.iter().flat_map(nodes)
}
fn scalar(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::to_owned)
        .or_else(|| value.as_u64().map(|id| id.to_string()))
}
fn named<'a>(
    value: &Value,
    field: &str,
    expected: &str,
    metadata: impl Iterator<Item = &'a Value>,
) -> bool {
    let name = value.get(field).and_then(Value::as_str);
    if name.is_some_and(|name| name != expected) {
        return false;
    }
    let Some(id) = scalar(value).or_else(|| scalar(&value["id"])) else {
        return name == Some(expected);
    };
    if id == expected {
        return true;
    }
    let names: BTreeSet<_> = metadata
        .filter(|v| scalar(&v["id"]).as_ref() == Some(&id))
        .filter_map(|v| v[field].as_str())
        .collect();
    if names.is_empty() {
        name == Some(expected)
    } else {
        names == BTreeSet::from([expected])
    }
}
fn project(value: &Value, profile: &Profile, reads: &[Read<'_>]) -> bool {
    named(
        value,
        "key",
        &profile.project_key,
        reads
            .iter()
            .filter(|r| matches!(r.tool, "listJiraProjects" | "getVisibleJiraProjects"))
            .flat_map(objects),
    )
}
fn project_scoped(read: &Read<'_>, profile: &Profile, reads: &[Read<'_>]) -> bool {
    ["projectKey", "projectIdOrKey", "projectId", "project"]
        .iter()
        .any(|field| {
            read.args
                .get(*field)
                .is_some_and(|v| project(v, profile, reads))
        })
}
fn issue_type(value: &Value, profile: &Profile, kind: &str, reads: &[Read<'_>]) -> bool {
    let expected = if kind == "parent" {
        &profile.parent_type
    } else {
        &profile.child_type
    };
    named(
        value,
        "name",
        expected,
        reads
            .iter()
            .filter(|r| {
                matches!(
                    r.tool,
                    "listJiraProjectIssueTypesMetadata" | "getJiraProjectIssueTypesMetadata"
                ) && project_scoped(r, profile, reads)
            })
            .flat_map(objects),
    )
}
fn marker_valid(marker: &str) -> Result<()> {
    if marker.is_empty() || marker.chars().any(char::is_whitespace) {
        bail!("publication marker must be nonempty and contain no whitespace");
    }
    Ok(())
}
fn key_valid(profile: &Profile, key: &str) -> Result<()> {
    let number = key.strip_prefix(&format!("{}-", profile.project_key));
    if !number.is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())) {
        bail!("Jira issue key does not belong to the reviewed project");
    }
    Ok(())
}
fn bound_valid(profile: &Profile, binding: &Binding, marker: &str) -> Result<()> {
    key_valid(profile, &binding.key)?;
    marker_valid(marker)?;
    if !matches!(binding.kind.as_str(), "parent" | "child") {
        bail!("unknown Jira binding kind");
    }
    Ok(())
}
const ISSUE_ARGS: [&str; 3] = ["issueIdOrKey", "issueKey", "issueId"];
fn reference(value: &Value, key: &str, reads: &[Read<'_>]) -> bool {
    if let Some(found) = value.get("key") {
        return found == key;
    }
    let Some(id) = scalar(value).or_else(|| scalar(&value["id"])) else {
        return false;
    };
    id == key
        || reads
            .iter()
            .filter(|r| {
                r.tool == "getJiraIssue" && ISSUE_ARGS.iter().any(|field| r.args[*field] == key)
            })
            .flat_map(objects)
            .any(|v| {
                v["key"] == key && v["fields"].is_object() && scalar(&v["id"]).as_ref() == Some(&id)
            })
}
fn targets(read: &Read<'_>, key: &str, reads: &[Read<'_>]) -> bool {
    let values: Vec<_> = ISSUE_ARGS
        .iter()
        .filter_map(|field| read.args.get(*field))
        .collect();
    !values.is_empty() && values.iter().all(|v| reference(v, key, reads))
}
fn merge(target: &mut Value, incoming: &Value) -> Result<()> {
    match (target, incoming) {
        (Value::Object(target), Value::Object(incoming)) => {
            for (key, value) in incoming {
                if let Some(old) = target.get_mut(key) {
                    merge(old, value)?;
                } else {
                    target.insert(key.clone(), value.clone());
                }
            }
        }
        (old, new) if old == new || scalar(old).zip(scalar(new)).is_some_and(|(a, b)| a == b) => {}
        _ => bail!("contradictory Jira readback representations; request an unambiguous full read"),
    }
    Ok(())
}
fn issue_facts(
    read: &Read<'_>,
    reads: &[Read<'_>],
    fallback: Option<&str>,
    marker: Option<&str>,
) -> Result<BTreeMap<String, Value>> {
    let mut found = BTreeMap::new();
    for issue in objects(read).filter(|v| v["fields"].is_object() || v["status"].is_object()) {
        let key = issue["key"]
            .as_str()
            .or(fallback)
            .or_else(|| {
                ISSUE_ARGS
                    .iter()
                    .filter_map(|field| read.args[*field].as_str())
                    .find(|s| s.contains('-'))
            })
            .context("issue readback needs an exact issue key")?;
        if read.tool == "getJiraIssue" {
            let values: Vec<_> = ISSUE_ARGS
                .iter()
                .filter_map(|field| read.args.get(*field))
                .collect();
            if values.is_empty()
                || !values.iter().all(|v| {
                    reference(v, key, reads)
                        || scalar(v).is_some_and(|id| scalar(&issue["id"]).as_ref() == Some(&id))
                })
            {
                bail!("issue readback does not match its requested key or ID");
            }
        }
        let facts = found.entry(key.to_owned()).or_insert_with(|| json!({}));
        for source in [issue.get("fields"), Some(issue)].into_iter().flatten() {
            for field in ["project", "issuetype", "parent", "labels", "status"] {
                if let Some(value) = source.get(field) {
                    if field == "labels" {
                        if let Some(marker) = marker {
                            let present = value
                                .as_array()
                                .is_some_and(|v| v.iter().any(|v| v == marker));
                            merge(facts, &json!({field:present}))?;
                        }
                    } else {
                        merge(facts, &json!({field:value}))?;
                    }
                }
            }
        }
    }
    Ok(found)
}
fn parent_requested(args: &Value) -> bool {
    let fields: Vec<_> = match args.get("fields") {
        Some(Value::Array(fields)) => fields.iter().filter_map(Value::as_str).collect(),
        Some(Value::String(fields)) => fields.split(',').map(str::trim).collect(),
        None | Some(Value::Null) => return args["view"] == "full",
        _ => return false,
    };
    !fields.contains(&"-parent") && fields.iter().any(|f| matches!(*f, "parent" | "*all"))
}
fn check_identity(
    profile: &Profile,
    key: &str,
    kind: &str,
    fields: &Value,
    reads: &[Read<'_>],
) -> Result<()> {
    key_valid(profile, key)?;
    if fields
        .get("project")
        .is_some_and(|v| !project(v, profile, reads))
        || fields
            .get("issuetype")
            .is_some_and(|v| !issue_type(v, profile, kind, reads))
    {
        bail!("Jira issue readback has a different or unresolved project or issue type");
    }
    Ok(())
}

/// Bind exactly one marked issue with actual project, type and parent readback.
/// Create acknowledgements, narration and JSON embedded in descriptions do not qualify.
pub fn binding(
    profile: &Profile,
    marker: &str,
    parent: Option<&Binding>,
    evidence: &[ReadEvidence],
) -> Result<Binding> {
    marker_valid(marker)?;
    if let Some(parent) = parent {
        key_valid(profile, &parent.key)?;
    }
    let reads = reads(profile, evidence)?;
    let kind = if parent.is_some() { "child" } else { "parent" };
    let mut latest = BTreeMap::new();
    for read in reads
        .iter()
        .filter(|r| matches!(r.tool, "getJiraIssue" | "searchJiraIssuesUsingJql"))
    {
        for (key, fields) in issue_facts(read, &reads, None, Some(marker))? {
            latest.insert(key, (fields, parent_requested(read.args)));
        }
    }
    let mut keys = Vec::new();
    for (key, (fields, parent_read)) in latest {
        if fields["labels"] != true {
            continue;
        }
        check_identity(profile, &key, kind, &fields, &reads)?;
        if fields.get("project").is_none() || fields.get("issuetype").is_none() {
            bail!("read back the marked issue's project and issue type");
        }
        match (parent, fields.get("parent").filter(|v| !v.is_null())) {
            (None, None) if fields.get("parent").is_some() || parent_read => {}
            (Some(parent), Some(value)) if reference(value, &parent.key, &reads) => {}
            _ => {
                bail!("marked issue has a different or unreadable parent; read full parent fields")
            }
        }
        keys.push(key);
    }
    if keys.len() != 1 {
        bail!(
            "expected exactly one marked Jira issue with full identity readback; found {}",
            keys.len()
        );
    }
    Ok(Binding {
        key: keys.remove(0),
        marker: Some(marker.into()),
        kind: kind.into(),
        imported: false,
    })
}

fn text(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.into());
    }
    match value["type"].as_str()? {
        "text" => value["text"].as_str().map(str::to_owned),
        "hardBreak" => Some("\n".into()),
        "doc" | "paragraph" => {
            let parts = value["content"]
                .as_array()?
                .iter()
                .map(text)
                .collect::<Option<Vec<_>>>()?;
            Some(parts.join(if value["type"] == "doc" { "\n\n" } else { "" }))
        }
        _ => None,
    }
}
fn marked_comment(
    binding: &Binding,
    message: &str,
    marker: &str,
    reads: &[Read<'_>],
) -> Result<bool> {
    let expected = format!("{message}\n\n{marker}");
    let mut latest = BTreeMap::new();
    for read in reads
        .iter()
        .filter(|r| r.tool == "listJiraIssueComments" && targets(r, &binding.key, reads))
    {
        let mut observed = BTreeMap::new();
        for payload in &read.payloads {
            for (index, comment) in nodes(payload)
                .into_iter()
                .filter(|v| v.get("body").is_some() || v.get("commentBody").is_some())
                .enumerate()
            {
                let body = observed.entry(index).or_insert_with(|| json!({}));
                if let Some(id) = comment.get("id") {
                    merge(body, &json!({"id":id}))?;
                }
                for value in [comment.get("body"), comment.get("commentBody")]
                    .into_iter()
                    .flatten()
                {
                    merge(
                        body,
                        &json!({"body":text(value).map(Value::String).unwrap_or_else(|| value.clone())}),
                    )?;
                }
            }
        }
        if observed.is_empty()
            && !read
                .payloads
                .iter()
                .any(|v| v.is_array() || nodes(v).iter().any(|n| n["comments"].is_array()))
        {
            bail!("unknown Jira comment readback shape; request the issue's comment bodies");
        }
        for (index, facts) in observed {
            let id = scalar(&facts["id"]).unwrap_or_else(|| format!("index:{index}"));
            latest.insert(id, facts);
        }
    }
    Ok(latest.values().any(|v| v["body"] == expected))
}
/// Check an exact marked comment on the bound key, without claiming any target state.
/// Imported bindings need no local identity label or additional issue-status read.
pub fn comment(
    profile: &Profile,
    binding: &Binding,
    message: &str,
    marker: &str,
    evidence: &[ReadEvidence],
) -> Result<bool> {
    bound_valid(profile, binding, marker)?;
    marked_comment(binding, message, marker, &reads(profile, evidence)?)
}

/// Active/done require the latest getJiraIssue status to match the reviewed target
/// or equivalent, plus an exact marked comment. Other states are comment-only.
pub fn progress(
    profile: &Profile,
    binding: &Binding,
    state: &str,
    message: &str,
    marker: &str,
    evidence: &[ReadEvidence],
) -> Result<bool> {
    if !matches!(state, "active" | "done") {
        return comment(profile, binding, message, marker, evidence);
    }
    bound_valid(profile, binding, marker)?;
    let reads = reads(profile, evidence)?;
    let rules = if binding.kind == "parent" {
        profile.parent_states.as_ref().unwrap_or(&profile.states)
    } else {
        &profile.states
    };
    let rule = rules
        .get(state)
        .context("no reviewed Jira target status for progress state")?;
    let mut latest = None;
    for read in reads
        .iter()
        .filter(|r| r.tool == "getJiraIssue" && targets(r, &binding.key, &reads))
    {
        latest = Some(
            issue_facts(read, &reads, Some(&binding.key), binding.marker.as_deref())?
                .remove(&binding.key)
                .context("unknown issue readback shape; request the bound issue's actual status")?,
        );
    }
    let fields = latest.context("read back the bound issue's actual status; search results and transition acknowledgements are insufficient")?;
    check_identity(profile, &binding.key, &binding.kind, &fields, &reads)?;
    if fields.get("labels").is_some_and(|v| v != true) {
        bail!("bound issue no longer carries its exact local identity label");
    }
    let status = scalar(&fields["status"]["id"])
        .context("unknown issue status shape; request the actual getJiraIssue status ID")?;
    Ok((status == rule.target || rule.equivalent.contains(&status))
        && marked_comment(binding, message, marker, &reads)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        serde_json::from_value(json!({
            "schema_version":1,"cloud_id":"site","board_id":1,"project_key":"APP",
            "parent_type":"Epic","child_type":"Task","credential_id":"unused","reviewed":true,
            "efforts":[],"states":{"todo":{"target":"1"},"active":{"target":"2","equivalent":["3"]},"done":{"target":"4"}}
        })).unwrap()
    }
    fn bound() -> Binding {
        Binding {
            key: "APP-1".into(),
            marker: Some("identity".into()),
            kind: "child".into(),
            imported: false,
        }
    }
    fn parent() -> Binding {
        Binding {
            key: "APP-9".into(),
            kind: "parent".into(),
            ..Binding::default()
        }
    }
    fn raw(value: Value) -> Value {
        json!({"structuredContent":value,"content":[{"type":"text","text":value.to_string()}]})
    }
    fn read(tool: &str, args: Value, value: Value) -> ReadEvidence {
        ReadEvidence {
            tool: tool.into(),
            args,
            result: raw(value),
        }
    }
    fn issue() -> Value {
        json!({"id":"100","key":"APP-1","fields":{"project":{"key":"APP","id":"10"},
            "issuetype":{"name":"Task","id":"20"},"parent":{"key":"APP-9"},
            "labels":["identity"],"status":{"id":"2"}}})
    }
    fn issue_read(value: Value) -> ReadEvidence {
        read(
            "getJiraIssue",
            json!({"cloudId":"site","issueIdOrKey":"APP-1"}),
            json!({"data":value}),
        )
    }
    fn comments(body: Value) -> ReadEvidence {
        read(
            "listJiraIssueComments",
            json!({"cloudId":"site","issueIdOrKey":"APP-1"}),
            json!({"data":{"comments":[{"id":"7","body":body}]}}),
        )
    }
    fn comment_read() -> ReadEvidence {
        comments(json!("Started work\n\nevent"))
    }
    fn progress_with(evidence: &[ReadEvidence]) -> Result<bool> {
        progress(
            &profile(),
            &bound(),
            "active",
            "Started work",
            "event",
            evidence,
        )
    }

    #[test]
    fn whitelist_denies_mutations_and_misleading_names() {
        for tool in [
            "createJiraIssue",
            "transitionJiraIssue",
            "getAndDeleteJiraIssue",
            "getUnknownJiraTool",
        ] {
            assert!(!is_read_only_tool(tool));
        }
        assert!(is_read_only_tool("getJiraIssue"));
    }

    #[test]
    fn binding_requires_real_marked_issue_not_create_key_or_description() {
        for value in [
            json!({"key":"APP-1"}),
            json!({"description":issue()}),
            json!({"fields":{"description":issue()}}),
        ] {
            assert!(binding(
                &profile(),
                "identity",
                Some(&parent()),
                &[issue_read(value)]
            )
            .is_err());
        }
        assert_eq!(
            binding(
                &profile(),
                "identity",
                Some(&parent()),
                &[issue_read(issue())]
            )
            .unwrap()
            .key,
            "APP-1"
        );
    }

    #[test]
    fn binding_rejects_wrong_identity_scope_type_and_parent() {
        for (pointer, replacement) in [
            ("/fields/project/key", json!("OTHER")),
            ("/key", json!("OTHER-1")),
            ("/fields/issuetype/name", json!("Bug")),
            ("/fields/parent/key", json!("APP-8")),
            ("/fields/labels", json!(["identity-extra"])),
            ("/fields/parent", Value::Null),
        ] {
            let mut value = issue();
            *value.pointer_mut(pointer).unwrap() = replacement;
            assert!(
                binding(
                    &profile(),
                    "identity",
                    Some(&parent()),
                    &[issue_read(value)]
                )
                .is_err(),
                "{pointer}"
            );
        }
    }

    #[test]
    fn binding_rejects_duplicate_identity_and_unobserved_parent_absence() {
        let mut other = issue();
        other["key"] = json!("APP-2");
        let search = read(
            "searchJiraIssuesUsingJql",
            json!({"cloudId":"site"}),
            json!({"issues":[issue(),other]}),
        );
        assert!(binding(&profile(), "identity", Some(&parent()), &[search]).is_err());
        let mut value = issue();
        value["fields"]["issuetype"] = json!({"name":"Epic"});
        value["fields"].as_object_mut().unwrap().remove("parent");
        let mut evidence = issue_read(value);
        assert!(binding(&profile(), "identity", None, &[evidence.clone()]).is_err());
        evidence.args["fields"] = json!(["*all", "-parent"]);
        assert!(binding(&profile(), "identity", None, &[evidence.clone()]).is_err());
        evidence.args["fields"] = json!(["parent", "project", "issuetype", "labels"]);
        assert_eq!(
            binding(&profile(), "identity", None, &[evidence])
                .unwrap()
                .kind,
            "parent"
        );
    }

    #[test]
    fn binding_resolves_numeric_project_type_and_parent_from_observed_metadata() {
        let projects = read(
            "listJiraProjects",
            json!({"cloudId":"site"}),
            json!({"values":[{"key":"APP","id":10}]}),
        );
        let types = read(
            "getJiraProjectIssueTypesMetadata",
            json!({"cloudId":"site","projectIdOrKey":10}),
            json!({"issueTypes":[{"name":"Task","id":20}]}),
        );
        let parent_read = read(
            "getJiraIssue",
            json!({"cloudId":"site","issueIdOrKey":"APP-9"}),
            json!({"key":"APP-9","id":"109","fields":{}}),
        );
        let mut value = issue();
        value["fields"]["project"] = json!({"id":"10"});
        value["fields"]["issuetype"] = json!({"id":"20"});
        value["fields"]["parent"] = json!({"id":"109"});
        let evidence = vec![projects, types, parent_read, issue_read(value)];
        assert_eq!(
            binding(&profile(), "identity", Some(&parent()), &evidence)
                .unwrap()
                .key,
            "APP-1"
        );
        assert!(binding(&profile(), "identity", Some(&parent()), &evidence[1..]).is_err());
    }

    #[test]
    fn failed_unwrapped_wrong_site_or_mutating_evidence_is_rejected() {
        let mut failed = issue_read(issue());
        failed.result["isError"] = json!(true);
        let mut unwrapped = issue_read(issue());
        unwrapped.result = issue();
        let mut wrong_site = issue_read(issue());
        wrong_site.args["cloudId"] = json!("other");
        let mut malformed_error = issue_read(issue());
        malformed_error.result["isError"] = json!("false");
        let write = read("createJiraIssue", json!({"cloudId":"site"}), issue());
        for evidence in [failed, unwrapped, wrong_site, malformed_error, write] {
            assert!(binding(&profile(), "identity", Some(&parent()), &[evidence]).is_err());
        }
    }

    #[test]
    fn binding_merges_compact_wrappers_but_rejects_contradictions() {
        let mut evidence = issue_read(issue());
        evidence.result["content"] = json!([{"type":"text","text":json!({"result":{"issue":{"key":"APP-1","fields":{"labels":["identity"]}}}}).to_string()}]);
        assert!(binding(&profile(), "identity", Some(&parent()), &[evidence.clone()]).is_ok());
        evidence.result["content"] = json!([{"type":"text","text":json!({"issue":{"key":"APP-1","fields":{"parent":{"key":"APP-8"}}}}).to_string()}]);
        assert!(binding(&profile(), "identity", Some(&parent()), &[evidence]).is_err());
    }

    #[test]
    fn progress_requires_latest_actual_get_status_and_exact_marked_comment() {
        assert!(progress_with(&[comment_read()]).is_err());
        assert!(!progress_with(&[issue_read(issue())]).unwrap());
        assert!(progress_with(&[issue_read(issue()), comment_read()]).unwrap());
        let mut todo = issue();
        todo["fields"]["status"]["id"] = json!("1");
        assert!(!progress_with(&[
            issue_read(issue()),
            comment_read(),
            issue_read(todo.clone())
        ])
        .unwrap());
        assert!(progress_with(&[issue_read(todo), comment_read(), issue_read(issue())]).unwrap());
        let search = read(
            "searchJiraIssuesUsingJql",
            json!({"cloudId":"site"}),
            json!({"issues":[issue()]}),
        );
        assert!(progress_with(&[search, comment_read()]).is_err());
    }

    #[test]
    fn progress_accepts_equivalents_parent_rules_and_imported_unlabelled_bindings() {
        let mut equivalent = issue();
        equivalent["fields"]["status"]["id"] = json!("3");
        assert!(progress_with(&[issue_read(equivalent), comment_read()]).unwrap());
        let mut imported = bound();
        imported.marker = None;
        imported.imported = true;
        assert!(progress(
            &profile(),
            &imported,
            "active",
            "Started work",
            "event",
            &[
                issue_read(json!({"fields":{"status":{"id":"2"}}})),
                comment_read()
            ]
        )
        .unwrap());
        let mut profile = profile();
        profile.parent_states = Some(profile.states.clone());
        profile
            .parent_states
            .as_mut()
            .unwrap()
            .get_mut("active")
            .unwrap()
            .target = "9".into();
        let mut parent = bound();
        parent.kind = "parent".into();
        let status = issue_read(json!({"key":"APP-1","status":{"id":"9"}}));
        assert!(progress(
            &profile,
            &parent,
            "active",
            "Started work",
            "event",
            &[status, comment_read()]
        )
        .unwrap());
    }

    #[test]
    fn progress_rejects_wrong_key_site_and_contradictory_status_representations() {
        let mut wrong_key = issue();
        wrong_key["key"] = json!("APP-2");
        assert!(progress_with(&[issue_read(wrong_key), comment_read()]).is_err());
        let mut wrong_site = issue_read(issue());
        wrong_site.args["cloudId"] = json!("other");
        assert!(progress_with(&[wrong_site, comment_read()]).is_err());
        let mut conflict = issue_read(issue());
        conflict.result["content"] =
            json!([{"type":"text","text":json!({"fields":{"status":{"id":"4"}}}).to_string()}]);
        assert!(progress_with(&[conflict, comment_read()]).is_err());
    }

    #[test]
    fn comments_require_exact_message_and_marker_on_bound_issue() {
        for body in [
            "Started work\n\nevent-extra",
            "Different message\n\nevent",
            "Started work\n\nevent\nextra",
            "event",
        ] {
            assert!(!comment(
                &profile(),
                &bound(),
                "Started work",
                "event",
                &[comments(json!(body))]
            )
            .unwrap());
        }
        let mut wrong = comment_read();
        wrong.args["issueIdOrKey"] = json!("APP-2");
        assert!(!comment(&profile(), &bound(), "Started work", "event", &[wrong]).unwrap());
        assert!(comment(
            &profile(),
            &bound(),
            "Started work",
            "event",
            &[comment_read()]
        )
        .unwrap());
    }

    #[test]
    fn comments_accept_supported_adf_and_reject_conflicting_or_hidden_content() {
        let adf = json!({"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Started work"}]},
            {"type":"paragraph","content":[{"type":"text","text":"event"}]}]});
        assert!(comment(
            &profile(),
            &bound(),
            "Started work",
            "event",
            &[comments(adf.clone())]
        )
        .unwrap());
        let mut hidden = adf;
        hidden["content"]
            .as_array_mut()
            .unwrap()
            .push(json!({"type":"media"}));
        assert!(!comment(
            &profile(),
            &bound(),
            "Started work",
            "event",
            &[comments(hidden)]
        )
        .unwrap());
        let mut conflict = comment_read();
        conflict.result["content"] = json!([{"type":"text","text":json!({"comments":[{"id":"7","body":"Different body"}]}).to_string()}]);
        assert!(comment(&profile(), &bound(), "Started work", "event", &[conflict]).is_err());
    }

    #[test]
    fn blocked_and_other_states_are_comment_only_and_do_not_claim_target_status() {
        assert!(progress(
            &profile(),
            &bound(),
            "blocked",
            "Started work",
            "event",
            &[comment_read()]
        )
        .unwrap());
        assert!(progress(
            &profile(),
            &bound(),
            "todo",
            "Started work",
            "event",
            &[comment_read()]
        )
        .unwrap());
        assert!(progress(
            &profile(),
            &bound(),
            "done",
            "Started work",
            "event",
            &[comment_read()]
        )
        .is_err());
    }

    #[test]
    fn numeric_comment_target_needs_an_observed_bound_issue_id() {
        let mut comment = comment_read();
        comment.args["issueIdOrKey"] = json!("100");
        assert!(!progress_with(&[comment.clone()]).is_ok_and(|v| v));
        assert!(progress_with(&[issue_read(issue()), comment]).unwrap());
    }
    #[test]
    fn latest_get_read_must_supply_status_but_earlier_partial_reads_are_allowed() {
        let partial = issue_read(json!({"fields":{"project":{"key":"APP"}}}));
        assert!(progress_with(&[partial.clone(), issue_read(issue()), comment_read()]).unwrap());
        assert!(progress_with(&[issue_read(issue()), partial, comment_read()]).is_err());
        let mut done = issue();
        done["fields"]["status"]["id"] = json!("4");
        assert!(progress(
            &profile(),
            &bound(),
            "done",
            "Started work",
            "event",
            &[issue_read(done), comment_read()]
        )
        .unwrap());
    }

    #[test]
    fn compact_identity_labels_ignore_unrelated_labels_but_not_missing_identity() {
        let mut evidence = issue_read(issue());
        evidence.result["structuredContent"]["data"]["fields"]["labels"] =
            json!(["other", "identity"]);
        assert!(binding(&profile(), "identity", Some(&parent()), &[evidence.clone()]).is_ok());
        evidence.result["content"] =
            json!([{"type":"text","text":json!({"fields":{"labels":["other"]}}).to_string()}]);
        assert!(binding(&profile(), "identity", Some(&parent()), &[evidence]).is_err());
    }

    #[test]
    fn compact_comments_without_ids_still_reject_contradictory_bodies() {
        let mut evidence = comment_read();
        evidence.result["content"] = json!([{"type":"text","text":json!({"result":{"comments":[{"body":"Started work\n\nevent"}]}}).to_string()}]);
        assert!(comment(
            &profile(),
            &bound(),
            "Started work",
            "event",
            &[evidence.clone()]
        )
        .unwrap());
        evidence.result["content"] = json!([{"type":"text","text":json!({"comments":[{"body":"Different body"}]}).to_string()}]);
        assert!(comment(&profile(), &bound(), "Started work", "event", &[evidence]).is_err());
    }
}
