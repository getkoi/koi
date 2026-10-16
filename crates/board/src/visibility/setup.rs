//! Validate an agent-discovered Jira connection and bind approval to its read evidence.
use super::{evidence, hash, mcp::objects, Profile};
use crate::board::Board;
use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_EVIDENCE: usize = 64;
pub const MAX_EVIDENCE_BYTES: usize = 2 * 1024 * 1024;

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
/// The agent proposes configuration using its OAuth-authenticated host MCP.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Candidate {
    pub profile: Option<Profile>,
    #[serde(default)]
    pub summary: Vec<String>,
    #[serde(default)]
    pub questions: Vec<Question>,
}
/// An MCP read reported by the trusted host, not an independent transport audit.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadEvidence {
    pub tool: String,
    pub args: Value,
    pub result: Value,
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
    #[serde(default)]
    pub evidence: Vec<ReadEvidence>,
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
        self.check_approval(approved)?;
        if b.project_id != self.project_id
            || b.revision != self.board_revision
            || profile_hash(previous)? != self.previous_profile
        {
            bail!("board or Jira configuration changed during review; prepare again and renew approval");
        }
        let profile = self.ready()?;
        // Reapply the pure boundary checks even to preparations loaded from disk.
        let rebuilt = prepare(
            b,
            previous,
            self.request.clone(),
            Candidate {
                profile: Some(profile.clone()),
                summary: vec![],
                questions: vec![],
            },
            self.evidence.clone(),
        )?;
        if serde_json::to_value(rebuilt.profile)? != serde_json::to_value(&self.profile)?
            || !self.summary.starts_with(&rebuilt.summary)
        {
            bail!("Jira preparation is not a complete scoped review; prepare again");
        }
        Ok(())
    }
    fn check_approval(&self, approved: &str) -> Result<()> {
        if self.evidence.is_empty() {
            bail!(
                "Jira preparation has no read evidence; prepare again before approving publication"
            );
        }
        if self.schema_version != 1
            || approved != self.approval_hash
            || approved != self.fingerprint()?
        {
            bail!("Jira preparation changed; prepare again and review the new summary");
        }
        Ok(())
    }
    fn ready(&self) -> Result<&Profile> {
        if !self.questions.is_empty() || self.profile.is_none() {
            bail!("answer the unresolved setup questions before approving publication");
        }
        self.profile.as_ref().context("missing Jira candidate")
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

pub struct BoardLink {
    pub site: String,
    pub board_id: u64,
    pub project_key: Option<String>,
}
impl BoardLink {
    pub fn parse(value: &str) -> Result<Self> {
        let url = url::Url::parse(value).context("paste the Jira board's HTTPS URL")?;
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
        if board_id == 0 {
            bail!("invalid Jira board number");
        }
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

/// Builds a review without tool calls, recommendations, or writes to local/remote state.
pub fn prepare(
    b: &Board,
    previous: Option<&Profile>,
    request: Request,
    candidate: Candidate,
    evidence: Vec<ReadEvidence>,
) -> Result<Preparation> {
    b.validate()?;
    let effort = b.active()?;
    if effort.cards.is_empty() {
        bail!("accept the backlog before preparing Jira publication");
    }
    let link = BoardLink::parse(&request.board_url)?;
    let reads = validate_evidence(&evidence)?;
    let mut summary = Vec::new();
    let profile = if let Some(profile) = candidate.profile {
        let profile = scoped_profile(profile, previous, &effort.id)?;
        validate_discovery(&link, &profile.for_effort(&effort.id)?, &evidence, &reads)?;
        summary = authorization_summary(&link, &profile)?;
        Some(profile)
    } else {
        if candidate.questions.is_empty() {
            bail!("agent must return a discovered profile or unresolved setup questions");
        }
        None
    };
    summary.extend(candidate.summary);
    let mut draft = Preparation {
        schema_version: 1,
        project_id: b.project_id.clone(),
        board_revision: b.revision,
        previous_profile: profile_hash(previous)?,
        request,
        summary,
        questions: candidate.questions,
        profile,
        evidence,
        approval_hash: String::new(),
    };
    draft.approval_hash = draft.fingerprint()?;
    Ok(draft)
}

fn scoped_profile(
    mut candidate: Profile,
    previous: Option<&Profile>,
    active: &str,
) -> Result<Profile> {
    // Keep legacy nonsecret references without reading their OS credentials.
    candidate.credential_id = previous
        .map(|profile| profile.credential_id.clone())
        .unwrap_or_default();
    candidate.reviewed = true;
    candidate.validate()?;
    let allowed =
        |id: &str| id == active || previous.is_some_and(|p| p.efforts.iter().any(|e| e == id));
    if !candidate.efforts.iter().any(|id| id == active)
        || candidate.efforts.iter().any(|id| !allowed(id))
        || candidate.efforts.iter().collect::<BTreeSet<_>>().len() != candidate.efforts.len()
    {
        bail!(
            "candidate must scope publication to the active effort and previously reviewed efforts"
        );
    }
    for (id, settings) in &candidate.effort_settings {
        if id != active && previous.and_then(|p| p.effort_settings.get(id)) != Some(settings) {
            bail!("candidate cannot change another effort's settings: {id}");
        }
    }
    let mut effective = candidate.for_effort(active)?;
    let mut profile = if let Some(old) = previous {
        if old.cloud_id != candidate.cloud_id
            || identity(&old.board_id) != identity(&candidate.board_id)
            || old.project_key != candidate.project_key
        {
            bail!("existing Jira destination differs; reconcile its bindings before changing boards or projects");
        }
        let prior = old.for_effort(active)?;
        let mut defaults = prior.required_fields;
        for (kind, fields) in &effective.required_fields {
            defaults
                .entry(kind.clone())
                .or_default()
                .extend(fields.clone());
        }
        effective.required_fields = defaults;
        if !effective.extra.contains_key("hierarchy_mode") {
            if let Some(mode) = prior.extra.get("hierarchy_mode") {
                effective
                    .extra
                    .insert("hierarchy_mode".into(), mode.clone());
            }
        }
        let mut merged = old.clone();
        for (key, value) in &candidate.extra {
            if key == "hierarchy_mode" {
                continue;
            }
            if !matches!(key.as_str(), "publisher" | "board_url")
                && old.extra.get(key).is_some_and(|prior| prior != value)
            {
                bail!("candidate cannot replace unrelated Jira configuration: {key}");
            }
            merged.extra.insert(key.clone(), value.clone());
        }
        for (kind, args) in candidate.metadata_args {
            let existing = merged.metadata_args.entry(kind).or_insert(Value::Null);
            if let (Value::Object(old), Value::Object(new)) = (&mut *existing, &args) {
                old.extend(new.clone());
            } else {
                *existing = args;
            }
        }
        merged
    } else {
        candidate
    };
    for fields in effective.required_fields.values() {
        if fields.keys().any(|k| {
            ["summary", "description", "project", "issuetype", "parent"].contains(&k.as_str())
        }) {
            bail!("field defaults cannot replace managed Jira identity or scope fields");
        }
    }
    let value = serde_json::to_value(&effective)?;
    let settings = [
        "parent_type",
        "child_type",
        "states",
        "parent_states",
        "required_fields",
        "hierarchy_mode",
    ]
    .into_iter()
    .filter_map(|key| value.get(key).map(|v| (key.to_owned(), v.clone())))
    .collect();
    profile
        .effort_settings
        .insert(active.into(), Value::Object(settings));
    if !profile.efforts.iter().any(|id| id == active) {
        profile.efforts.push(active.into());
    }
    profile.reviewed = true;
    profile.validate()?;
    for id in &profile.efforts {
        profile.for_effort(id)?;
    }
    Ok(profile)
}

/// Canonicalizes JSON text blocks without discarding other result content or guessing at prose.
fn normalize_result(result: &Value) -> Result<Value> {
    if !result.is_object()
        || result
            .get("isError")
            .is_some_and(|error| error.as_bool() != Some(false))
        || !result["error"].is_null()
        || (result.get("structuredContent").is_none() && !result["content"].is_array())
    {
        bail!("read evidence must contain a successful raw MCP tool result");
    }
    let mut value = result.clone();
    if let Some(blocks) = value.get_mut("content").and_then(Value::as_array_mut) {
        for block in blocks {
            if let Some(parsed) = block["text"]
                .as_str()
                .and_then(|text| serde_json::from_str::<Value>(text).ok())
            {
                block["text"] = parsed;
            }
        }
    }
    Ok(value)
}
fn validate_evidence(evidence: &[ReadEvidence]) -> Result<Vec<Value>> {
    if evidence.len() > MAX_EVIDENCE || serde_json::to_vec(evidence)?.len() > MAX_EVIDENCE_BYTES {
        bail!("Jira read evidence exceeds the bounded review limit; prepare a narrower discovery");
    }
    evidence
        .iter()
        .map(|read| {
            if !evidence::is_read_only_tool(&read.tool) || !read.args.is_object() {
                bail!(
                    "read evidence contains an unsupported or mutating tool: {}",
                    read.tool
                );
            }
            normalize_result(&read.result)
        })
        .collect()
}
fn validate_discovery(
    link: &BoardLink,
    profile: &Profile,
    evidence: &[ReadEvidence],
    reads: &[Value],
) -> Result<()> {
    if identity(&profile.board_id) != Some(link.board_id.to_string())
        || link
            .project_key
            .as_ref()
            .is_some_and(|key| key != &profile.project_key)
    {
        bail!("candidate destination does not match the pasted Jira board URL");
    }
    let available = evidence.iter().zip(reads).any(|(read, data)| {
        read.tool == "getAccessibleAtlassianResources"
            && objects(data).iter().any(|v| {
                v["id"] == profile.cloud_id
                    && v["url"]
                        .as_str()
                        .is_some_and(|url| url.trim_end_matches('/') == link.site)
            })
    });
    if !available {
        bail!(
            "board belongs to a site unavailable in discovery evidence; sign in and prepare again"
        );
    }
    let scoped: Vec<_> = evidence
        .iter()
        .zip(reads)
        .filter(|(read, _)| read.args["cloudId"] == profile.cloud_id)
        .collect();
    let board = scoped.iter().any(|(read, data)| {
        read.tool == "getJiraBoardConfig"
            && identity(&read.args["boardId"]) == Some(link.board_id.to_string())
            && objects(data).iter().any(|v| {
                identity(&v["id"]) == Some(link.board_id.to_string()) && v["name"].is_string()
            })
    });
    if !board {
        bail!("successful discovery of the selected Jira board is required");
    }
    let project_reads: Vec<_> = scoped
        .into_iter()
        .filter(|(read, _)| {
            read.args["projectKey"] == profile.project_key
                || read.args["projectIdOrKey"] == profile.project_key
        })
        .collect();
    for (work_type, rules) in [
        (
            &profile.parent_type,
            profile.parent_states.as_ref().unwrap_or(&profile.states),
        ),
        (&profile.child_type, &profile.states),
    ] {
        let type_ids: BTreeSet<_> = project_reads
            .iter()
            .filter(|(read, _)| {
                matches!(
                    read.tool.as_str(),
                    "listJiraProjectIssueTypesMetadata" | "getJiraProjectIssueTypesMetadata"
                )
            })
            .flat_map(|(_, data)| objects(data))
            .filter(|v| v["name"] == *work_type)
            .filter_map(|v| identity(&v["id"]))
            .collect();
        let matches_type = |value: &Value| {
            value == work_type
                || value["name"] == *work_type
                || identity(value)
                    .or_else(|| identity(&value["id"]))
                    .is_some_and(|id| type_ids.contains(&id))
        };
        let mut statuses = BTreeSet::new();
        for (read, data) in &project_reads {
            if read.tool != "listJiraStatuses"
                || read
                    .args
                    .get("issueType")
                    .or_else(|| read.args.get("issueTypeId"))
                    .is_some_and(|value| !matches_type(value))
            {
                continue;
            }
            let values = objects(data);
            let grouped = values.iter().any(|v| v["statuses"].is_array());
            for value in values {
                if let Some(items) = value["statuses"].as_array() {
                    if value.get("issueType").is_none_or(&matches_type) {
                        statuses.extend(items.iter().filter_map(|v| identity(&v["id"])));
                    }
                } else if !grouped && value["statusCategory"].is_object() {
                    statuses.extend(identity(&value["id"]));
                }
            }
        }
        if statuses.is_empty() {
            bail!("successful project workflow/status discovery is required for {work_type}");
        }
        for rule in rules.values() {
            if std::iter::once(&rule.target)
                .chain(&rule.equivalent)
                .chain(&rule.from)
                .any(|id| !statuses.contains(id))
            {
                bail!("candidate state mapping contains a status absent from workflow discovery for {work_type}");
            }
        }
    }
    Ok(())
}
fn authorization_summary(link: &BoardLink, profile: &Profile) -> Result<Vec<String>> {
    let mut summary = vec![
        format!(
            "Destination: {} / board {} / project {} / cloud {}.",
            link.site, link.board_id, profile.project_key, profile.cloud_id
        ),
        format!(
            "Publication scope (effort IDs): {}.",
            profile.efforts.join(", ")
        ),
    ];
    if let Some(publisher) = profile.extra.get("publisher") {
        let settings: super::agent::Settings = serde_json::from_value(publisher.clone())
            .context("invalid publishing host settings")?;
        settings.validate()?;
        summary.push(format!(
            "Publishing host: {}; named OAuth MCP server: {}; model: {}.",
            settings.agent,
            settings.mcp_server,
            settings.model.as_deref().unwrap_or("host default")
        ));
        summary.push("The host manages OAuth. Remote writes and reported readbacks rely on the trusted host and agent, not an independent Koi transport audit. Missing authentication leaves publication pending without stopping local work.".into());
    }
    for id in &profile.efforts {
        let effective = profile.for_effort(id)?;
        summary.push(format!(
            "Effort {id}: parent type {}; child type {}; hierarchy {}.",
            effective.parent_type,
            effective.child_type,
            effective
                .extra
                .get("hierarchy_mode")
                .map(Value::to_string)
                .unwrap_or_else(|| "parent with linked children".into())
        ));
        for (kind, rules) in [
            (
                "parent",
                effective
                    .parent_states
                    .as_ref()
                    .unwrap_or(&effective.states),
            ),
            ("child", &effective.states),
        ] {
            for (state, rule) in rules {
                summary.push(format!(
                    "Effort {id} {kind} {state}: target {}; equivalent [{}]; allowed from: {}.",
                    rule.target,
                    rule.equivalent.join(", "),
                    if rule.from.is_empty() {
                        "none (automatic transition disabled)".into()
                    } else {
                        rule.from.join(", ")
                    }
                ));
            }
        }
        summary.push(format!(
            "Effort {id} field defaults: {}",
            serde_json::to_string(&effective.required_fields)?
        ));
    }
    summary.push("Authorize publication of accepted parents and cards, progress comments and only the reviewed transitions for these efforts. Later accepted cards in these efforts publish automatically; drafts never publish. Done still requires verification. This approval does not authorize local human-gated engineering actions.".into());
    Ok(summary)
}

/// A raw tools/call reader; implementations must not unpack the MCP result.
#[async_trait]
pub trait ReadClient: Send {
    async fn read(&mut self, tool: &str, args: Value) -> Result<Value>;
}
/// Replays the exact successful discovery reads, never the agent's recommendations.
/// The caller must also verify local board/configuration bindings before saving.
pub async fn refresh<C: ReadClient>(client: &mut C, draft: &Preparation) -> Result<()> {
    draft.check_approval(&draft.approval_hash)?;
    draft.ready()?;
    // Validate the whole list before making any call: a later write must not partially replay.
    let expected = validate_evidence(&draft.evidence)?;
    for (read, expected) in draft.evidence.iter().zip(expected) {
        let result = client
            .read(&read.tool, read.args.clone())
            .await
            .with_context(|| {
                format!(
                    "Jira discovery refresh failed for {}; prepare again",
                    read.tool
                )
            })?;
        if serde_json::to_vec(&result)?.len() > MAX_EVIDENCE_BYTES
            || normalize_result(&result)? != expected
        {
            bail!(
                "Jira discovery changed during review ({}); prepare again and renew approval",
                read.tool
            );
        }
    }
    Ok(())
}

/// Compare trusted-host readbacks without claiming independent transport provenance.
pub fn refresh_evidence(draft: &Preparation, refreshed: &[ReadEvidence]) -> Result<()> {
    draft.check_approval(&draft.approval_hash)?;
    draft.ready()?;
    let expected = validate_evidence(&draft.evidence)?;
    let actual = validate_evidence(refreshed)?;
    if draft.evidence.len() != refreshed.len() {
        bail!("Jira discovery refresh is incomplete; prepare again");
    }
    for ((before, after), (expected, actual)) in draft
        .evidence
        .iter()
        .zip(refreshed)
        .zip(expected.into_iter().zip(actual))
    {
        if before.tool != after.tool || before.args != after.args || expected != actual {
            bail!("Jira discovery changed during review; prepare again and renew approval");
        }
    }
    Ok(())
}
