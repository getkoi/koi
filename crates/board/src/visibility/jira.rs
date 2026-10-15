//! Jira-specific mapping over a provider-independent publication boundary.
use super::{
    mcp::{objects, ToolClient},
    publish::{Adapter, Binding},
    Profile, RemoteError,
};
use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub struct Jira<C> {
    pub client: C,
    pub base: Profile,
    pub profile: Profile,
}
impl<C: ToolClient> Jira<C> {
    pub fn new(client: C, profile: Profile) -> Self {
        Self {
            client,
            base: profile.clone(),
            profile,
        }
    }
    pub async fn call(&mut self, name: &str, mut args: Value) -> Result<Value> {
        args.as_object_mut()
            .context("tool arguments must be an object")?
            .insert("cloudId".into(), self.profile.cloud_id.clone().into());
        self.client.call(name, args).await
    }
    pub async fn pages(&mut self, name: &str, mut args: Value) -> Result<Value> {
        let mut pages = vec![];
        let mut seen = BTreeSet::new();
        loop {
            let data = self.call(name, args.clone()).await?;
            let token = objects(&data)
                .into_iter()
                .find(|o| o["nextPageToken"].is_string() && o["isLast"] != true)
                .and_then(|o| o["nextPageToken"].as_str())
                .map(str::to_owned);
            let next_start = objects(&data)
                .into_iter()
                .find(|o| o["startAt"].is_number() && o["total"].is_number())
                .filter(|o| o["isLast"] != true)
                .and_then(|o| {
                    let start = o["startAt"].as_u64()?;
                    let size = o["maxResults"].as_u64().unwrap_or(50);
                    (start + size < o["total"].as_u64()?).then_some((start, size))
                });
            pages.push(data);
            if let Some(token) = token {
                if !seen.insert(format!("token:{token}")) {
                    bail!("Jira pagination did not advance");
                }
                args["nextPageToken"] = token.into();
            } else if let Some((start, size)) = next_start {
                if size == 0 || !seen.insert(format!("start:{start}")) {
                    bail!("Jira pagination did not advance");
                }
                args["startAt"] = (start + size).into();
            } else {
                break;
            }
        }
        Ok(Value::Array(pages))
    }
    pub async fn search(&mut self, marker: &str) -> Result<Option<Value>> {
        let value=self.pages("searchJiraIssuesUsingJql",json!({"jql":format!("project = \"{}\" AND labels = \"{marker}\"",self.profile.project_key),"maxResults":100})).await?;
        let matches: Vec<_> = objects(&value)
            .into_iter()
            .filter(|o| o["key"].is_string() && o["fields"].is_object())
            .collect();
        if matches.len() > 1 {
            bail!("multiple Jira issues carry the same local identity; review required");
        }
        Ok(matches.first().map(|o| (*o).clone()))
    }
    async fn transition_id(
        &mut self,
        transitions: &Value,
        target: &str,
        kind: &str,
    ) -> Result<Option<String>> {
        let candidates: Vec<_> = objects(transitions)
            .into_iter()
            .filter(|o| o["id"].is_string() && o["to"].is_object() && o["isAvailable"] != false)
            .collect();
        let direct: Vec<_> = candidates
            .iter()
            .filter(|o| o["to"]["id"].as_str() == Some(target))
            .collect();
        if !direct.is_empty() {
            return Ok(
                (direct.len() == 1).then(|| direct[0]["id"].as_str().unwrap_or_default().into())
            );
        }
        if !candidates
            .iter()
            .any(|o| o["to"]["id"].is_null() && o["to"]["name"].is_string())
        {
            return Ok(None);
        }
        // MCP may omit destination IDs. Resolve names within this issue type's
        // project workflow, and refuse names that identify more than one status.
        let issue_type = if kind == "parent" {
            &self.profile.parent_type
        } else {
            &self.profile.child_type
        };
        let metadata = self
            .call(
                "listJiraStatuses",
                json!({
                    "mode":"project", "projectKey":self.profile.project_key, "issueType":issue_type
                }),
            )
            .await?;
        let statuses: Vec<_> = objects(&metadata)
            .into_iter()
            .filter_map(|o| o["statuses"].as_array())
            .flatten()
            .collect();
        let Some(name) = statuses
            .iter()
            .find(|o| o["id"].as_str() == Some(target))
            .and_then(|o| o["name"].as_str())
        else {
            return Ok(None);
        };
        let same_name: BTreeSet<_> = statuses
            .iter()
            .filter(|o| o["name"] == name)
            .filter_map(|o| o["id"].as_str())
            .collect();
        if same_name.len() != 1 {
            return Ok(None);
        }
        let matching: Vec<_> = candidates
            .iter()
            .filter(|o| o["to"]["id"].is_null() && o["to"]["name"] == name)
            .collect();
        Ok((matching.len() == 1).then(|| matching[0]["id"].as_str().unwrap_or_default().into()))
    }
}
#[async_trait]
impl<C: ToolClient> Adapter for Jira<C> {
    fn configure(&mut self, effort: &str) -> Result<()> {
        self.profile = self.base.for_effort(effort)?;
        Ok(())
    }
    async fn ensure(
        &mut self,
        identity: &str,
        title: &str,
        description: &str,
        parent: Option<&Binding>,
        allow_create: bool,
    ) -> Result<Binding> {
        let marker = format!("koi-{}", &super::hash(identity)[..24]);
        let kind = if parent.is_some() { "child" } else { "parent" };
        if let Some(issue) = self.search(&marker).await? {
            return Ok(Binding {
                key: issue["key"].as_str().context("issue key")?.into(),
                marker: Some(marker),
                kind: kind.into(),
                imported: false,
            });
        }
        if !allow_create {
            return Err(RemoteError::new(
                "previous creation is uncertain; matching identity not found yet; review required",
                true,
            )
            .into());
        }
        let mut fields = self
            .profile
            .required_fields
            .get(kind)
            .cloned()
            .unwrap_or_default();
        let mut labels = fields
            .get("labels")
            .map(|v| serde_json::from_value::<Vec<String>>(v.clone()))
            .transpose()?
            .unwrap_or_default();
        if !labels.contains(&marker) {
            labels.push(marker.clone());
        }
        fields.insert("labels".into(), json!(labels));
        let issue_type = if parent.is_some() {
            &self.profile.child_type
        } else {
            &self.profile.parent_type
        };
        let mut args = json!({"projectKey":self.profile.project_key,"issueType":issue_type,"summary":title,"description":format!("{description}\n\nLocal identity: {marker}"),"additional_fields":fields});
        if let Some(parent) = parent {
            args["parent"] = parent.key.clone().into();
        }
        let result = self.call("createJiraIssue", args).await?;
        let key = objects(&result)
            .into_iter()
            .find_map(|o| o["key"].as_str())
            .ok_or_else(|| {
                RemoteError::new(
                    "created issue response has no key; reconcile before retry",
                    true,
                )
            })?;
        Ok(Binding {
            key: key.into(),
            marker: Some(marker),
            kind: kind.into(),
            imported: false,
        })
    }
    async fn progress(
        &mut self,
        binding: &Binding,
        state: &str,
        message: &str,
        marker: &str,
    ) -> Result<String> {
        let issue = self
            .call(
                "getJiraIssue",
                json!({"issueIdOrKey":binding.key,"view":"full","fields":["status"]}),
            )
            .await?;
        let current = objects(&issue).into_iter().find_map(|o| {
            o.get("status")
                .and_then(|v| v.get("id"))
                .and_then(Value::as_str)
        });
        let rules = if binding.kind == "parent" {
            self.profile
                .parent_states
                .as_ref()
                .unwrap_or(&self.profile.states)
        } else {
            &self.profile.states
        };
        let mapping = rules.get(state).cloned();
        let mut transition_message = "";
        if let Some(rule) = mapping.filter(|_| matches!(state, "active" | "done")) {
            let equivalent =
                current.is_some_and(|s| s == rule.target || rule.equivalent.iter().any(|v| v == s));
            if !equivalent {
                if !current.is_some_and(|s| rule.from.iter().any(|v| v == s)) {
                    transition_message =
                        "\nStatus changed outside the reviewed mapping; transition needs review.";
                } else {
                    let transitions = self
                        .call(
                            "listJiraIssueTransitions",
                            json!({"issueIdOrKey":binding.key}),
                        )
                        .await?;
                    let transition = self
                        .transition_id(&transitions, &rule.target, &binding.kind)
                        .await?;
                    if let Some(id) = transition {
                        self.call(
                            "transitionJiraIssue",
                            json!({"issueIdOrKey":binding.key,"transitionId":id}),
                        )
                        .await?;
                        let updated = self
                            .call(
                                "getJiraIssue",
                                json!({
                                    "issueIdOrKey":binding.key,"view":"full","fields":["status"]
                                }),
                            )
                            .await?;
                        if !objects(&updated)
                            .iter()
                            .any(|o| o["status"]["id"].as_str() == Some(&rule.target))
                        {
                            transition_message = "\nTransition did not reach the reviewed status; transition needs review.";
                        }
                    } else {
                        transition_message =
                            "\nReviewed transition unavailable; transition needs review.";
                    }
                }
            }
        }
        let comments = self
            .pages(
                "listJiraIssueComments",
                json!({"issueIdOrKey":binding.key,"maxResults":20,"view":"full"}),
            )
            .await?;
        if !serde_json::to_string(&comments)?.contains(marker) {
            self.call("addOrEditJiraIssueComment",json!({"issueIdOrKey":binding.key,"commentBody":format!("{message}{transition_message}\n\n{marker}")})).await?;
        }
        Ok(if transition_message.is_empty() {
            "delivered"
        } else {
            "review"
        }
        .into())
    }
}
