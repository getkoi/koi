//! Read-only Jira connection preparation for agents and the interactive CLI.
use super::{
    hash,
    jira::Jira,
    mcp::{objects, ToolClient},
    Profile, Rule,
};
use crate::board::Board;
use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub board_url: String,
    #[serde(default)]
    pub answers: BTreeMap<String, Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Question {
    pub key: String,
    pub prompt: String,
    pub choices: Vec<Value>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Preparation {
    pub schema_version: u32,
    pub project_id: String,
    pub board_revision: u64,
    pub previous_profile: String,
    pub request: Request,
    pub summary: Vec<String>,
    pub questions: Vec<Question>,
    pub profile: Option<Profile>,
    pub approval_hash: String,
}
impl Preparation {
    pub fn fingerprint(&self) -> Result<String> {
        let mut value = serde_json::to_value(self)?;
        value
            .as_object_mut()
            .context("preparation object")?
            .remove("approval_hash");
        Ok(hash(serde_json::to_vec(&value)?))
    }
    pub fn verify(&self, b: &Board, previous: Option<&Profile>, approved: &str) -> Result<()> {
        if self.schema_version != 1
            || approved != self.approval_hash
            || approved != self.fingerprint()?
        {
            bail!("Jira preparation changed; prepare again and review the new summary");
        }
        if b.project_id != self.project_id
            || b.revision != self.board_revision
            || profile_hash(previous)? != self.previous_profile
        {
            bail!("board or Jira configuration changed during review; prepare again and renew approval");
        }
        if !self.questions.is_empty() || self.profile.is_none() {
            bail!("answer the unresolved setup questions before approving publication");
        }
        Ok(())
    }
    fn finish(mut self, profile: Option<Profile>) -> Result<Self> {
        self.profile = profile;
        self.approval_hash = self.fingerprint()?;
        Ok(self)
    }
    fn choose(
        &mut self,
        key: &str,
        prompt: &str,
        choices: Vec<Value>,
        recommended: Option<Value>,
    ) -> Option<Value> {
        if let Some(answer) = self.request.answers.get(key) {
            if choices.is_empty() || choices.iter().any(|c| c["value"] == *answer) {
                return Some(answer.clone());
            }
        } else if let Some(value) = recommended {
            if choices.is_empty() || choices.iter().any(|c| c["value"] == value) {
                return Some(value);
            }
        } else if choices.len() == 1 {
            return Some(choices[0]["value"].clone());
        }
        self.questions.push(Question {
            key: key.into(),
            prompt: prompt.into(),
            choices,
        });
        None
    }
}
pub fn profile_hash(profile: Option<&Profile>) -> Result<String> {
    Ok(hash(serde_json::to_vec(&profile)?))
}
fn identity(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::to_owned)
        .or_else(|| value.as_u64().map(|n| n.to_string()))
}
fn choice(label: impl Into<String>, value: Value) -> Value {
    json!({"label":label.into(),"value":value})
}
fn named(items: &[Value]) -> Vec<Value> {
    items
        .iter()
        .filter_map(|v| Some(choice(v["name"].as_str()?, identity(&v["id"])?.into())))
        .collect()
}
fn preferred_type(types: &[Value], name: &str) -> Option<Value> {
    let matches: Vec<_> = types
        .iter()
        .filter(|v| {
            v["name"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case(name))
        })
        .collect();
    (matches.len() == 1)
        .then(|| identity(&matches[0]["id"]).map(Value::String))
        .flatten()
}
fn types_from(data: &Value) -> Vec<Value> {
    objects(data)
        .into_iter()
        .filter(|v| {
            v["name"].is_string() && v["subtask"].is_boolean() && identity(&v["id"]).is_some()
        })
        .cloned()
        .collect()
}
fn epic(value: &Value) -> bool {
    value["hierarchyLevel"].as_i64().unwrap_or_else(|| {
        if value["name"]
            .as_str()
            .is_some_and(|s| s.eq_ignore_ascii_case("epic"))
        {
            1
        } else {
            0
        }
    }) > 0
}

