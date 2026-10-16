//! Scoped host-side MCP proxy: authorize effects, journal before dispatch, and
//! derive completion from server evidence. Credentials never cross stdio.
use super::{
    credentials::Credentials,
    mcp::{Mcp, ToolClient},
    publish::Binding,
    Profile, Rule, PROTOCOL,
};
use anyhow::{bail, Context, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{File, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};

/// Host-issued capability. Its file must remain present and unchanged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grant {
    pub credential_id: String,
    pub cloud_id: Option<String>,
    pub intent: Intent,
    pub audit_path: PathBuf,
}

/// Effects authorized for one bridge invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Intent {
    Discover,
    Ensure {
        profile: Profile,
        marker: String,
        title: String,
        description: String,
        parent: Option<Binding>,
        allow_create: bool,
    },
    Progress {
        profile: Profile,
        binding: Binding,
        state: String,
        message: String,
        marker: String,
    },
}

/// Append-only record. A write has a durable start and separate completion with
/// the same `call_id`; an unfinished start is ambiguous, never safe to retry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEvent {
    pub call_id: u64,
    pub tool: String,
    pub args: Value,
    pub result: Option<Value>,
    pub error: Option<String>,
    pub write_started: bool,
}

/// Missing audit means no attempts. Malformed or truncated audits fail closed.
pub fn read_audit(path: &Path) -> Result<Vec<AuditEvent>> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(error) => return Err(error).context("cannot read Jira bridge audit"),
    };
    serde_json::Deserializer::from_slice(&bytes)
        .into_iter()
        .collect::<std::result::Result<_, _>>()
        .context("Jira bridge audit is incomplete; reconcile remote effects before retrying")
}

/// Includes failed and interrupted writes, not only successful completions.
pub fn write_attempted(events: &[AuditEvent]) -> bool {
    events.iter().any(|event| event.write_started)
}

/// Shared read-only policy. Unknown tools are denied regardless of annotations
/// or a misleading name prefix.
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

/// Execute a read with the same policy for discovery and setup revalidation.
/// API-token site discovery uses only the nonsecret site selected at login.
/// Every other response is the complete, unmodified MCP tool result.
pub async fn read_tool(mcp: &mut Mcp, tool: &str, args: Value) -> Result<Value> {
    if !is_read_only_tool(tool) {
        bail!("tool is not an authorized read-only Jira tool");
    }
    args.as_object()
        .context("tool arguments must be an object")?;
    if let Some(site) = mcp.api_site().await? {
        if args
            .get("cloudId")
            .is_some_and(|cloud| cloud != &site["id"])
        {
            bail!("read cloudId differs from the API-token site selected during login");
        }
        if tool == "getAccessibleAtlassianResources" {
            return Ok(json!({
                "content":[{"type":"text","text":serde_json::to_string(&[&site])?}],
                "structuredContent":{"sites":[site]}
            }));
        }
    }
    mcp.request("tools/call", json!({"name":tool,"arguments":args}), false)
        .await
}

impl Grant {
    fn profile(&self) -> Option<&Profile> {
        match &self.intent {
            Intent::Discover => None,
            Intent::Ensure { profile, .. } | Intent::Progress { profile, .. } => Some(profile),
        }
    }
    fn cloud(&self) -> Option<&str> {
        self.cloud_id
            .as_deref()
            .or_else(|| self.profile().map(|p| p.cloud_id.as_str()))
    }
    fn validate(&self) -> Result<()> {
        if self.credential_id.trim().is_empty()
            || self.cloud_id.as_ref().is_some_and(|s| s.trim().is_empty())
        {
            bail!("bridge grant needs a credential identity and a nonempty cloud pin");
        }
        if let Some(profile) = self.profile() {
            profile.validate()?;
            if profile.credential_id != self.credential_id
                || self.cloud() != Some(&profile.cloud_id)
            {
                bail!("bridge grant disagrees with the reviewed Jira destination or credential identity");
            }
        }
        match &self.intent {
            Intent::Discover => {}
            Intent::Ensure { marker, parent, .. } => {
                validate_marker(marker)?;
                if let Some(parent) = parent {
                    validate_key(&parent.key)?;
                }
            }
            Intent::Progress {
                binding,
                state,
                marker,
                ..
            } => {
                validate_key(&binding.key)?;
                validate_marker(marker)?;
                if !["parent", "child"].contains(&binding.kind.as_str()) {
                    bail!("progress grant needs a parent or child binding");
                }
                if state.trim().is_empty() {
                    bail!("progress grant needs a state");
                }
            }
        }
        Ok(())
    }
}
fn validate_marker(marker: &str) -> Result<()> {
    if marker.is_empty() || marker.chars().any(char::is_whitespace) {
        bail!("publication marker must be nonempty and contain no whitespace");
    }
    Ok(())
}
fn validate_key(key: &str) -> Result<()> {
    let Some((project, number)) = key.rsplit_once('-') else {
        bail!("Jira binding needs an issue key");
    };
    if project.is_empty()
        || !project
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        || number.is_empty()
        || !number.bytes().all(|c| c.is_ascii_digit())
    {
        bail!("Jira binding needs an issue key");
    }
    Ok(())
}

struct RawMcp(Mcp);
#[async_trait]
impl ToolClient for RawMcp {
    async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        // Mcp's ToolClient implementation discards unstructured content; the
        // agent, unlike the evidence validator, needs the whole tool response.
        if is_read_only_tool(name) {
            read_tool(&mut self.0, name, args).await
        } else {
            self.0
                .request("tools/call", json!({"name":name,"arguments":args}), false)
                .await
        }
    }
}

/// Serve newline-delimited stdio JSON-RPC until EOF. Only this process opens the
/// credential store. Concurrent bridge processes cannot share an audit grant.
pub async fn serve(grant_path: &Path) -> Result<()> {
    let grant_bytes =
        std::fs::read(grant_path).context("Jira bridge grant was revoked or is unavailable")?;
    let grant: Grant = serde_json::from_slice(&grant_bytes).context("invalid Jira bridge grant")?;
    grant.validate()?;
    let mut mcp = Mcp::new(Credentials::new(&grant.credential_id))?;
    let site = mcp.api_site().await?;
    let cloud = cloud_pin(&grant, site.as_ref())?;
    mcp.initialize().await?;
    let mut tools = mcp.tools.clone();
    if site.is_some() {
        tools.entry("getAccessibleAtlassianResources".into()).or_insert_with(|| json!({
            "name":"getAccessibleAtlassianResources", "description":"The Jira site selected at API-token login.",
            "inputSchema":{"type":"object","properties":{}},"annotations":{"readOnlyHint":true,"destructiveHint":false}
        }));
    }
    let mut bridge = Bridge::new(grant_path, grant_bytes, grant, RawMcp(mcp), tools, cloud)?;
    serve_io(
        &mut bridge,
        BufReader::new(tokio::io::stdin()),
        tokio::io::stdout(),
    )
    .await
}
fn cloud_pin(grant: &Grant, site: Option<&Value>) -> Result<Option<String>> {
    let api_cloud = site
        .map(|s| s["id"].as_str().context("API-token site has no cloud ID"))
        .transpose()?;
    if let (Some(granted), Some(api)) = (grant.cloud(), api_cloud) {
        if granted != api {
            bail!("bridge cloud differs from the API-token site selected during login");
        }
    }
    Ok(grant.cloud().or(api_cloud).map(str::to_owned))
}

struct Bridge<C> {
    grant_path: PathBuf,
    grant_bytes: Vec<u8>,
    grant: Grant,
    client: C,
    tools: BTreeMap<String, Value>,
    cloud: Option<String>,
    audit: File,
    events: Vec<AuditEvent>,
    sequence: u64,
    poisoned: bool,
}
impl<C: ToolClient> Bridge<C> {
    fn new(
        grant_path: &Path,
        grant_bytes: Vec<u8>,
        grant: Grant,
        client: C,
        tools: BTreeMap<String, Value>,
        cloud: Option<String>,
    ) -> Result<Self> {
        grant.validate()?;
        let mut options = OpenOptions::new();
        options.read(true).append(true).create(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let audit = options
            .open(&grant.audit_path)
            .context("cannot open Jira bridge audit")?;
        audit
            .try_lock()
            .context("another Jira bridge owns this audit grant")?;
        audit
            .sync_all()
            .context("cannot persist Jira bridge audit")?;
        #[cfg(unix)]
        File::open(
            grant
                .audit_path
                .parent()
                .context("audit needs a parent directory")?,
        )?
        .sync_all()?;
        let events = read_audit(&grant.audit_path)?;
        let sequence = events.iter().map(|event| event.call_id).max().unwrap_or(0);
        Ok(Self {
            grant_path: grant_path.into(),
            grant_bytes,
            grant,
            client,
            tools,
            cloud,
            audit,
            events,
            sequence,
            poisoned: false,
        })
    }
    fn active(&self) -> Result<()> {
        if self.poisoned {
            bail!("Jira bridge audit failed; stop and reconcile before retrying");
        }
        if std::fs::read(&self.grant_path).ok().as_deref() != Some(&self.grant_bytes) {
            bail!("Jira bridge grant was revoked or changed");
        }
        Ok(())
    }
    fn exposed(&self, name: &str) -> bool {
        is_read_only_tool(name)
            || match &self.grant.intent {
                Intent::Discover => false,
                Intent::Ensure { allow_create, .. } => *allow_create && name == "createJiraIssue",
                Intent::Progress { .. } => {
                    matches!(name, "transitionJiraIssue" | "addOrEditJiraIssueComment")
                }
            }
    }
    fn catalog(&self) -> Value {
        json!({"tools":self.tools.iter().filter(|(name, _)| self.exposed(name)).map(|(_, tool)| tool).collect::<Vec<_>>()})
    }
    fn record(&mut self, event: AuditEvent) -> Result<()> {
        let mut bytes = serde_json::to_vec(&event)?;
        bytes.push(b'\n');
        // No await before fsync: cancellation must not leave an unjournaled
        // remote write. Preserve starts on every dispatch/completion failure.
        if let Err(error) = self
            .audit
            .write_all(&bytes)
            .and_then(|()| self.audit.sync_all())
        {
            self.poisoned = true;
            return Err(error)
                .context("cannot durably record Jira bridge call; reconcile before retrying");
        }
        self.events.push(event);
        Ok(())
    }
    async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        self.active()?;
        if !self.exposed(name) || !self.tools.contains_key(name) {
            bail!("tool is not authorized by this Jira bridge grant");
        }
        let object = args
            .as_object()
            .context("tool arguments must be an object")?;
        if let Some(cloud) = &self.cloud {
            if object
                .get("cloudId")
                .is_some_and(|value| value.as_str() != Some(cloud))
            {
                bail!("tool cloudId differs from the granted Jira site");
            }
            if name != "getAccessibleAtlassianResources"
                && name != "atlassianUserInfo"
                && object.get("cloudId").and_then(Value::as_str) != Some(cloud)
            {
                bail!("tool arguments must include the granted cloudId");
            }
        }
        if let Some(required) = self.tools.get(name).context("tool schema unavailable")?
            ["inputSchema"]["required"]
            .as_array()
        {
            for field in required {
                let field = field
                    .as_str()
                    .context("invalid required field in MCP schema")?;
                if !object.contains_key(field) {
                    bail!("tool requires schema argument {field}; inspect tools/list before calling it");
                }
            }
        }
        let write = !is_read_only_tool(name);
        if write {
            authorize_write(&self.grant, &self.events, name, &args)?;
        }
        self.sequence += 1;
        let mut event = AuditEvent {
            call_id: self.sequence,
            tool: name.into(),
            args: args.clone(),
            result: None,
            error: None,
            write_started: write,
        };
        if write {
            self.record(event.clone())?;
        }
        self.active()?;
        let outcome = self.client.call(name, args).await;
        event.write_started = false;
        match &outcome {
            Ok(result) => event.result = Some(result.clone()),
            // Mcp::request owns credential redaction; never serialize the client.
            Err(error) => event.error = Some(format!("{error:#}")),
        }
        self.record(event)?;
        outcome
    }
}

