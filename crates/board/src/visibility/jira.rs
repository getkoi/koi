//! Read-only Jira lookup helpers for explicit imports and reconciliation.
use super::{
    mcp::{objects, ToolClient},
    Profile,
};
use anyhow::{bail, Context, Result};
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