fn field_value(schema: &Value, value: &Value) -> Value {
    if schema["type"] == "array" {
        let item_schema = json!({"type":schema["items"]});
        let values = value
            .as_array()
            .cloned()
            .unwrap_or_else(|| vec![value.clone()]);
        return Value::Array(
            values
                .iter()
                .map(|v| field_value(&item_schema, v))
                .collect(),
        );
    }
    if let Some(account) = value["accountId"].as_str() {
        json!({"accountId":account})
    } else if let Some(id) = identity(&value["id"]) {
        json!({"id":id})
    } else {
        value.clone()
    }
}

fn simple_project_filter(jql: &str, key: &str, project_id: &str) -> bool {
    let compact: String = jql
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '\'' && *c != '"')
        .collect();
    let predicate = compact.split("orderby").next().unwrap_or(&compact);
    predicate == format!("project={}", key.to_ascii_lowercase())
        || (!project_id.is_empty() && predicate == format!("project={project_id}"))
}

pub struct BoardLink {
    pub site: String,
    pub board_id: u64,
    pub project_key: Option<String>,
}
impl BoardLink {
    pub fn parse(value: &str) -> Result<Self> {
        let url = reqwest::Url::parse(value).context("paste the Jira board's HTTPS URL")?;
        if url.scheme() != "https"
            || !url
                .host_str()
                .is_some_and(|h| h.ends_with(".atlassian.net"))
            || !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
        {
            bail!("use an HTTPS Jira Cloud board URL without credentials or a custom port");
        }
        let parts: Vec<_> = url.path_segments().into_iter().flatten().collect();
        let board = parts
            .windows(2)
            .find(|w| w[0] == "boards")
            .map(|w| w[1].to_owned())
            .or_else(|| {
                url.query_pairs()
                    .find(|(k, _)| k == "rapidView")
                    .map(|(_, v)| v.into_owned())
            });
        let board_id = board
            .context("board URL must contain /boards/NUMBER or rapidView=NUMBER")?
            .parse::<u64>()
            .context("invalid Jira board number")?;
        let project_key = parts
            .windows(2)
            .find(|w| w[0] == "projects")
            .map(|w| w[1].to_owned());
        Ok(Self {
            site: url.origin().ascii_serialization(),
            board_id,
            project_key,
        })
    }
}