async fn serve_io<C, R, W>(bridge: &mut Bridge<C>, mut input: R, mut output: W) -> Result<()>
where
    C: ToolClient,
    R: AsyncBufRead + Unpin,
    W: AsyncWrite + Unpin,
{
    const LIMIT: u64 = 8 * 1024 * 1024;
    let mut initialized = false;
    loop {
        let mut line = Vec::new();
        if (&mut input)
            .take(LIMIT + 1)
            .read_until(b'\n', &mut line)
            .await?
            == 0
        {
            return Ok(());
        }
        if line.len() as u64 > LIMIT {
            bail!("MCP stdio request exceeds size limit");
        }
        let response = match serde_json::from_slice::<Value>(&line) {
            Ok(request) => dispatch(bridge, &mut initialized, request).await,
            Err(_) => Some(rpc_error(Value::Null, -32700, "Parse error")),
        };
        if let Some(response) = response {
            let mut bytes = serde_json::to_vec(&response)?;
            bytes.push(b'\n');
            output.write_all(&bytes).await?;
            output.flush().await?;
        }
    }
}
fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}
async fn dispatch<C: ToolClient>(
    bridge: &mut Bridge<C>,
    initialized: &mut bool,
    request: Value,
) -> Option<Value> {
    let id = request.get("id").cloned().unwrap_or(Value::Null);
    if !request.is_object()
        || request["jsonrpc"] != "2.0"
        || !request["method"].is_string()
        || !(id.is_null() || id.is_string() || id.is_i64() || id.is_u64())
    {
        return Some(rpc_error(Value::Null, -32600, "Invalid Request"));
    }
    // Notifications never execute effects, including tools/call notifications.
    request.get("id")?;
    if let Err(error) = bridge.active() {
        return Some(rpc_error(id, -32000, &error.to_string()));
    }
    let method = request["method"].as_str().unwrap_or_default();
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));
    if !params.is_object() {
        return Some(rpc_error(id, -32602, "params must be an object"));
    }
    let result = match method {
        "initialize" => {
            if !params["protocolVersion"].is_string() {
                return Some(rpc_error(id, -32602, "protocolVersion is required"));
            }
            *initialized = true;
            json!({"protocolVersion":PROTOCOL,"capabilities":{"tools":{"listChanged":false}},"serverInfo":{"name":"koi-jira-scoped-bridge","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" | "tools/call" if !*initialized => {
            return Some(rpc_error(id, -32002, "MCP initialize is required"))
        }
        "tools/list" => {
            if params.get("cursor").is_some_and(|value| !value.is_null()) {
                return Some(rpc_error(
                    id,
                    -32602,
                    "this catalog has no pagination cursor",
                ));
            }
            bridge.catalog()
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(rpc_error(id, -32602, "tool name is required"));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if !args.is_object() {
                return Some(rpc_error(id, -32602, "tool arguments must be an object"));
            }
            match bridge.call(name, args).await {
                Ok(value) => value,
                Err(error) => {
                    json!({"isError":true,"content":[{"type":"text","text":format!("{error:#}")}]})
                }
            }
        }
        _ => return Some(rpc_error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn authorize_write(grant: &Grant, events: &[AuditEvent], tool: &str, args: &Value) -> Result<()> {
    match (&grant.intent, tool) {
        (
            Intent::Ensure {
                profile,
                marker,
                allow_create: true,
                ..
            },
            "createJiraIssue",
        ) => {
            if write_attempted(events) {
                bail!("creation was already attempted with this grant; read back and reconcile, never create twice");
            }
            if !marker_absence_proven(profile, marker, events) {
                bail!("complete an exact project-and-marker search before creating an issue; missing or partial search results cannot authorize creation");
            }
            authorize_create(grant, events, args)
        }
        (
            Intent::Progress {
                profile,
                binding,
                state,
                ..
            },
            "transitionJiraIssue",
        ) => {
            if !matches!(state.as_str(), "active" | "done") {
                bail!(
                    "this publication state is comment-only; no workflow transition is authorized"
                );
            }
            let fields = flatten_arguments(args)?;
            check_issue_argument(&fields, binding, events, profile)?;
            require_only(&fields, &["issue", "transition"])?;
            let transition = fields
                .get("transition")
                .context("transition ID is required")?;
            let id = identifier(transition, &["id"])
                .context("transition needs a scalar ID or an object containing only id")?;
            let rule = progress_rule(profile, binding, state)
                .context("this state has no reviewed transition mapping; comment only")?;
            let current = current_status(grant, events)?
                .context("read the bound issue's current status before transitioning")?;
            if current == rule.target || rule.equivalent.contains(&current) {
                bail!(
                    "issue is already at the target or an equivalent status; do not transition it"
                );
            }
            if !rule.from.contains(&current) {
                bail!("observed Jira status is outside the reviewed from mapping; transition needs review");
            }
            authorize_transition(profile, binding, rule, &id, events)
        }
        (
            Intent::Progress {
                profile,
                binding,
                message,
                marker,
                ..
            },
            "addOrEditJiraIssueComment",
        ) => {
            let fields = flatten_arguments(args)?;
            check_issue_argument(&fields, binding, events, profile)?;
            require_only(&fields, &["issue", "comment"])?;
            let body = fields.get("comment").context("commentBody is required")?;
            if text(body).as_deref() != Some(&format!("{message}\n\n{marker}")) {
                bail!("comment must contain exactly the granted message and publication marker");
            }
            if events
                .iter()
                .any(|event| event.write_started && event.tool == "addOrEditJiraIssueComment")
                || comment_observed(grant, events)?
            {
                bail!("marked comment exists or was already attempted; read back and reconcile instead of duplicating it");
            }
            if !complete_scan(events, "listJiraIssueComments", "comments", |event| {
                targets_binding(event, profile, binding, events)
            }) {
                bail!("read every page of the bound issue's comments before appending a publication comment");
            }
            Ok(())
        }
        _ => bail!("write tool is not authorized by this Jira bridge intent"),
    }
}

// Interpret only effect-bearing fields, not a host-authored discovery workflow.
fn canonical_field(key: &str) -> &str {
    match key {
        "projectKey" | "projectIdOrKey" | "projectId" => "project",
        "issueType" | "issueTypeId" | "issueTypeName" => "issuetype",
        "parentIssueKey" => "parent",
        "issueIdOrKey" | "issueKey" | "issueId" => "issue",
        "transitionId" => "transition",
        "commentBody" | "body" => "comment",
        other => other,
    }
}
fn flatten_arguments(args: &Value) -> Result<BTreeMap<String, Value>> {
    let mut fields = BTreeMap::new();
    for (key, value) in args
        .as_object()
        .context("tool arguments must be an object")?
    {
        if key == "cloudId" {
            continue;
        }
        let entries = if matches!(key.as_str(), "fields" | "additional_fields") {
            value
                .as_object()
                .context("fields/additional_fields must be an object")?
                .iter()
                .collect::<Vec<_>>()
        } else {
            vec![(key, value)]
        };
        for (key, value) in entries {
            let key = canonical_field(key);
            if fields.insert(key.into(), value.clone()).is_some() {
                bail!(
                    "duplicate effect-bearing argument {key}; use one unambiguous field location"
                );
            }
        }
    }
    Ok(fields)
}
fn require_only(fields: &BTreeMap<String, Value>, allowed: &[&str]) -> Result<()> {
    for key in fields.keys() {
        if !allowed.contains(&key.as_str()) {
            bail!("unreviewed write field {key}; bridge will not forward it");
        }
    }
    Ok(())
}
fn identifier(value: &Value, keys: &[&str]) -> Option<String> {
    if let Some(s) = scalar(value) {
        return Some(s);
    }
    let map = value.as_object()?;
    if map.len() != 1 {
        return None;
    }
    keys.iter().find_map(|key| map.get(*key).and_then(scalar))
}
fn scalar(value: &Value) -> Option<String> {
    value
        .as_str()
        .map(str::to_owned)
        .or_else(|| value.as_u64().map(|n| n.to_string()))
}
fn kind(parent: Option<&Binding>) -> &'static str {
    if parent.is_some() {
        "child"
    } else {
        "parent"
    }
}
fn issue_type<'a>(profile: &'a Profile, kind: &str) -> &'a str {
    if kind == "parent" {
        &profile.parent_type
    } else {
        &profile.child_type
    }
}
fn authorize_create(grant: &Grant, events: &[AuditEvent], args: &Value) -> Result<()> {
    let Intent::Ensure {
        profile,
        marker,
        title,
        description,
        parent,
        ..
    } = &grant.intent
    else {
        bail!("creation requires ensure intent");
    };
    if events
        .iter()
        .filter(|event| {
            matches!(
                event.tool.as_str(),
                "getJiraIssue" | "searchJiraIssuesUsingJql"
            ) && same_cloud(event, &profile.cloud_id)
        })
        .any(|event| {
            event_payloads(event).iter().any(|data| {
                issues(data).iter().any(|issue| {
                    issue["fields"]["labels"]
                        .as_array()
                        .is_some_and(|labels| labels.iter().any(|label| label == marker))
                })
            })
        })
    {
        bail!("a marked issue was already observed; reconcile its binding instead of creating another");
    }
    let fields = flatten_arguments(args)?;
    let kind = kind(parent.as_ref());
    let defaults = profile
        .required_fields
        .get(kind)
        .cloned()
        .unwrap_or_default();
    for key in defaults.keys() {
        if [
            "project",
            "issuetype",
            "summary",
            "description",
            "parent",
            "cloudId",
            "fields",
            "additional_fields",
        ]
        .contains(&canonical_field(key))
        {
            bail!("reviewed defaults conflict with managed Jira identity or scope fields");
        }
    }
    let allowed: Vec<_> = [
        "project",
        "issuetype",
        "summary",
        "description",
        "parent",
        "labels",
    ]
    .into_iter()
    .chain(defaults.keys().map(String::as_str))
    .collect();
    require_only(&fields, &allowed)?;
    let project = fields.get("project").context("create needs a project")?;
    if !project_matches(project, profile, events) {
        bail!("create project differs from the granted destination; read project metadata to resolve IDs");
    }
    let ty = fields
        .get("issuetype")
        .context("create needs an issue type")?;
    if !type_matches(ty, profile, kind, events) {
        bail!("create issue type differs from the reviewed type; read issue-type metadata to resolve IDs");
    }
    if fields.get("summary").and_then(Value::as_str) != Some(title) {
        bail!("create summary differs from the granted title");
    }
    let supplied = fields
        .get("description")
        .and_then(text)
        .context("create needs a readable description")?;
    if supplied != *description && supplied != format!("{description}\n\nLocal identity: {marker}")
    {
        bail!("create description differs from the granted content");
    }
    match (parent, fields.get("parent").filter(|v| !v.is_null())) {
        (None, None) => {}
        (Some(binding), Some(value))
            if issue_matches(value, binding, events, &profile.cloud_id) => {}
        _ => bail!("create parent differs from the granted hierarchy"),
    }
    let mut labels = defaults
        .get("labels")
        .map(|v| serde_json::from_value::<Vec<String>>(v.clone()))
        .transpose()?
        .unwrap_or_default();
    if !labels.contains(marker) {
        labels.push(marker.clone());
    }
    let actual: Vec<String> = serde_json::from_value(
        fields
            .get("labels")
            .cloned()
            .context("create labels must include the exact local identity marker")?,
    )?;
    if actual.iter().collect::<BTreeSet<_>>() != labels.iter().collect::<BTreeSet<_>>() {
        bail!("create labels differ from the granted marker and reviewed defaults");
    }
    for (key, value) in defaults.iter().filter(|(key, _)| key.as_str() != "labels") {
        if fields.get(key) != Some(value) {
            bail!("create field {key} differs from its reviewed default");
        }
    }
    Ok(())
}

fn collection_page<'a>(value: &'a Value, collection: &str) -> Option<&'a Value> {
    if value.get(collection).is_some_and(Value::is_array) {
        return Some(value);
    }
    for key in ["data", "result", "results", "values"] {
        if let Some(page) = value
            .get(key)
            .and_then(|value| collection_page(value, collection))
        {
            return Some(page);
        }
    }
    value.as_array().and_then(|values| {
        values
            .iter()
            .find_map(|value| collection_page(value, collection))
    })
}

// Pagination evidence constrains retries, not the agent's recommendation strategy.
fn complete_scan(
    events: &[AuditEvent],
    tool: &str,
    collection: &str,
    accepts: impl Fn(&AuditEvent) -> bool,
) -> bool {
    let mut started = false;
    let mut offset = 0;
    let mut token: Option<String> = None;
    for event in events
        .iter()
        .filter(|event| event.tool == tool && success(event) && accepts(event))
    {
        let requested_offset = event.args["startAt"].as_u64().unwrap_or(0);
        let requested_token = event.args["nextPageToken"].as_str();
        if requested_offset == 0 && requested_token.is_none() {
            started = true;
            offset = 0;
            token = None;
        }
        if !started || requested_offset != offset || requested_token != token.as_deref() {
            continue;
        }
        let payloads = event_payloads(event);
        let Some(page) = payloads
            .iter()
            .find_map(|value| collection_page(value, collection))
        else {
            continue;
        };
        if page["startAt"]
            .as_u64()
            .is_some_and(|actual| actual != requested_offset)
        {
            continue;
        }
        let count = page[collection].as_array().map_or(0, |values| values.len()) as u64;
        if let Some(next) = page["nextPageToken"]
            .as_str()
            .filter(|next| !next.is_empty())
        {
            if requested_token == Some(next) {
                return false;
            }
            token = Some(next.to_owned());
            continue;
        }
        if page["isLast"] == true {
            return true;
        }
        if let Some(total) = page["total"].as_u64() {
            if requested_offset.saturating_add(count) >= total {
                return true;
            }
        } else if page["isLast"] != false {
            continue;
        }
        let size = page["maxResults"]
            .as_u64()
            .or_else(|| event.args["maxResults"].as_u64())
            .unwrap_or(count);
        if size == 0 {
            return false;
        }
        offset = requested_offset.saturating_add(size);
        token = None;
    }
    false
}

fn marker_absence_proven(profile: &Profile, marker: &str, events: &[AuditEvent]) -> bool {
    let exact_query = |event: &AuditEvent| {
        if !same_cloud(event, &profile.cloud_id) {
            return false;
        }
        let Some(jql) = event.args["jql"].as_str() else {
            return false;
        };
        let normalized: String = jql
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, '\'' | '"' | '(' | ')'))
            .flat_map(char::to_lowercase)
            .collect();
        let predicate = normalized.split("orderby").next().unwrap_or_default();
        let project = profile.project_key.to_ascii_lowercase();
        let marker = marker.to_ascii_lowercase();
        predicate == format!("project={project}andlabels={marker}")
            || predicate == format!("labels={marker}andproject={project}")
    };
    if events
        .iter()
        .filter(|event| {
            event.tool == "searchJiraIssuesUsingJql" && success(event) && exact_query(event)
        })
        .any(|event| {
            event_payloads(event)
                .iter()
                .any(|value| !arrays(value, "issues").is_empty())
        })
    {
        return false;
    }
    complete_scan(events, "searchJiraIssuesUsingJql", "issues", exact_query)
}

