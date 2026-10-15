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
        let mut args = json!({"projectKey":self.profile.project_key,"issueTypeName":issue_type,"summary":title,"description":format!("{description}\n\nLocal identity: {marker}"),"additional_fields":fields});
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
            .call("getJiraIssue", json!({"issueIdOrKey":binding.key}))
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
                    let transition = objects(&transitions)
                        .into_iter()
                        .find(|o| {
                            o["to"]["id"].as_str() == Some(&rule.target) && o["id"].is_string()
                        })
                        .and_then(|o| o["id"].as_str());
                    if let Some(id) = transition {
                        self.call(
                            "transitionJiraIssue",
                            json!({"issueIdOrKey":binding.key,"transition":{"id":id}}),
                        )
                        .await?;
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
                json!({"issueIdOrKey":binding.key,"maxResults":100}),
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