/// Only reads Jira metadata; no profile, card, receipt or remote issue is written.
pub async fn prepare<C: ToolClient>(
    client: C,
    sites: &Value,
    b: &Board,
    previous: Option<&Profile>,
    request: Request,
    credential_id: &str,
) -> Result<Preparation> {
    let effort = b.active()?;
    if effort.cards.is_empty() {
        bail!("accept the backlog before preparing Jira publication");
    }
    let link = BoardLink::parse(&request.board_url)?;
    let site = objects(sites)
        .into_iter()
        .find(|v| {
            v["url"]
                .as_str()
                .is_some_and(|s| s.trim_end_matches('/') == link.site)
                && v["id"].is_string()
        })
        .context("board belongs to a site unavailable to this login; sign in to that site first")?;
    let cloud = site["id"].as_str().context("site identity")?;
    if previous.is_some_and(|p| {
        p.cloud_id != cloud || identity(&p.board_id) != Some(link.board_id.to_string())
    }) {
        bail!("existing Jira destination differs; reconcile its bindings before changing boards");
    }
    let mut draft = Preparation {
        schema_version: 1,
        project_id: b.project_id.clone(),
        board_revision: b.revision,
        previous_profile: profile_hash(previous)?,
        request,
        summary: vec![],
        questions: vec![],
        profile: None,
        approval_hash: String::new(),
    };
    let mut profile = previous.cloned().unwrap_or_else(|| Profile {
        schema_version: 1,
        cloud_id: cloud.into(),
        board_id: link.board_id.into(),
        project_key: String::new(),
        parent_type: String::new(),
        child_type: String::new(),
        states: BTreeMap::new(),
        parent_states: None,
        efforts: vec![],
        credential_id: credential_id.into(),
        reviewed: false,
        required_fields: BTreeMap::new(),
        metadata_args: BTreeMap::new(),
        effort_settings: BTreeMap::new(),
        extra: BTreeMap::new(),
    });
    let mut jira = Jira::new(client, profile.clone());
    let config = jira
        .call("getJiraBoardConfig", json!({"boardId":link.board_id}))
        .await?;
    let board_name = objects(&config)
        .into_iter()
        .find(|v| identity(&v["id"]) == Some(link.board_id.to_string()))
        .and_then(|v| v["name"].as_str())
        .unwrap_or("Selected board");
    draft
        .summary
        .push(format!("Board: {board_name} ({})", draft.request.board_url));
    draft.summary.push(format!("Effort: {}", effort.title));
    let hinted_project = previous
        .map(|p| p.project_key.clone())
        .or(link.project_key)
        .or_else(|| {
            objects(&config)
                .into_iter()
                .find_map(|v| v["projectKey"].as_str().map(str::to_owned))
        });
    let projects = jira
        .pages("listJiraProjects", json!({"action":"create"}))
        .await?;
    let projects: Vec<_> = objects(&projects)
        .into_iter()
        .filter(|v| v["key"].is_string() && v["name"].is_string())
        .collect();
    if projects.is_empty() {
        bail!("Jira returned no projects available for issue creation");
    }
    let choices = projects
        .iter()
        .map(|p| {
            choice(
                format!(
                    "{} ({})",
                    p["name"].as_str().unwrap_or_default(),
                    p["key"].as_str().unwrap_or_default()
                ),
                p["key"].clone(),
            )
        })
        .collect();
    let Some(project) = draft.choose(
        "project_key",
        "Which Jira project should receive this effort?",
        choices,
        hinted_project.map(Value::String),
    ) else {
        return draft.finish(None);
    };
    let project = project
        .as_str()
        .context("project key must be a string")?
        .to_owned();
    let project_id = projects
        .iter()
        .find(|p| p["key"] == project)
        .and_then(|p| identity(&p["id"]))
        .unwrap_or_default();
    if previous.is_some_and(|p| p.project_key != project) {
        bail!("existing Jira project differs; reconcile its bindings before changing projects");
    }
    profile.project_key = project.clone();
    jira.profile.project_key = project.clone();
    draft.summary.push(format!("Project: {project}"));
    let metadata = jira
        .pages(
            "listJiraProjectIssueTypesMetadata",
            json!({"projectIdOrKey":project}),
        )
        .await?;
    let types = types_from(&metadata);
    let supports_epics =
        types.iter().any(epic) && types.iter().any(|t| !epic(t) && t["subtask"] == false);
    let supports_subtasks = types.iter().any(|t| !epic(t) && t["subtask"] == false)
        && types.iter().any(|t| t["subtask"] == true);
    let old = previous.map(|p| p.for_effort(&effort.id)).transpose()?;
    let recommended = old
        .as_ref()
        .and_then(|p| p.extra.get("hierarchy_mode"))
        .cloned()
        .or_else(|| {
            if supports_epics && (effort.cards.len() > 1 || !supports_subtasks) {
                Some(json!("epic_tasks"))
            } else if supports_subtasks {
                Some(json!("issue_subtasks"))
            } else {
                None
            }
        });
    let choices: Vec<_> = [
        (supports_epics, "Epic with tasks", "epic_tasks"),
        (supports_subtasks, "Issue with subtasks", "issue_subtasks"),
    ]
    .into_iter()
    .filter(|(available, _, _)| *available)
    .map(|(_, label, value)| choice(label, json!(value)))
    .collect();
    if choices.is_empty() {
        bail!("Jira project supports neither an epic with tasks nor an issue with subtasks");
    }
    let Some(mode) = draft.choose(
        "hierarchy",
        "Which hierarchy should represent this effort?",
        choices,
        recommended,
    ) else {
        return draft.finish(None);
    };
    let is_epic = mode == "epic_tasks";
    draft.summary.push(format!(
        "Hierarchy: {} for {} accepted cards.",
        if is_epic {
            "one epic with tasks"
        } else {
            "one issue with subtasks"
        },
        effort.cards.len()
    ));
    let user = jira.call("getJiraCurrentUser", json!({})).await;
    let reporter = user
        .as_ref()
        .ok()
        .and_then(|v| objects(v).into_iter().find(|v| v["accountId"].is_string()))
        .cloned();
    let board_ids: Vec<String> = objects(&config)
        .into_iter()
        .filter_map(|v| v["statuses"].as_array())
        .flatten()
        .filter_map(|v| identity(&v["id"]))
        .collect();
    let mut effective = profile.clone();
    let mut settings = previous
        .and_then(|p| p.effort_settings.get(&effort.id))
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let mut fields_by_kind = BTreeMap::new();
    for kind in ["parent", "child"] {
        let candidates: Vec<_> = types
            .iter()
            .filter(|t| {
                if kind == "parent" {
                    t["subtask"] == false && epic(t) == is_epic
                } else {
                    t["subtask"] == !is_epic && !epic(t)
                }
            })
            .cloned()
            .collect();
        let old_type = old.as_ref().map(|p| {
            if kind == "parent" {
                p.parent_type.as_str()
            } else {
                p.child_type.as_str()
            }
        });
        let preferred = old_type
            .and_then(|n| preferred_type(&candidates, n))
            .or_else(|| {
                preferred_type(
                    &candidates,
                    if kind == "parent" && is_epic {
                        "Epic"
                    } else {
                        "Task"
                    },
                )
            });
        let Some(type_id) = draft.choose(
            &format!("{kind}_type"),
            &format!("Which work type should be used for the {kind}?"),
            named(&candidates),
            preferred,
        ) else {
            continue;
        };
        let ty = candidates
            .iter()
            .find(|v| identity(&v["id"]).as_deref() == type_id.as_str())
            .context("selected work type unavailable")?;
        let name = ty["name"].as_str().context("work type name")?;
        settings.insert(format!("{kind}_type"), json!(name));
        if kind == "parent" {
            effective.parent_type = name.into();
        } else {
            effective.child_type = name.into();
        }
        let args = json!({"projectIdOrKey":project,"issueTypeId":type_id});
        effective.metadata_args.insert(kind.into(), args.clone());
        let fields = jira.pages("getJiraIssueTypeMetaWithFields", args).await?;
        let mut defaults = old
            .as_ref()
            .and_then(|p| p.required_fields.get(kind))
            .cloned()
            .unwrap_or_default();
        if let Some(extra) = draft.request.answers.get(&format!("{kind}.defaults")) {
            let extra = extra
                .as_object()
                .context("additional field defaults must be an object")?;
            if extra.keys().any(|k| {
                ["summary", "description", "project", "issuetype", "parent"].contains(&k.as_str())
            }) {
                bail!("additional defaults cannot replace managed Jira identity or scope fields");
            }
            defaults.extend(extra.clone());
        }
        for field in objects(&fields) {
            let Some(key) = field["fieldId"].as_str().or_else(|| field["key"].as_str()) else {
                continue;
            };
            if field["required"] != true
                || [
                    "summary",
                    "description",
                    "project",
                    "issuetype",
                    "parent",
                    "labels",
                ]
                .contains(&key)
            {
                continue;
            }
            let field_name = field["name"].as_str().unwrap_or(key);
            let choices = field["allowedValues"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|v| {
                    choice(
                        v["name"]
                            .as_str()
                            .or_else(|| v["value"].as_str())
                            .or_else(|| v["displayName"].as_str())
                            .or_else(|| v.as_str())
                            .unwrap_or("Available value"),
                        field_value(&field["schema"], v),
                    )
                })
                .collect::<Vec<_>>();
            let recommendation = defaults.get(key).cloned().or_else(|| {
                if key == "reporter" {
                    reporter
                        .as_ref()
                        .map(|u| json!({"accountId":u["accountId"]}))
                } else if !field["defaultValue"].is_null() {
                    Some(field["defaultValue"].clone())
                } else {
                    None
                }
            });
            if recommendation.is_none()
                && field["hasDefaultValue"] == true
                && !draft.request.answers.contains_key(&format!("{kind}.{key}"))
            {
                draft
                    .summary
                    .push(format!("{kind} {field_name}: Jira's configured default."));
                continue;
            }
            let recommendation = recommendation.map(|v| field_value(&field["schema"], &v));
            if let Some(value) = draft.choose(
                &format!("{kind}.{key}"),
                &format!("Which {field_name} should {kind} issues use?"),
                choices,
                recommendation,
            ) {
                draft.summary.push(format!(
                    "{kind} {field_name}: {}",
                    if key == "reporter"
                        && reporter
                            .as_ref()
                            .is_some_and(|u| u["accountId"] == value["accountId"])
                    {
                        reporter
                            .as_ref()
                            .and_then(|u| u["displayName"].as_str())
                            .unwrap_or("signed-in Jira user")
                            .to_owned()
                    } else {
                        value.to_string()
                    }
                ));
                if value.is_null()
                    || value.as_str().is_some_and(str::is_empty)
                    || value.as_array().is_some_and(Vec::is_empty)
                {
                    draft.questions.push(Question {
                        key: format!("{kind}.{key}"),
                        prompt: format!("{field_name} is required; provide a nonempty value."),
                        choices: vec![],
                    });
                } else {
                    defaults.insert(key.into(), value);
                }
            }
        }
        fields_by_kind.insert(kind.into(), defaults);
        // Ask Jira to narrow by work type: MCP envelopes need not expose the
        // type's ID on the group, and type/status IDs can overlap.
        let statuses = jira
            .call(
                "listJiraStatuses",
                json!({"mode":"project", "projectKey":project, "issueType":type_id}),
            )
            .await?;
        let type_statuses: BTreeMap<String, Value> = objects(&statuses)
            .into_iter()
            .filter_map(|v| v["statuses"].as_array())
            .flatten()
            .chain(
                objects(&statuses)
                    .into_iter()
                    .filter(|v| v["statusCategory"].is_object()),
            )
            .filter(|s| s["name"].is_string())
            .filter_map(|s| Some((identity(&s["id"])?, s.clone())))
            .collect();
        let mut rules = BTreeMap::new();
        let mut preserved_rules = BTreeSet::new();
        for (state, category) in [
            ("todo", "new"),
            ("active", "indeterminate"),
            ("done", "done"),
        ] {
            let allowed: Vec<_> = board_ids
                .iter()
                .filter_map(|id| type_statuses.get(id))
                .cloned()
                .collect();
            if allowed.is_empty() {
                bail!("Jira returned no board statuses for {kind} work type {name}; check its workflow and board columns before preparing publication");
            }
            let categorized: Vec<_> = allowed
                .iter()
                .filter(|s| s["statusCategory"]["key"] == category)
                .collect();
            let old_rules = old.as_ref().map(|p| {
                if kind == "parent" {
                    p.parent_states.as_ref().unwrap_or(&p.states)
                } else {
                    &p.states
                }
            });
            let old_rule = old_rules.and_then(|r| r.get(state));
            let recommended = old_rule
                .map(|r| json!(r.target))
                .or_else(|| categorized.first().map(|s| s["id"].clone()));
            if recommended.is_none()
                && !draft
                    .request
                    .answers
                    .contains_key(&format!("{kind}.{state}"))
            {
                draft.questions.push(Question { key:format!("{kind}.{state}"),prompt:format!("Which {kind} status represents {state}? Jira did not provide a matching status category."),choices:named(&allowed) });
                continue;
            }
            let Some(target) = draft.choose(
                &format!("{kind}.{state}"),
                &format!("Which {kind} status represents {state}?"),
                named(&allowed),
                recommended,
            ) else {
                continue;
            };
            let target = target
                .as_str()
                .context("status ID must be a string")?
                .to_owned();
            let reusable = old_rule.filter(|r| {
                r.target == target
                    && r.equivalent
                        .iter()
                        .chain(&r.from)
                        .all(|id| type_statuses.contains_key(id) && board_ids.contains(id))
            });
            if reusable.is_some() {
                preserved_rules.insert(state);
            }
            let mut rule = reusable.cloned().unwrap_or_else(|| Rule {
                target: target.clone(),
                equivalent: categorized
                    .iter()
                    .filter_map(|s| identity(&s["id"]))
                    .filter(|id| *id != target)
                    .collect(),
                from: vec![],
            });
            rule.equivalent.sort();
            rules.insert(state.to_owned(), rule);
        }
        for (target, source) in [("active", "todo"), ("done", "active")] {
            let from = rules.get(source).map(|r| {
                std::iter::once(r.target.clone())
                    .chain(r.equivalent.clone())
                    .collect()
            });
            if let (Some(rule), Some(from)) = (rules.get_mut(target), from) {
                if !preserved_rules.contains(target) {
                    rule.from = from;
                }
            }
        }
        for state in ["todo", "active", "done"] {
            let Some(rule) = rules.get(state) else {
                continue;
            };
            let target = &rule.target;
            draft.summary.push(format!(
                "{kind} {state} → {}{}",
                type_statuses[target]["name"].as_str().unwrap_or(target),
                if rule.equivalent.is_empty() {
                    String::new()
                } else {
                    format!(
                        " (also: {})",
                        rule.equivalent
                            .iter()
                            .map(|id| type_statuses[id]["name"].as_str().unwrap_or(id))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            ));
            if state != "todo" {
                draft.summary.push(format!(
                    "{kind} {state} allowed from: {}",
                    if rule.from.is_empty() {
                        "none (automatic transition disabled)".to_owned()
                    } else {
                        rule.from
                            .iter()
                            .map(|id| type_statuses[id]["name"].as_str().unwrap_or(id))
                            .collect::<Vec<_>>()
                            .join(", ")
                    }
                ));
            }
        }
        if kind == "parent" {
            effective.parent_states = Some(rules);
        } else {
            effective.states = rules;
        }
    }
    // Surface custom board filters to the agent instead of asking humans for raw JSON.
    if let Some(filter_id) = objects(&config)
        .into_iter()
        .find_map(|v| v.get("filter").and_then(|f| identity(&f["id"])))
    {
        let filters = jira
            .pages("listJiraFilters", json!({"id":[filter_id]}))
            .await?;
        if let Some(jql) = objects(&filters)
            .into_iter()
            .find_map(|v| v["jql"].as_str())
        {
            draft.summary.push(format!("Board filter: {jql}"));
            if !simple_project_filter(jql, &project, &project_id)
                && draft.request.answers.get("filter_reviewed") != Some(&json!(true))
            {
                draft.questions.push(Question { key:"filter_reviewed".into(), prompt:format!("Check the board filter ({jql}) and supply any parent.defaults/child.defaults needed for published issues to appear, then confirm that check."),choices:vec![choice("Field defaults checked against this board filter",json!(true))] });
            }
        } else {
            bail!("Jira did not return the selected board's filter; check access before preparing publication");
        }
    }
    for (kind, defaults) in &fields_by_kind {
        if !defaults.is_empty() {
            draft.summary.push(format!(
                "{kind} field defaults: {}",
                serde_json::to_string(defaults)?
            ));
        }
    }
    draft.summary.push("Publish the accepted parent and cards, progress comments and reviewed transitions. Later accepted cards publish automatically; draft cards never publish. Done still requires verification.".into());
    if !draft.questions.is_empty() {
        return draft.finish(None);
    }
    effective.required_fields = fields_by_kind;
    effective.extra.insert("hierarchy_mode".into(), mode);
    let value = serde_json::to_value(&effective)?;
    for key in [
        "parent_type",
        "child_type",
        "states",
        "parent_states",
        "required_fields",
        "hierarchy_mode",
    ] {
        settings.insert(key.into(), value[key].clone());
    }
    if previous.is_none() {
        profile = effective.clone();
    }
    profile.metadata_args = effective.metadata_args;
    profile
        .effort_settings
        .insert(effort.id.clone(), settings.into());
    if !profile.efforts.contains(&effort.id) {
        profile.efforts.push(effort.id.clone());
    }
    profile.credential_id = credential_id.into();
    profile.reviewed = true;
    profile.validate()?;
    profile.for_effort(&effort.id)?;
    draft.finish(Some(profile))
}