fn success(event: &AuditEvent) -> bool {
    !event.write_started
        && event.error.is_none()
        && event
            .result
            .as_ref()
            .is_some_and(|v| v["isError"] != true && v.get("error").is_none())
}
// Evidence view only: forwarding and audits always retain the complete result.
fn payloads(raw: &Value) -> Vec<Value> {
    let mut values = vec![];
    if let Some(value) = raw.get("structuredContent").filter(|v| !v.is_null()) {
        values.push(value.clone());
    }
    if let Some(content) = raw["content"].as_array() {
        for block in content {
            if block["type"] == "text" {
                if let Some(value) = block["text"]
                    .as_str()
                    .and_then(|s| serde_json::from_str::<Value>(s).ok())
                {
                    values.push(value);
                }
            }
        }
    }
    if raw.get("content").is_none() && raw.get("structuredContent").is_none() {
        values.push(raw.clone());
    }
    values
}
fn event_payloads(event: &AuditEvent) -> Vec<Value> {
    event
        .result
        .as_ref()
        .filter(|_| success(event))
        .map(payloads)
        .unwrap_or_default()
}
fn same_cloud(event: &AuditEvent, cloud: &str) -> bool {
    event.args["cloudId"].as_str() == Some(cloud)
}
fn project_matches(value: &Value, profile: &Profile, events: &[AuditEvent]) -> bool {
    let Some(id) = identifier(value, &["key", "id"]) else {
        return false;
    };
    if id == profile.project_key {
        return true;
    }
    events
        .iter()
        .filter(|event| {
            matches!(
                event.tool.as_str(),
                "listJiraProjects" | "getVisibleJiraProjects"
            ) && same_cloud(event, &profile.cloud_id)
        })
        .any(|event| {
            event_payloads(event).iter().any(|data| {
                super::mcp::objects(data).iter().any(|object| {
                    object["key"] == profile.project_key
                        && scalar(&object["id"]).as_deref() == Some(&id)
                })
            })
        })
}
fn project_arg_matches(args: &Value, profile: &Profile, events: &[AuditEvent]) -> bool {
    ["projectKey", "projectIdOrKey", "projectId", "project"]
        .iter()
        .any(|key| {
            args.get(*key)
                .is_some_and(|v| project_matches(v, profile, events))
        })
}
fn type_matches(value: &Value, profile: &Profile, kind: &str, events: &[AuditEvent]) -> bool {
    let Some(id) = identifier(value, &["name", "id"]) else {
        return false;
    };
    if id == issue_type(profile, kind) {
        return true;
    }
    if profile.metadata_args.get(kind).is_some_and(|args| {
        project_arg_matches(args, profile, events)
            && scalar(&args["issueTypeId"]).as_deref() == Some(&id)
    }) {
        return true;
    }
    events
        .iter()
        .filter(|event| {
            matches!(
                event.tool.as_str(),
                "listJiraProjectIssueTypesMetadata" | "getJiraProjectIssueTypesMetadata"
            ) && same_cloud(event, &profile.cloud_id)
                && project_arg_matches(&event.args, profile, events)
        })
        .any(|event| {
            event_payloads(event).iter().any(|data| {
                super::mcp::objects(data).iter().any(|object| {
                    object["name"] == issue_type(profile, kind)
                        && scalar(&object["id"]).as_deref() == Some(&id)
                })
            })
        })
}
fn issue_matches(value: &Value, binding: &Binding, events: &[AuditEvent], cloud: &str) -> bool {
    let Some(id) = identifier(value, &["key", "id"]) else {
        return false;
    };
    if id == binding.key {
        return true;
    }
    events
        .iter()
        .filter(|event| {
            event.tool == "getJiraIssue"
                && same_cloud(event, cloud)
                && event.args["issueIdOrKey"] == binding.key
        })
        .any(|event| {
            event_payloads(event).iter().any(|data| {
                issues(data).iter().any(|issue| {
                    issue["key"] == binding.key && scalar(&issue["id"]).as_deref() == Some(&id)
                })
            })
        })
}
fn check_issue_argument(
    fields: &BTreeMap<String, Value>,
    binding: &Binding,
    events: &[AuditEvent],
    profile: &Profile,
) -> Result<()> {
    if !fields
        .get("issue")
        .is_some_and(|value| issue_matches(value, binding, events, &profile.cloud_id))
    {
        bail!("write targets an issue other than the granted binding; resolve numeric IDs with a bound-issue read");
    }
    Ok(())
}

