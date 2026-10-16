//! Explicit connection management and standalone publication commands.
use super::{
    jira::Jira,
    mcp::{objects, required, ToolClient},
    publish::{self, Binding, Receipts},
    *,
};
use crate::{board, operations};
use anyhow::{bail, Context, Result};
use clap::{Args as ClapArgs, ValueEnum};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Action {
    Setup,
    Prepare,
    Review,
    Resolve,
    Import,
    Sync,
    Status,
    Verified,
    Watch,
}
#[derive(Clone, Debug, ClapArgs)]
pub struct Args {
    #[arg(value_enum)]
    pub action: Action,
    #[arg(long)]
    pub input: Option<PathBuf>,
    /// Jira board link used for read-only connection preparation.
    #[arg(long)]
    pub board_url: Option<String>,
    /// Host ACP agent used for Jira discovery/publication; defaults to the saved publisher.
    #[arg(long)]
    pub agent: Option<String>,
    /// Optional model override for the host publishing agent.
    #[arg(long)]
    pub model: Option<String>,
    /// Hash of the prepared connection explicitly approved by the user.
    #[arg(long)]
    pub approve: Option<String>,
    /// Named OAuth-authenticated Jira MCP connection in the publishing agent host.
    #[arg(long)]
    pub mcp_server: Option<String>,
    #[arg(long)]
    pub phase: Option<String>,
    #[arg(long)]
    pub commit: Option<String>,
    #[arg(long, default_value_t = 15)]
    pub interval: u64,
}
impl Args {
    pub fn new(action: Action) -> Self {
        Self {
            action,
            input: None,
            board_url: None,
            agent: None,
            model: None,
            approve: None,
            mcp_server: None,
            phase: None,
            commit: None,
            interval: 15,
        }
    }
}
fn prompt(label: &str) -> Result<String> {
    print!("{label}");
    io::stdout().flush()?;
    let mut value = String::new();
    io::stdin().read_line(&mut value)?;
    Ok(value.trim().into())
}
fn confirm(label: &str) -> Result<()> {
    if prompt(label)? != "yes" {
        bail!("review cancelled; no settings saved");
    }
    Ok(())
}
fn input_value(args: &Args) -> Result<Value> {
    Ok(serde_json::from_slice(&std::fs::read(
        args.input.as_ref().context("--input is required")?,
    )?)?)
}
fn save_profile(
    wf: &Path,
    b: &Board,
    profile: &Profile,
    previous_hash: Option<&str>,
) -> Result<()> {
    profile.validate()?;
    super::agent::Settings::from_profile(Some(profile))?;
    for effort in &profile.efforts {
        profile.for_effort(effort)?;
    }
    let home = crate::project_home_of(wf);
    let _publication = publication_lock(&home)?;
    let _lock = board::lock(&home)?;
    if board::read(&board::path(wf))?.revision != b.revision {
        bail!("board changed during publication review; reopen setup");
    }
    if let Some(expected) = previous_hash {
        if super::setup::profile_hash(existing_profile(wf)?.as_ref())? != expected {
            bail!("Jira configuration changed during review; prepare again");
        }
    }
    let path = home.join("adapters/jira.json");
    match std::fs::read(&path) {
        Ok(bytes) => {
            let previous: Profile = serde_json::from_slice(&bytes)?;
            if previous.cloud_id != profile.cloud_id
                || previous.board_id != profile.board_id
                || previous.project_key != profile.project_key
            {
                bail!("existing Jira connection differs; reconcile its remote bindings before changing destinations");
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    board::atomic_write(&path, &serde_json::to_vec_pretty(profile)?)
}
fn existing_profile(wf: &Path) -> Result<Option<Profile>> {
    let path = crate::project_home_of(wf).join("adapters/jira.json");
    match std::fs::read(path) {
        Ok(bytes) => {
            let profile: Profile = serde_json::from_slice(&bytes)?;
            profile.validate()?;
            Ok(Some(profile))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}
fn preparation_settings(args: &Args, previous: Option<&Profile>) -> Result<super::agent::Settings> {
    // Legacy settings are preferences for explicit reconnection, never silently used by sync.
    let mut settings = previous
        .and_then(|profile| profile.extra.get("publisher"))
        .map(|value| serde_json::from_value::<super::agent::Settings>(value.clone()))
        .transpose()
        .context("invalid previous publisher settings")?
        .unwrap_or_default();
    if let Some(agent) = &args.agent {
        settings.agent.clone_from(agent);
    }
    if let Some(model) = &args.model {
        settings.model = Some(model.clone());
    }
    if let Some(server) = &args.mcp_server {
        settings.mcp_server.clone_from(server);
    }
    settings.validate()?;
    Ok(settings)
}

struct HostReads<'a> {
    wf: &'a Path,
    settings: super::agent::Settings,
}
#[async_trait::async_trait]
impl ToolClient for HostReads<'_> {
    async fn call(&mut self, name: &str, args: Value) -> Result<Value> {
        let reads =
            super::agent::inspect(self.wf, &self.settings, &[(name.to_owned(), args.clone())])
                .await?;
        let read = reads
            .iter()
            .find(|read| read.tool == name && read.args == args)
            .context("host did not report the requested Jira readback")?;
        super::mcp::unpack(&read.result)
    }
}
fn preparation_request(
    args: &Args,
    previous: Option<&Profile>,
    interactive: bool,
) -> Result<super::setup::Request> {
    let mut request: super::setup::Request = if args.input.is_some() {
        serde_json::from_value(input_value(args)?)?
    } else {
        super::setup::Request {
            board_url: String::new(),
            answers: BTreeMap::new(),
        }
    };
    if let Some(url) = &args.board_url {
        request.board_url.clone_from(url);
    }
    if request.board_url.is_empty() {
        request.board_url = previous
            .and_then(|p| p.extra.get("board_url"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
    }
    if request.board_url.is_empty() && interactive {
        request.board_url = prompt("Paste the Jira board URL: ")?;
    }
    if request.board_url.is_empty() {
        bail!("provide --board-url or a preparation request with board_url");
    }
    super::setup::BoardLink::parse(&request.board_url)?;
    Ok(request)
}
fn show_preparation(draft: &super::setup::Preparation) {
    for line in &draft.summary {
        println!("{line}");
    }
    for question in &draft.questions {
        println!("Needs a decision: {}", question.prompt);
        for option in &question.choices {
            println!("  - {}", option["label"].as_str().unwrap_or("unnamed"));
        }
    }
}
async fn setup(wf: &Path, b: &Board, args: &Args) -> Result<()> {
    let previous = existing_profile(wf)?;
    let request = preparation_request(args, previous.as_ref(), true)?;
    let settings = preparation_settings(args, previous.as_ref())?;
    let draft = super::agent::discover(wf, &settings, b, previous.as_ref(), request).await?;
    show_preparation(&draft);
    if !draft.questions.is_empty() {
        bail!("setup needs the decisions above; answer them through /junji connect before approving publication");
    }
    let profile = draft.profile.as_ref().context("prepared Jira profile")?;
    confirm("Save this host OAuth connection and authorize publication? [yes/no] ")?;
    draft.verify(b, previous.as_ref(), &draft.approval_hash)?;
    let refreshed = super::agent::refresh(wf, &settings, &draft).await?;
    super::setup::refresh_evidence(&draft, &refreshed)?;
    save_profile(wf, b, profile, Some(&draft.previous_profile))?;
    println!(
        "Jira connection saved. No issues were created; sync uses the connected host's OAuth MCP."
    );
    Ok(())
}

/// Publish only authorized local intent through a dedicated host-side agent.
pub async fn run_once(wf: &Path, retry: bool) -> Result<Receipts> {
    if std::env::var("YOKAI_SANDBOX_INNER")
        .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"))
    {
        bail!("visibility connections are managed on the host");
    }
    let home = crate::project_home_of(wf);
    let _lease = publication_lock(&home)?;
    let profile = load_profile(&home)?;
    let settings = super::agent::Settings::from_profile(Some(&profile))?;
    if retry {
        let mut state = Receipts::read(&home)?;
        state.check_connection(&profile)?;
        for op in state.operations.values_mut() {
            if matches!(op.status.as_str(), "pending" | "review") {
                op.status = "pending".into();
                op.retry_at = 0.0;
            }
        }
        state.save(&home)?;
    }
    let mut adapter = super::agent::AgentAdapter::new(wf, profile.clone(), settings)?;
    let b = board::read(&board::path(wf))?;
    publish::sync(&home, &mut adapter, &profile, &b).await
}
pub async fn run(wf: &Path, args: Args) -> Result<()> {
    run_at(wf, args, &std::env::current_dir()?).await
}

pub async fn run_at(wf: &Path, args: Args, repo: &Path) -> Result<()> {
    if std::env::var("YOKAI_SANDBOX_INNER")
        .is_ok_and(|value| value == "1" || value.eq_ignore_ascii_case("true"))
    {
        bail!("visibility connections are managed on the host");
    }
    if matches!(
        args.action,
        Action::Setup | Action::Review | Action::Resolve
    ) && !io::stdin().is_terminal()
        && !(matches!(args.action, Action::Review) && args.approve.is_some())
    {
        bail!("visibility setup/review/resolve requires an interactive host terminal");
    }
    if args.approve.is_some() && !matches!(args.action, Action::Review) {
        bail!("--approve applies only to review of a prepared connection");
    }
    let b = board::read(&board::path(wf))?;
    let home = crate::project_home_of(wf);
    if !matches!(args.action, Action::Prepare | Action::Setup)
        && (args.agent.is_some() || args.model.is_some() || args.mcp_server.is_some())
    {
        bail!("publishing host/server/model changes require prepare and review; sync uses the saved connection");
    }
    match args.action {
        Action::Status => {
            match std::fs::read_to_string(home.join("visibility/jira-state.json")) {
                Ok(s) => println!("{s}"),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {
                    println!("No Jira delivery receipts; local board execution is independent.")
                }
                Err(e) => return Err(e.into()),
            };
            return Ok(());
        }
        Action::Setup => return setup(wf, &b, &args).await,
        Action::Verified => {
            return standalone_verified(
                wf,
                repo,
                args.phase.as_deref().context("--phase is required")?,
                args.commit.as_deref().context("--commit is required")?,
            )
        }
        Action::Sync | Action::Watch => loop {
            match run_once(wf, matches!(args.action, Action::Sync)).await {
                Ok(state) => {
                    let counts: BTreeMap<_, _> = ["delivered", "pending", "review"]
                        .into_iter()
                        .map(|s| {
                            (
                                s,
                                state
                                    .operations
                                    .values()
                                    .filter(|op| op.status == s)
                                    .count(),
                            )
                        })
                        .collect();
                    println!("Jira sync: {}", serde_json::to_string(&counts)?);
                }
                Err(e) if matches!(args.action, Action::Watch) => {
                    eprintln!("Jira sync pending: {e:#}")
                }
                Err(e) => return Err(e),
            }
            if !matches!(args.action, Action::Watch) {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_secs(args.interval.max(1))).await;
        },
        _ => {}
    }
    let previous = existing_profile(wf)?;
    // Reject stale/tampered approvals before launching the connected host.
    let prepared = if matches!(args.action, Action::Review) {
        let value = input_value(&args)?;
        if value.get("approval_hash").is_some() {
            let draft: super::setup::Preparation = serde_json::from_value(value)?;
            draft.verify(
                &b,
                previous.as_ref(),
                args.approve.as_deref().unwrap_or(&draft.approval_hash),
            )?;
            Some(draft)
        } else {
            bail!("review requires an agent-prepared connection; use /junji connect");
        }
    } else {
        None
    };
    if matches!(args.action, Action::Prepare) {
        let request = preparation_request(&args, previous.as_ref(), false)?;
        let settings = preparation_settings(&args, previous.as_ref())?;
        let draft = super::agent::discover(wf, &settings, &b, previous.as_ref(), request).await?;
        println!("{}", serde_json::to_string_pretty(&draft)?);
        return Ok(());
    }
    if let Some(draft) = prepared {
        let settings = super::agent::Settings::from_profile(draft.profile.as_ref())?;
        let refreshed = super::agent::refresh(wf, &settings, &draft).await?;
        super::setup::refresh_evidence(&draft, &refreshed)?;
        show_preparation(&draft);
        if args.approve.is_none() {
            confirm("Save this connection and authorize publication? [yes/no] ")?;
        }
        save_profile(
            wf,
            &b,
            draft.profile.as_ref().context("prepared profile")?,
            Some(&draft.previous_profile),
        )?;
        println!("Jira connection saved. No issues were created; sync uses the connected host's OAuth MCP.");
        return Ok(());
    }
    let profile = load_profile(&home)?;
    let settings = super::agent::Settings::from_profile(Some(&profile))?;
    let mut adapter = Jira::new(HostReads { wf, settings }, profile.clone());
    if matches!(args.action, Action::Resolve) {
        let resolution = input_value(&args)?;
        if resolution.get("phase_id").is_none() {
            bail!("resolution requires phase_id (null for parent)");
        }
        let eid = resolution["effort_id"]
            .as_str()
            .or(b.active_effort.as_deref())
            .context("resolution needs effort_id")?;
        let effort = b
            .efforts
            .iter()
            .find(|e| e.id == eid)
            .context("unknown effort")?;
        if !profile.efforts.iter().any(|id| id == eid) {
            bail!("effort is not enabled for publication");
        }
        adapter.profile = profile.for_effort(eid)?;
        let card = if let Some(phase) = resolution["phase_id"].as_str() {
            Some(
                effort
                    .cards
                    .iter()
                    .find(|c| c.phase_id == phase)
                    .context("unknown card")?,
            )
        } else {
            None
        };
        let identity = format!(
            "{}:{}",
            b.project_id,
            card.map_or(effort.id.as_str(), |c| c.id.as_str())
        );
        let marker = format!("koi-{}", &hash(&identity)[..24]);
        let found = if let Some(key) = resolution["issue_key"].as_str() {
            if key
                .split('-')
                .next()
                .is_none_or(|k| !k.eq_ignore_ascii_case(&profile.project_key))
            {
                bail!("resolution issue must belong to configured project");
            }
            let data = adapter
                .call("getJiraIssue", json!({"issueIdOrKey":key}))
                .await?;
            Some(
                objects(&data)
                    .into_iter()
                    .find(|o| o["key"] == key)
                    .cloned()
                    .context("selected issue unavailable")?,
            )
        } else {
            adapter.search(&marker).await?
        };
        if let Some(found) = &found {
            println!("Bind {identity} to existing issue {}.", found["key"]);
        } else if resolution["confirm_absent"] == true {
            println!("No matching issue returned. Check Jira directly; indexing may lag. Clearing this receipt authorizes creation again.");
        } else {
            bail!("provide issue_key or confirm_absent after checking Jira");
        }
        confirm("Confirm this reconciliation? [yes/no] ")?;
        let _lease = publication_lock(&home)?;
        let mut receipts = Receipts::read(&home)?;
        receipts.check_connection(&profile)?;
        resolve(
            &mut receipts,
            &identity,
            found.as_ref().and_then(|v| v["key"].as_str()),
            resolution["confirm_absent"] == true,
            &marker,
            card.is_some(),
        )?;
        receipts.save(&home)?;
        println!("Reconciliation saved. Run sync to continue publication.");
        return Ok(());
    }
    if matches!(args.action, Action::Import) {
        let selection = input_value(&args)?;
        let keys: Vec<String> = serde_json::from_value(selection["issue_keys"].clone())?;
        if keys.is_empty() {
            bail!("select at least one issue explicitly");
        }
        let e = b.active()?;
        let retired = e
            .extra
            .get("retired_cards")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|r| r["card"]["phase_id"].as_str());
        let first_number = e
            .cards
            .iter()
            .map(|c| c.phase_id.as_str())
            .chain(retired)
            .filter_map(|id| id.strip_prefix('P')?.parse::<u64>().ok())
            .max()
            .map_or(0, |n| n + 1);
        let mut cards = vec![];
        let mut bindings = BTreeMap::new();
        for (number, key) in (first_number..).zip(keys) {
            let (prefix, digits) = key.split_once('-').context("invalid issue key")?;
            if prefix.is_empty()
                || !prefix.bytes().all(|b| b.is_ascii_alphanumeric())
                || digits.is_empty()
                || !digits.bytes().all(|b| b.is_ascii_digit())
            {
                bail!("invalid issue key");
            }
            let data = adapter
                .call("getJiraIssue", json!({"issueIdOrKey":key}))
                .await?;
            let issue = objects(&data)
                .into_iter()
                .find(|o| o["key"].is_string() && o["fields"].is_object())
                .context("cannot read selected issue")?;
            let fields = &issue["fields"];
            let description = fields["description"]
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| {
                    objects(&fields["description"])
                        .into_iter()
                        .filter_map(|o| o["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                });
            let phase = format!("P{number}");
            let card_id = format!("{}-{phase}", e.id);
            cards.push(json!({"phase_id":phase,"id":card_id,"title":required(fields,"summary")?,"description":description}));
            bindings.insert(
                format!("{}:{card_id}", b.project_id),
                Binding {
                    key: required(issue, "key")?.into(),
                    imported: true,
                    kind: "child".into(),
                    ..Default::default()
                },
            );
        }
        let _lease = publication_lock(&home)?;
        let mut receipts = Receipts::read(&home)?;
        receipts.check_connection(&profile)?;
        for binding in bindings.values() {
            if receipts.bindings.values().any(|old| old.key == binding.key) {
                bail!("issue {} is already bound to this board", binding.key);
            }
        }
        board::update(wf, b.revision, |current| {
            operations::apply(current, &json!({"cards":cards}))?;
            receipts.bindings.extend(bindings);
            receipts.save(&home)
        })?;
        println!("Imported issues as todo cards; no workflow transitions performed.");
        return Ok(());
    }
    bail!("unsupported visibility action")
}
/// Apply an explicitly reviewed reconciliation while holding the publisher lease.
pub fn resolve(
    receipts: &mut Receipts,
    identity: &str,
    key: Option<&str>,
    confirm_absent: bool,
    marker: &str,
    child: bool,
) -> Result<()> {
    if !receipts.creation.contains_key(identity) {
        bail!("uncertain creation changed during review; inspect current state");
    }
    if let Some(key) = key {
        receipts.bindings.insert(
            identity.into(),
            Binding {
                key: key.into(),
                marker: Some(marker.into()),
                kind: if child { "child" } else { "parent" }.into(),
                imported: false,
            },
        );
    } else if !confirm_absent {
        bail!("explicit absence confirmation required");
    }
    receipts.creation.remove(identity);
    Ok(())
}