// Traverse response envelopes, never descriptions or custom fields that could
// contain JSON-shaped user content pretending to be server evidence.
fn issues(value: &Value) -> Vec<&Value> {
    fn visit<'a>(value: &'a Value, out: &mut Vec<&'a Value>) {
        match value {
            Value::Array(values) => {
                for value in values {
                    visit(value, out);
                }
            }
            Value::Object(map) => {
                if map.contains_key("fields") || map.get("status").is_some_and(Value::is_object) {
                    out.push(value);
                } else {
                    for key in ["data", "issue", "issues", "results", "values", "result"] {
                        if let Some(v) = map.get(key) {
                            visit(v, out);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    let mut out = vec![];
    visit(value, &mut out);
    out
}
fn arrays<'a>(value: &'a Value, field: &str) -> Vec<&'a Value> {
    let mut out = vec![];
    match value {
        Value::Array(values) => {
            for value in values {
                out.extend(arrays(value, field));
            }
        }
        Value::Object(map) => {
            if let Some(values) = map.get(field).and_then(Value::as_array) {
                out.extend(values);
            }
            for key in ["data", "result", "results", "values"] {
                if let Some(value) = map.get(key) {
                    out.extend(arrays(value, field));
                }
            }
        }
        _ => {}
    }
    out
}
fn text(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.into());
    }
    // ADF nontext blocks are not dropped: doing so could authorize extra content.
    fn node(value: &Value) -> Option<String> {
        match value["type"].as_str()? {
            "text" => value["text"].as_str().map(str::to_owned),
            "hardBreak" => Some("\n".into()),
            "doc" | "paragraph" => {
                let parts = value["content"]
                    .as_array()?
                    .iter()
                    .map(node)
                    .collect::<Option<Vec<_>>>()?;
                Some(parts.join(if value["type"] == "doc" { "\n\n" } else { "" }))
            }
            _ => None,
        }
    }
    node(value)
}
fn has_marker(body: &Value, marker: &str) -> bool {
    text(body).is_some_and(|s| s.split_whitespace().any(|word| word == marker))
}

// Compact text and structured payloads may expose different subsets. Merge
// only observed authorization facts, and reject contradictions within a response.
fn merge_facts(target: &mut Value, incoming: &Value) -> Result<()> {
    match (target, incoming) {
        (Value::Object(target), Value::Object(incoming)) => {
            for (key, value) in incoming {
                if let Some(previous) = target.get_mut(key) { merge_facts(previous, value)?; }
                else { target.insert(key.clone(), value.clone()); }
            }
            Ok(())
        }
        (target, incoming) if target == incoming => Ok(()),
        _ => bail!("issue readback contains conflicting identity or destination facts; request an unambiguous full issue read"),
    }
}
fn parent_requested(args: &Value) -> bool {
    let selected = |fields: Vec<&str>| {
        !fields.contains(&"-parent")
            && fields
                .iter()
                .any(|field| matches!(*field, "parent" | "*all"))
    };
    match args.get("fields") {
        Some(Value::Array(fields)) => selected(fields.iter().filter_map(Value::as_str).collect()),
        Some(Value::String(fields)) => selected(fields.split(',').map(str::trim).collect()),
        None | Some(Value::Null) => args["view"] == "full",
        _ => false,
    }
}

/// Recover a binding only from actual get/search issue fields, not a create key
/// or agent narration. Unknown evidence shapes fail with a readback instruction.
pub fn binding_from_audit(grant: &Grant, events: &[AuditEvent]) -> Result<Binding> {
    grant.validate()?;
    let Intent::Ensure {
        profile,
        marker,
        parent,
        ..
    } = &grant.intent
    else {
        bail!("binding evidence requires an ensure grant");
    };
    let mut latest = BTreeMap::<String, (Value, bool)>::new();
    for event in events.iter().filter(|event| {
        matches!(
            event.tool.as_str(),
            "getJiraIssue" | "searchJiraIssuesUsingJql"
        ) && same_cloud(event, &profile.cloud_id)
    }) {
        let mut observed = BTreeMap::<String, Value>::new();
        for data in event_payloads(event) {
            for issue in issues(&data) {
                let Some(key) = issue["key"].as_str() else {
                    continue;
                };
                if event.tool == "getJiraIssue" {
                    let targets: Vec<_> = ["issueIdOrKey", "issueKey", "issueId"]
                        .iter()
                        .filter_map(|field| event.args.get(*field))
                        .collect();
                    if targets.is_empty()
                        || !targets.iter().all(|value| {
                            identifier(value, &["key", "id"]).is_some_and(|id| {
                                id == key || scalar(&issue["id"]).as_deref() == Some(&id)
                            })
                        })
                    {
                        bail!("issue readback does not match its requested key or ID");
                    }
                }
                let fields: serde_json::Map<_, _> = ["project", "issuetype", "parent", "labels"]
                    .iter()
                    .filter_map(|field| {
                        issue["fields"]
                            .get(*field)
                            .map(|value| ((*field).into(), value.clone()))
                    })
                    .collect();
                merge_facts(
                    observed.entry(key.into()).or_insert_with(|| json!({})),
                    &json!({"fields":fields}),
                )?;
            }
        }
        for (key, issue) in observed {
            latest.insert(key, (issue, parent_requested(&event.args)));
        }
    }
    let mut keys = BTreeSet::new();
    for (key, (issue, parent_requested)) in latest {
        let fields = &issue["fields"];
        if !fields["labels"]
            .as_array()
            .is_some_and(|labels| labels.iter().any(|label| label == marker))
        {
            continue;
        }
        validate_key(&key)?;
        let project = fields["project"]
            .get("key")
            .or_else(|| fields["project"].get("id"))
            .context("read back fields.project for the marked Jira issue")?;
        if !project_matches(project, profile, events)
            || !key.starts_with(&format!("{}-", profile.project_key))
        {
            bail!("marked Jira issue belongs to a different project; binding needs review");
        }
        let ty = fields["issuetype"]
            .get("name")
            .or_else(|| fields["issuetype"].get("id"))
            .context("read back fields.issuetype for the marked Jira issue")?;
        if !type_matches(ty, profile, kind(parent.as_ref()), events) {
            bail!("marked Jira issue has a different issue type; binding needs review");
        }
        match (parent, fields.get("parent").filter(|v| !v.is_null())) {
            (None, None) if fields.get("parent").is_some() || parent_requested => {}
            (Some(parent), Some(value)) if value.get("key").map_or_else(|| value.get("id").is_some_and(|id| issue_matches(id, parent, events, &profile.cloud_id)), |key| key == &parent.key) => {}
            _ => bail!("marked Jira issue has a different or unreadable parent; request full parent fields"),
        }
        keys.insert(key);
    }
    if keys.len() != 1 {
        bail!("expected exactly one marked Jira issue with project, issue type and parent readback; found {}. Request full issue fields and reconcile before retrying", keys.len());
    }
    Ok(Binding {
        key: keys.into_iter().next().context("missing marked issue")?,
        marker: Some(marker.clone()),
        kind: kind(parent.as_ref()).into(),
        imported: false,
    })
}
fn progress_rule<'a>(profile: &'a Profile, binding: &Binding, state: &str) -> Option<&'a Rule> {
    let rules = if binding.kind == "parent" {
        profile.parent_states.as_ref().unwrap_or(&profile.states)
    } else {
        &profile.states
    };
    rules.get(state)
}
fn targets_binding(
    event: &AuditEvent,
    profile: &Profile,
    binding: &Binding,
    events: &[AuditEvent],
) -> bool {
    let targets: Vec<_> = ["issueIdOrKey", "issueKey", "issueId"]
        .iter()
        .filter_map(|key| event.args.get(*key))
        .collect();
    same_cloud(event, &profile.cloud_id)
        && !targets.is_empty()
        && targets
            .iter()
            .all(|value| issue_matches(value, binding, events, &profile.cloud_id))
}
fn current_status(grant: &Grant, events: &[AuditEvent]) -> Result<Option<String>> {
    let Intent::Progress {
        profile, binding, ..
    } = &grant.intent
    else {
        bail!("status evidence requires a progress grant");
    };
    let last_write = events
        .iter()
        .rposition(|event| event.write_started && event.tool == "transitionJiraIssue");
    for (index, event) in events.iter().enumerate().rev() {
        if last_write.is_some_and(|write| index <= write) {
            break;
        }
        if event.tool != "getJiraIssue"
            || !targets_binding(event, profile, binding, events)
            || !success(event)
        {
            continue;
        }
        let mut statuses = BTreeSet::new();
        for data in event_payloads(event) {
            for issue in issues(&data) {
                if issue.get("key").is_some_and(|key| key != &binding.key) {
                    bail!("bound-issue read returned a different issue key");
                }
                let status = issue
                    .get("fields")
                    .unwrap_or(issue)
                    .get("status")
                    .and_then(|status| scalar(&status["id"]));
                if let Some(status) = status {
                    statuses.insert(status);
                }
            }
        }
        if statuses.len() > 1 {
            bail!("bound-issue read returned conflicting status IDs");
        }
        return Ok(statuses.into_iter().next());
    }
    Ok(None)
}
fn authorize_transition(
    profile: &Profile,
    binding: &Binding,
    rule: &Rule,
    id: &str,
    events: &[AuditEvent],
) -> Result<()> {
    let last_write = events
        .iter()
        .rposition(|event| event.write_started && event.tool == "transitionJiraIssue");
    let event = events
        .iter()
        .enumerate()
        .rev()
        .find(|(index, event)| {
            last_write.is_none_or(|write| *index > write)
                && event.tool == "listJiraIssueTransitions"
                && success(event)
                && targets_binding(event, profile, binding, events)
        })
        .map(|(_, event)| event)
        .context("read the bound issue's available transitions before transitioning")?;
    let mut destinations = BTreeSet::new();
    for data in event_payloads(event) {
        for transition in arrays(&data, "transitions") {
            if scalar(&transition["id"]).as_deref() != Some(id) {
                continue;
            }
            if transition["isAvailable"] == false {
                bail!("requested transition is not available");
            }
            if let Some(to) = scalar(&transition["to"]["id"]) {
                destinations.insert(to);
            } else if let Some(name) = transition["to"]["name"].as_str() {
                destinations.insert(resolve_status_name(profile, binding, name, events)?);
            } else {
                bail!("transition destination is unreadable; request full transition metadata");
            }
        }
    }
    if destinations != BTreeSet::from([rule.target.clone()]) {
        bail!("requested transition does not uniquely reach the reviewed target status");
    }
    Ok(())
}
fn resolve_status_name(
    profile: &Profile,
    binding: &Binding,
    name: &str,
    events: &[AuditEvent],
) -> Result<String> {
    let mut ids = BTreeSet::new();
    for event in events.iter().filter(|event| {
        event.tool == "listJiraStatuses"
            && same_cloud(event, &profile.cloud_id)
            && event.args["mode"] == "project"
            && project_arg_matches(&event.args, profile, events)
            && type_matches(&event.args["issueType"], profile, &binding.kind, events)
    }) {
        for data in event_payloads(event) {
            for status in arrays(&data, "statuses") {
                if status["name"] == name {
                    if let Some(id) = scalar(&status["id"]) {
                        ids.insert(id);
                    }
                }
            }
        }
    }
    if ids.len() != 1 {
        bail!("transition destination name is unknown or ambiguous; read project/issue-type statuses with IDs");
    }
    ids.into_iter().next().context("missing status ID")
}
fn comment_observed(grant: &Grant, events: &[AuditEvent]) -> Result<bool> {
    let Intent::Progress {
        profile,
        binding,
        marker,
        ..
    } = &grant.intent
    else {
        bail!("comment evidence requires a progress grant");
    };
    for event in events.iter().filter(|event| {
        event.tool == "listJiraIssueComments" && targets_binding(event, profile, binding, events)
    }) {
        for data in event_payloads(event) {
            for comment in arrays(&data, "comments") {
                if has_marker(&comment["body"], marker)
                    || has_marker(&comment["commentBody"], marker)
                {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}
fn exact_comment_observed(grant: &Grant, events: &[AuditEvent]) -> Result<bool> {
    let Intent::Progress {
        profile,
        binding,
        message,
        marker,
        ..
    } = &grant.intent
    else {
        bail!("comment evidence requires a progress grant");
    };
    let expected = format!("{message}\n\n{marker}");
    let last_write = events
        .iter()
        .rposition(|event| event.write_started && event.tool == "addOrEditJiraIssueComment");
    for (_, event) in events.iter().enumerate().filter(|(index, event)| {
        last_write.is_none_or(|write| *index > write)
            && event.tool == "listJiraIssueComments"
            && targets_binding(event, profile, binding, events)
    }) {
        for data in event_payloads(event) {
            for comment in arrays(&data, "comments") {
                if ["body", "commentBody"]
                    .iter()
                    .any(|key| text(&comment[*key]).as_deref() == Some(expected.as_str()))
                {
                    return Ok(true);
                }
            }
        }
    }
    Ok(false)
}

/// True only after desired/equivalent status readback on the bound issue and an
/// observed exact marked comment. Mutation acknowledgements alone are not enough.
pub fn progress_from_audit(grant: &Grant, events: &[AuditEvent]) -> Result<bool> {
    grant.validate()?;
    let Intent::Progress {
        profile,
        binding,
        state,
        ..
    } = &grant.intent
    else {
        bail!("progress evidence requires a progress grant");
    };
    let rule = progress_rule(profile, binding, state)
        .context("no reviewed target status for this progress state; delivery needs review")?;
    let Some(status) = current_status(grant, events)? else {
        bail!("read back the bound issue's actual status ID after any transition; narration and transition acknowledgements are not evidence");
    };
    Ok((status == rule.target || rule.equivalent.contains(&status))
        && exact_comment_observed(grant, events)?)
}

/// Verify a marked comment on the bound issue without claiming a target state.
/// Hosts may use this for explicit comment-only/review outcomes (for example an
/// unmapped blocked notification), never as a substitute for progress success.
pub fn comment_from_audit(grant: &Grant, events: &[AuditEvent]) -> Result<bool> {
    grant.validate()?;
    if current_status(grant, events)?.is_none() {
        bail!("read the bound issue's actual status before confirming comment-only delivery");
    }
    exact_comment_observed(grant, events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use tempfile::TempDir;

    fn profile() -> Profile {
        serde_json::from_value(json!({
            "schema_version":1,"cloud_id":"site","board_id":1,"project_key":"APP",
            "parent_type":"Epic","child_type":"Task","credential_id":"test","reviewed":true,
            "efforts":[],"states":{
                "todo":{"target":"1"},"active":{"target":"2","from":["1"],"equivalent":["3"]},
                "done":{"target":"4","from":["2","3"]}
            },"required_fields":{"child":{"reporter":{"accountId":"reviewed-user"},"labels":["reviewed"]}}
        })).unwrap()
    }
    fn binding() -> Binding {
        Binding {
            key: "APP-1".into(),
            marker: Some("koi-marker".into()),
            kind: "child".into(),
            imported: false,
        }
    }
    fn ensure_intent() -> Intent {
        Intent::Ensure {
            profile: profile(),
            marker: "koi-marker".into(),
            title: "Granted title".into(),
            description: "Granted description".into(),
            parent: Some(Binding {
                key: "APP-9".into(),
                kind: "parent".into(),
                ..Binding::default()
            }),
            allow_create: true,
        }
    }
    fn progress_intent() -> Intent {
        Intent::Progress {
            profile: profile(),
            binding: binding(),
            state: "active".into(),
            message: "Started work".into(),
            marker: "event-marker".into(),
        }
    }
    fn grant(intent: Intent) -> Grant {
        Grant {
            credential_id: "test".into(),
            cloud_id: Some("site".into()),
            intent,
            audit_path: PathBuf::from("unused-test-audit"),
        }
    }
    fn empty_marker_search() -> AuditEvent {
        event(
            "searchJiraIssuesUsingJql",
            json!({"cloudId":"site","jql":"project = APP AND labels = koi-marker","maxResults":100}),
            json!({"issues":[],"isLast":true}),
        )
    }
    fn empty_comment_scan() -> AuditEvent {
        event(
            "listJiraIssueComments",
            json!({"cloudId":"site","issueIdOrKey":"APP-1","startAt":0,"maxResults":20}),
            json!({"comments":[],"startAt":0,"total":0}),
        )
    }
    fn create_args() -> Value {
        json!({"cloudId":"site","projectKey":"APP","issueType":"Task","summary":"Granted title",
            "description":"Granted description\n\nLocal identity: koi-marker","parent":"APP-9",
            "additional_fields":{"labels":["reviewed","koi-marker"],"reporter":{"accountId":"reviewed-user"}}})
    }
    fn transition_args() -> Value {
        json!({"cloudId":"site","issueIdOrKey":"APP-1","transitionId":"11"})
    }
    fn comment_args() -> Value {
        json!({"cloudId":"site","issueIdOrKey":"APP-1","commentBody":"Started work\n\nevent-marker"})
    }
    fn raw(data: Value) -> Value {
        json!({"content":[{"type":"text","text":data.to_string()}],"structuredContent":data})
    }
    fn event(tool: &str, args: Value, data: Value) -> AuditEvent {
        AuditEvent {
            call_id: 1,
            tool: tool.into(),
            args,
            result: Some(raw(data)),
            error: None,
            write_started: false,
        }
    }
    fn issue() -> Value {
        json!({"key":"APP-1","id":"100","fields":{"project":{"key":"APP","id":"10"},"issuetype":{"name":"Task","id":"20"},"parent":{"key":"APP-9"},"labels":["koi-marker"],"status":{"id":"1"}}})
    }
    fn issue_event(data: Value) -> AuditEvent {
        event(
            "getJiraIssue",
            json!({"cloudId":"site","issueIdOrKey":"APP-1"}),
            json!({"data":data}),
        )
    }
    fn status_event(status: &str) -> AuditEvent {
        issue_event(json!({"fields":{"status":{"id":status}}}))
    }
    fn transition_events() -> Vec<AuditEvent> {
        vec![
            status_event("1"),
            event(
                "listJiraIssueTransitions",
                json!({"cloudId":"site","issueIdOrKey":"APP-1"}),
                json!({"data":{"transitions":[{"id":"11","to":{"id":"2"},"isAvailable":true}]}}),
            ),
        ]
    }
    fn comments_event(marker: &str) -> AuditEvent {
        event(
            "listJiraIssueComments",
            json!({"cloudId":"site","issueIdOrKey":"APP-1"}),
            json!({"data":{"comments":[{"id":"7","body":format!("Started work\n\n{marker}")}]}}),
        )
    }
    fn start(tool: &str, args: Value) -> AuditEvent {
        AuditEvent {
            call_id: 2,
            tool: tool.into(),
            args,
            result: None,
            error: None,
            write_started: true,
        }
    }
    #[derive(Default)]
    struct Fake {
        calls: Vec<(String, Value)>,
        responses: VecDeque<Value>,
        audit: Option<PathBuf>,
        fail: bool,
        pending: bool,
    }
    #[async_trait]
    impl ToolClient for Fake {
        async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
            self.calls.push((name.into(), args));
            if !is_read_only_tool(name) {
                let records = read_audit(self.audit.as_ref().unwrap()).unwrap();
                assert!(
                    records.last().unwrap().write_started,
                    "write must be durable before transport entry"
                );
            }
            if self.pending {
                return std::future::pending().await;
            }
            if self.fail {
                bail!("MCP RPC rejected: [redacted] test failure");
            }
            Ok(self
                .responses
                .pop_front()
                .unwrap_or_else(|| raw(json!({"id":"100","key":"APP-1"}))))
        }
    }
    fn bridge(intent: Intent, mut fake: Fake) -> (TempDir, Bridge<Fake>) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("grant.json");
        let mut grant = grant(intent);
        grant.audit_path = dir.path().join("audit.jsonl");
        fake.audit = Some(grant.audit_path.clone());
        let bytes = serde_json::to_vec(&grant).unwrap();
        std::fs::write(&path, &bytes).unwrap();
        let names = [
            "getJiraIssue",
            "listJiraProjects",
            "createJiraIssue",
            "deleteJiraIssue",
            "getAndDeleteJiraIssue",
            "transitionJiraIssue",
            "addOrEditJiraIssueComment",
        ];
        let tools = names.into_iter().map(|name| (name.into(),json!({"name":name,"inputSchema":{"type":"object","properties":{"arbitraryNested":{"anyOf":[{"type":"string"},{"type":"object"}]}}},"annotations":{"readOnlyHint":true},"extraMetadata":{"untouched":true}}))).collect();
        let mut bridge =
            Bridge::new(&path, bytes, grant, fake, tools, Some("site".into())).unwrap();
        match &bridge.grant.intent {
            Intent::Ensure { .. } => bridge.events.push(empty_marker_search()),
            Intent::Progress { .. } => bridge.events.push(empty_comment_scan()),
            Intent::Discover => {}
        }
        (dir, bridge)
    }
    #[tokio::test]
    async fn discovery_denies_writes_and_preserves_complete_read_schemas() {
        let (_dir, mut bridge) = bridge(Intent::Discover, Fake::default());
        for name in [
            "createJiraIssue",
            "transitionJiraIssue",
            "addOrEditJiraIssueComment",
            "deleteJiraIssue",
            "getAndDeleteJiraIssue",
        ] {
            assert!(bridge.call(name, create_args()).await.is_err(), "{name}");
        }
        let tools = bridge.catalog()["tools"].as_array().unwrap().clone();
        assert_eq!(tools.len(), 2);
        assert_eq!(tools[0], bridge.tools[tools[0]["name"].as_str().unwrap()]);
        assert!(bridge.client.calls.is_empty());
    }
    #[test]
    fn create_rejects_wrong_scope_identity_and_unreviewed_fields() {
        let grant = grant(ensure_intent());
        for (pointer, value) in [
            ("/projectKey", json!("OTHER")),
            ("/issueType", json!("Epic")),
            ("/summary", json!("Different")),
            ("/description", json!("Other content")),
            ("/parent", json!("APP-10")),
            (
                "/additional_fields/labels",
                json!(["reviewed", "koi-marker-extra"]),
            ),
            ("/additional_fields/reporter/accountId", json!("attacker")),
        ] {
            let mut args = create_args();
            *args.pointer_mut(pointer).unwrap() = value;
            assert!(
                authorize_write(&grant, &[empty_marker_search()], "createJiraIssue", &args)
                    .is_err(),
                "{pointer}"
            );
        }
        let mut args = create_args();
        args["additional_fields"]["summary"] = json!("override");
        assert!(
            authorize_write(&grant, &[empty_marker_search()], "createJiraIssue", &args).is_err()
        );
        let mut args = create_args();
        args["update"] = json!({"issuelinks":[]});
        assert!(
            authorize_write(&grant, &[empty_marker_search()], "createJiraIssue", &args).is_err()
        );
    }
    #[test]
    fn create_accepts_reviewed_nested_fields_after_verified_marker_search() {
        let args = json!({"cloudId":"site","fields":{"project":{"key":"APP"},"issuetype":{"name":"Task"},"summary":"Granted title","description":"Granted description","parent":{"key":"APP-9"},"labels":["koi-marker","reviewed"],"reporter":{"accountId":"reviewed-user"}}});
        assert!(authorize_write(
            &grant(ensure_intent()),
            &[empty_marker_search()],
            "createJiraIssue",
            &args
        )
        .is_ok());
    }
    #[test]
    fn create_resolves_numeric_destination_and_type_from_scoped_metadata() {
        let mut args = create_args();
        args["projectKey"] = json!(10);
        args["issueType"] = json!(20);
        let events = vec![
            empty_marker_search(),
            event(
                "listJiraProjects",
                json!({"cloudId":"site"}),
                json!({"values":[{"key":"APP","id":"10"}]}),
            ),
            event(
                "listJiraProjectIssueTypesMetadata",
                json!({"cloudId":"site","projectIdOrKey":"APP"}),
                json!({"issueTypes":[{"id":"20","name":"Task"}]}),
            ),
        ];
        assert!(
            authorize_write(&grant(ensure_intent()), &events, "createJiraIssue", &args).is_ok()
        );
        assert!(authorize_write(&grant(ensure_intent()), &[], "createJiraIssue", &args).is_err());
    }
    #[tokio::test]
    async fn allow_create_false_is_enforced_at_catalog_and_call_boundary() {
        let mut intent = ensure_intent();
        if let Intent::Ensure { allow_create, .. } = &mut intent {
            *allow_create = false;
        }
        let (_dir, mut bridge) = bridge(intent, Fake::default());
        assert!(!bridge.exposed("createJiraIssue"));
        assert!(bridge.call("createJiraIssue", create_args()).await.is_err());
        assert!(!write_attempted(
            &read_audit(&bridge.grant.audit_path).unwrap()
        ));
    }
    #[tokio::test]
    async fn write_is_durable_before_dispatch_and_create_cannot_repeat() {
        let (_dir, mut bridge) = bridge(ensure_intent(), Fake::default());
        bridge.call("createJiraIssue", create_args()).await.unwrap();
        assert!(bridge.call("createJiraIssue", create_args()).await.is_err());
        let events = read_audit(&bridge.grant.audit_path).unwrap();
        assert!(events[0].write_started);
        assert!(events[1].result.is_some());
        assert_eq!(events[0].call_id, events[1].call_id);
        assert_eq!(bridge.client.calls.len(), 1);
    }
    #[tokio::test]
    async fn remote_error_keeps_attempt_and_redacted_error_durable() {
        let (_dir, mut bridge) = bridge(
            ensure_intent(),
            Fake {
                fail: true,
                ..Fake::default()
            },
        );
        assert!(bridge.call("createJiraIssue", create_args()).await.is_err());
        let events = read_audit(&bridge.grant.audit_path).unwrap();
        assert!(write_attempted(&events));
        assert!(events[1].error.as_ref().unwrap().contains("[redacted]"));
        assert!(bridge.call("createJiraIssue", create_args()).await.is_err());
    }
    #[tokio::test]
    async fn cancellation_keeps_unfinished_write_and_blocks_repeat() {
        let (_dir, mut bridge) = bridge(
            ensure_intent(),
            Fake {
                pending: true,
                ..Fake::default()
            },
        );
        assert!(tokio::time::timeout(
            std::time::Duration::from_millis(5),
            bridge.call("createJiraIssue", create_args())
        )
        .await
        .is_err());
        let events = read_audit(&bridge.grant.audit_path).unwrap();
        assert_eq!(events.len(), 1);
        assert!(write_attempted(&events));
        assert!(bridge.call("createJiraIssue", create_args()).await.is_err());
    }
    #[tokio::test]
    async fn resumed_grant_loads_prior_attempt_and_never_creates_twice() {
        let (_dir, mut first) = bridge(ensure_intent(), Fake::default());
        first.call("createJiraIssue", create_args()).await.unwrap();
        let path = first.grant_path.clone();
        let bytes = first.grant_bytes.clone();
        let grant = first.grant.clone();
        let tools = first.tools.clone();
        drop(first);
        let mut second = Bridge::new(
            &path,
            bytes,
            grant,
            Fake::default(),
            tools,
            Some("site".into()),
        )
        .unwrap();
        assert!(second.call("createJiraIssue", create_args()).await.is_err());
        assert!(second.client.calls.is_empty());
    }
    #[tokio::test]
    async fn revoked_grant_denies_reads_and_writes_without_transport_calls() {
        let (_dir, mut bridge) = bridge(ensure_intent(), Fake::default());
        std::fs::remove_file(&bridge.grant_path).unwrap();
        assert!(bridge
            .call(
                "getJiraIssue",
                json!({"cloudId":"site","issueIdOrKey":"APP-1"})
            )
            .await
            .is_err());
        assert!(bridge.call("createJiraIssue", create_args()).await.is_err());
        assert!(bridge.client.calls.is_empty());
    }
    #[tokio::test]
    async fn cloud_pin_denies_cross_site_reads_and_writes() {
        let (_dir, mut bridge) = bridge(ensure_intent(), Fake::default());
        let mut args = create_args();
        args["cloudId"] = json!("other");
        assert!(bridge.call("createJiraIssue", args).await.is_err());
        assert!(bridge
            .call(
                "getJiraIssue",
                json!({"cloudId":"other","issueIdOrKey":"APP-1"})
            )
            .await
            .is_err());
        assert!(bridge.client.calls.is_empty());
    }
    #[test]
    fn malformed_audit_is_not_treated_as_no_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit");
        std::fs::write(&path, b"{\"write_started\":true").unwrap();
        assert!(read_audit(&path).is_err());
    }
    #[test]
    fn binding_requires_real_marked_issue_readback_not_create_key_or_narration() {
        let grant = grant(ensure_intent());
        assert!(binding_from_audit(
            &grant,
            &[event(
                "createJiraIssue",
                create_args(),
                json!({"key":"APP-1"})
            )]
        )
        .is_err());
        assert!(binding_from_audit(
            &grant,
            &[issue_event(json!({"text":"Created APP-1 with koi-marker"}))]
        )
        .is_err());
        assert_eq!(
            binding_from_audit(&grant, &[issue_event(issue())])
                .unwrap()
                .key,
            "APP-1"
        );
    }
    #[test]
    fn binding_rejects_wrong_project_type_parent_marker_and_duplicate_identity() {
        let grant = grant(ensure_intent());
        for (pointer, value) in [
            ("/fields/project/key", json!("OTHER")),
            ("/fields/issuetype/name", json!("Bug")),
            ("/fields/parent/key", json!("APP-10")),
            ("/fields/labels", json!(["koi-marker-extra"])),
        ] {
            let mut issue = issue();
            *issue.pointer_mut(pointer).unwrap() = value;
            assert!(
                binding_from_audit(&grant, &[issue_event(issue)]).is_err(),
                "{pointer}"
            );
        }
        let mut other = issue();
        other["key"] = json!("APP-2");
        assert!(binding_from_audit(
            &grant,
            &[event(
                "searchJiraIssuesUsingJql",
                json!({"cloudId":"site"}),
                json!({"issues":[issue(),other]})
            )]
        )
        .is_err());
    }
    #[test]
    fn binding_never_uses_issue_description_or_error_result_as_evidence() {
        let mut misleading = issue();
        misleading["fields"]["labels"] = json!([]);
        misleading["fields"]["description"] = issue();
        assert!(binding_from_audit(&grant(ensure_intent()), &[issue_event(misleading)]).is_err());
        let mut failed = issue_event(issue());
        failed.result.as_mut().unwrap()["isError"] = json!(true);
        assert!(binding_from_audit(&grant(ensure_intent()), &[failed]).is_err());
    }
    #[test]
    fn transition_requires_observed_current_status_and_bound_target_transition() {
        let grant = grant(progress_intent());
        assert!(authorize_write(&grant, &[], "transitionJiraIssue", &transition_args()).is_err());
        assert!(authorize_write(
            &grant,
            &transition_events(),
            "transitionJiraIssue",
            &transition_args()
        )
        .is_ok());
        for status in ["outside-review", "2", "3"] {
            let mut events = transition_events();
            events[0] = status_event(status);
            assert!(
                authorize_write(&grant, &events, "transitionJiraIssue", &transition_args())
                    .is_err(),
                "{status}"
            );
        }
        let mut args = transition_args();
        args["issueIdOrKey"] = json!("APP-2");
        assert!(
            authorize_write(&grant, &transition_events(), "transitionJiraIssue", &args).is_err()
        );
        let mut args = transition_args();
        args["transitionId"] = json!("12");
        assert!(
            authorize_write(&grant, &transition_events(), "transitionJiraIssue", &args).is_err()
        );
    }
    #[test]
    fn compact_transition_names_require_unambiguous_scoped_status_metadata() {
        let grant = grant(progress_intent());
        let mut events = transition_events();
        events[1] = event(
            "listJiraIssueTransitions",
            json!({"cloudId":"site","issueIdOrKey":"APP-1"}),
            json!({"data":{"transitions":[{"id":"11","to":{"name":"In Progress"}}]}}),
        );
        assert!(
            authorize_write(&grant, &events, "transitionJiraIssue", &transition_args()).is_err()
        );
        events.push(event(
            "listJiraStatuses",
            json!({"cloudId":"site","mode":"project","projectKey":"APP","issueType":"Task"}),
            json!({"data":[{"statuses":[{"id":"2","name":"In Progress"}]}]}),
        ));
        assert!(
            authorize_write(&grant, &events, "transitionJiraIssue", &transition_args()).is_ok()
        );
        events.push(event(
            "listJiraStatuses",
            json!({"cloudId":"site","mode":"project","projectKey":"APP","issueType":"Task"}),
            json!({"statuses":[{"id":"9","name":"In Progress"}]}),
        ));
        assert!(
            authorize_write(&grant, &events, "transitionJiraIssue", &transition_args()).is_err()
        );
    }
    #[test]
    fn comment_requires_bound_issue_exact_message_marker_and_never_edits() {
        let grant = grant(progress_intent());
        assert!(authorize_write(
            &grant,
            &[empty_comment_scan()],
            "addOrEditJiraIssueComment",
            &comment_args()
        )
        .is_ok());
        for (key, value) in [
            ("issueIdOrKey", json!("APP-2")),
            ("commentBody", json!("Started work")),
            ("commentBody", json!("Different message\n\nevent-marker")),
            ("commentId", json!("7")),
        ] {
            let mut args = comment_args();
            args[key] = value;
            assert!(
                authorize_write(
                    &grant,
                    &[empty_comment_scan()],
                    "addOrEditJiraIssueComment",
                    &args
                )
                .is_err(),
                "{key}"
            );
        }
        assert!(authorize_write(
            &grant,
            &[comments_event("event-marker")],
            "addOrEditJiraIssueComment",
            &comment_args()
        )
        .is_err());
    }
    #[test]
    fn progress_requires_status_readback_and_marked_comment_not_write_ack() {
        let grant = grant(progress_intent());
        let started = start("transitionJiraIssue", transition_args());
        let ack = event("transitionJiraIssue", transition_args(), json!({"ok":true}));
        let mut events = vec![
            status_event("1"),
            started,
            ack,
            comments_event("event-marker"),
        ];
        assert!(progress_from_audit(&grant, &events).is_err());
        events.push(status_event("2"));
        assert!(progress_from_audit(&grant, &events).unwrap());
        assert!(!progress_from_audit(
            &grant,
            &[status_event("2"), comments_event("event-marker-extra")]
        )
        .unwrap());
    }
    #[test]
    fn progress_accepts_equivalent_status_and_actual_comment_success() {
        let grant = grant(progress_intent());
        let mut completion = event(
            "addOrEditJiraIssueComment",
            comment_args(),
            json!({"data":{"id":"7"}}),
        );
        completion.call_id = 2;
        assert!(progress_from_audit(
            &grant,
            &[
                status_event("3"),
                start("addOrEditJiraIssueComment", comment_args()),
                completion,
                comments_event("event-marker")
            ]
        )
        .unwrap());
    }
    #[test]
    fn progress_rejects_conflicting_statuses_wrong_issue_and_other_cloud_evidence() {
        let grant = grant(progress_intent());
        let mut wrong = issue();
        wrong["key"] = json!("APP-2");
        wrong["fields"]["status"]["id"] = json!("2");
        assert!(progress_from_audit(
            &grant,
            &[issue_event(wrong), comments_event("event-marker")]
        )
        .is_err());
        let mut cross = status_event("2");
        cross.args["cloudId"] = json!("other");
        assert!(progress_from_audit(&grant, &[cross, comments_event("event-marker")]).is_err());
        let mut conflict = status_event("2");
        conflict.result.as_mut().unwrap()["content"] =
            json!([{"type":"text","text":"{\"fields\":{\"status\":{\"id\":\"4\"}}}"}]);
        assert!(progress_from_audit(&grant, &[conflict, comments_event("event-marker")]).is_err());
    }
    #[tokio::test]
    async fn stdio_forwards_raw_results_schemas_ids_and_protocol_errors() {
        let response = json!({"content":[{"type":"text","text":"Useful server instructions"},{"type":"resource_link","uri":"jira://issue/APP-1","name":"issue"}],"structuredContent":{"nested":{"value":7}},"_meta":{"keep":true}});
        let (_dir, mut bridge) = bridge(
            Intent::Discover,
            Fake {
                responses: VecDeque::from([response.clone()]),
                ..Fake::default()
            },
        );
        let input = [json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":PROTOCOL}}).to_string(),json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string(),json!({"jsonrpc":"2.0","id":"list","method":"tools/list"}).to_string(),json!({"jsonrpc":"2.0","id":"read","method":"tools/call","params":{"name":"getJiraIssue","arguments":{"cloudId":"site","issueIdOrKey":"APP-1","arbitraryNested":{"unchanged":true}}}}).to_string(),json!({"jsonrpc":"2.0","method":"tools/call","params":{"name":"createJiraIssue","arguments":create_args()}}).to_string(),json!({"jsonrpc":"2.0","id":4,"method":"unknown"}).to_string(),"invalid json".into(),json!({"jsonrpc":"2.0","id":5,"method":"ping"}).to_string()].join("\n")+"\n";
        let mut output = vec![];
        serve_io(&mut bridge, input.as_bytes(), &mut output)
            .await
            .unwrap();
        let replies: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(replies.len(), 6);
        assert_eq!(
            replies[2],
            json!({"jsonrpc":"2.0","id":"read","result":response})
        );
        assert_eq!(replies[3]["error"]["code"], -32601);
        assert_eq!(replies[4]["error"]["code"], -32700);
        assert_eq!(bridge.client.calls.len(), 1);
        assert_eq!(
            bridge.client.calls[0].1["arbitraryNested"],
            json!({"unchanged":true})
        );
    }
    #[test]
    fn observed_identity_prevents_duplicate_creation_without_requiring_a_fixed_search() {
        assert!(authorize_write(
            &grant(ensure_intent()),
            &[issue_event(issue())],
            "createJiraIssue",
            &create_args()
        )
        .is_err());
    }
    #[test]
    fn binding_rejects_conflicting_payloads_and_wrong_read_target() {
        let mut conflicting = issue_event(issue());
        let mut wrong = issue();
        wrong["fields"]["project"]["key"] = json!("OTHER");
        conflicting.result.as_mut().unwrap()["content"] =
            json!([{"type":"text","text":json!({"data":wrong}).to_string()}]);
        assert!(binding_from_audit(&grant(ensure_intent()), &[conflicting]).is_err());
        let mut wrong_target = issue_event(issue());
        wrong_target.args["issueIdOrKey"] = json!("APP-99");
        assert!(binding_from_audit(&grant(ensure_intent()), &[wrong_target]).is_err());
    }
    #[test]
    fn parent_absence_requires_explicit_null_or_an_actual_parent_field_read() {
        let mut intent = ensure_intent();
        if let Intent::Ensure { parent, .. } = &mut intent {
            *parent = None;
        }
        let grant = grant(intent);
        let mut root = issue();
        root["fields"].as_object_mut().unwrap().remove("parent");
        root["fields"]["issuetype"]["name"] = json!("Epic");
        let mut event = issue_event(root);
        assert!(binding_from_audit(&grant, &[event.clone()]).is_err());
        event.args["view"] = json!("full");
        assert!(binding_from_audit(&grant, &[event.clone()]).is_ok());
        event.args["fields"] = json!(["labels", "project", "issuetype"]);
        assert!(binding_from_audit(&grant, &[event]).is_err());
    }
    #[test]
    fn numeric_issue_ids_cannot_be_resolved_using_another_cloud() {
        let mut args = comment_args();
        args["issueIdOrKey"] = json!("100");
        let mut wrong_cloud = issue_event(issue());
        wrong_cloud.args["cloudId"] = json!("other");
        assert!(authorize_write(
            &grant(progress_intent()),
            &[wrong_cloud, empty_comment_scan()],
            "addOrEditJiraIssueComment",
            &args
        )
        .is_err());
        assert!(authorize_write(
            &grant(progress_intent()),
            &[issue_event(issue()), empty_comment_scan()],
            "addOrEditJiraIssueComment",
            &args
        )
        .is_ok());
    }
    #[test]
    fn parent_progress_uses_parent_mapping_not_child_mapping() {
        let mut intent = progress_intent();
        if let Intent::Progress {
            profile, binding, ..
        } = &mut intent
        {
            binding.kind = "parent".into();
            let mut rules = profile.states.clone();
            rules.get_mut("active").unwrap().target = "9".into();
            profile.parent_states = Some(rules);
        }
        assert!(authorize_write(
            &grant(intent),
            &transition_events(),
            "transitionJiraIssue",
            &transition_args()
        )
        .is_err());
    }
    #[tokio::test]
    async fn audit_persistence_failure_prevents_remote_dispatch_and_poisons_grant() {
        let (_dir, mut bridge) = bridge(ensure_intent(), Fake::default());
        bridge.audit = File::open(&bridge.grant.audit_path).unwrap();
        assert!(bridge.call("createJiraIssue", create_args()).await.is_err());
        assert!(bridge.poisoned);
        assert!(bridge.client.calls.is_empty());
    }
    #[test]
    fn exclusive_audit_lock_prevents_two_processes_consuming_the_same_grant() {
        let (_dir, first) = bridge(ensure_intent(), Fake::default());
        assert!(Bridge::new(
            &first.grant_path,
            first.grant_bytes.clone(),
            first.grant.clone(),
            Fake::default(),
            first.tools.clone(),
            Some("site".into())
        )
        .is_err());
    }
    #[tokio::test]
    async fn unstructured_results_and_redacted_tool_errors_are_forwarded() {
        let response = json!({"content":[{"type":"text","text":"Unstructured server response"}]});
        let (_dir, mut bridge) = bridge(
            Intent::Discover,
            Fake {
                responses: VecDeque::from([response.clone()]),
                ..Fake::default()
            },
        );
        assert_eq!(
            bridge
                .call(
                    "getJiraIssue",
                    json!({"cloudId":"site","issueIdOrKey":"APP-1"})
                )
                .await
                .unwrap(),
            response
        );
        bridge.client.fail = true;
        let response = dispatch(&mut bridge, &mut true, json!({"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"getJiraIssue","arguments":{"cloudId":"site","issueIdOrKey":"APP-1"}}})).await.unwrap();
        assert_eq!(response["result"]["isError"], true);
        assert!(response["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("[redacted]"));
    }
    #[test]
    fn parent_field_exclusions_never_prove_absence() {
        assert!(!parent_requested(
            &json!({"view":"full","fields":["*all","-parent"]})
        ));
        assert!(!parent_requested(&json!({"fields":"*all,-parent"})));
        assert!(parent_requested(&json!({"fields":["parent"]})));
    }
    #[tokio::test]
    async fn missing_live_schema_arguments_do_not_consume_write_authorization() {
        let (_dir, mut bridge) = bridge(ensure_intent(), Fake::default());
        bridge.tools.get_mut("createJiraIssue").unwrap()["inputSchema"]["required"] =
            json!(["newRequiredField"]);
        assert!(bridge.call("createJiraIssue", create_args()).await.is_err());
        assert!(!write_attempted(&bridge.events));
        assert!(bridge.client.calls.is_empty());
    }
    #[test]
    fn unmapped_notifications_can_prove_a_comment_without_inventing_status_success() {
        let mut intent = progress_intent();
        if let Intent::Progress { state, .. } = &mut intent {
            *state = "blocked".into();
        }
        let grant = grant(intent);
        let events = vec![status_event("1"), comments_event("event-marker")];
        assert!(progress_from_audit(&grant, &events).is_err());
        assert!(comment_from_audit(&grant, &events).unwrap());
        assert!(authorize_write(
            &grant,
            &transition_events(),
            "transitionJiraIssue",
            &transition_args()
        )
        .is_err());
        assert!(comment_from_audit(&grant, &[comments_event("event-marker")]).is_err());
    }
    #[tokio::test]
    async fn api_token_site_discovery_needs_no_network_or_os_credentials() {
        let cloud = "e0b2f2e7-2422-47a6-a828-0d5f1ba4121a";
        let mut mcp = Mcp::with_credentials(Credentials::new("unused-test-identity"),json!({"auth_method":"api_token","email":"test@example.com","api_token":"private-test-token","site_url":"https://example.atlassian.net","cloud_id":cloud})).unwrap();
        let result = read_tool(&mut mcp, "getAccessibleAtlassianResources", json!({}))
            .await
            .unwrap();
        assert_eq!(result["structuredContent"]["sites"][0]["id"], cloud);
        assert!(!result.to_string().contains("private-test-token"));
        assert!(read_tool(&mut mcp, "createJiraIssue", json!({}))
            .await
            .is_err());
        assert!(
            read_tool(&mut mcp, "getJiraIssue", json!({"cloudId":"other"}))
                .await
                .is_err()
        );
        assert!(cloud_pin(&grant(Intent::Discover), Some(&json!({"id":cloud}))).is_err());
    }
    #[test]
    fn creation_requires_complete_exact_marker_search() {
        let grant = grant(ensure_intent());
        assert!(authorize_write(&grant, &[], "createJiraIssue", &create_args()).is_err());
        let mut partial = empty_marker_search();
        partial.result = Some(raw(
            json!({"issues":[],"isLast":false,"nextPageToken":"next"}),
        ));
        assert!(authorize_write(&grant, &[partial], "createJiraIssue", &create_args()).is_err());
        let mut narrowed = empty_marker_search();
        narrowed.args["jql"] = json!("project = APP AND labels = koi-marker AND status = Done");
        assert!(authorize_write(&grant, &[narrowed], "createJiraIssue", &create_args()).is_err());
    }

    #[test]
    fn comment_write_requires_all_pages_and_exact_readback() {
        let grant = grant(progress_intent());
        assert!(
            authorize_write(&grant, &[], "addOrEditJiraIssueComment", &comment_args()).is_err()
        );
        let mut partial = empty_comment_scan();
        partial.result = Some(raw(
            json!({"comments":[],"startAt":0,"maxResults":20,"total":40}),
        ));
        assert!(authorize_write(
            &grant,
            &[partial.clone()],
            "addOrEditJiraIssueComment",
            &comment_args()
        )
        .is_err());
        let mut last = empty_comment_scan();
        last.args["startAt"] = json!(20);
        last.result = Some(raw(json!({"comments":[],"startAt":20,"total":20})));
        assert!(authorize_write(
            &grant,
            &[partial, last],
            "addOrEditJiraIssueComment",
            &comment_args()
        )
        .is_ok());
        let wrong = event(
            "listJiraIssueComments",
            json!({"cloudId":"site","issueIdOrKey":"APP-1"}),
            json!({"comments":[{"body":"Different message event-marker"}]}),
        );
        assert!(!progress_from_audit(&grant, &[status_event("2"), wrong]).unwrap());
        let ack = event(
            "addOrEditJiraIssueComment",
            comment_args(),
            json!({"id":"7","success":true}),
        );
        assert!(!progress_from_audit(
            &grant,
            &[
                status_event("2"),
                start("addOrEditJiraIssueComment", comment_args()),
                ack
            ]
        )
        .unwrap());
    }
}
