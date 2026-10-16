//! Explicit connection management and standalone publication commands.
use super::{
    credentials::Credentials,
    jira::Jira,
    mcp::{objects, required, Mcp, ToolClient},
    oauth,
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
    Login,
    Discover,
    Prepare,
    Review,
    Resolve,
    Import,
    Sync,
    Status,
    Verified,
    Watch,
}
#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum AuthMethod {
    Oauth,
    ApiToken,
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
    /// Hash of the prepared connection explicitly approved by the user.
    #[arg(long)]
    pub approve: Option<String>,
    #[arg(long)]
    pub client_id: Option<String>,
    /// Login method. Setup reuses existing credentials unless explicitly selected.
    #[arg(long, value_enum)]
    pub auth_method: Option<AuthMethod>,
    /// Jira site root for API-token login (prompted when omitted).
    #[arg(long, requires = "auth_method")]
    pub site: Option<String>,
    /// Jira cloud UUID for API-token login (prompted when omitted).
    #[arg(long, requires = "auth_method")]
    pub cloud_id: Option<String>,
    #[arg(long, default_value_t = 0)]
    pub redirect_port: u16,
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
            approve: None,
            client_id: None,
            auth_method: None,
            site: None,
            cloud_id: None,
            redirect_port: 0,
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
fn print_hierarchy(b: &Board, profile: &Profile) -> Result<()> {
    for effort in &b.efforts {
        if !profile.efforts.contains(&effort.id) {
            continue;
        }
        let p = profile.for_effort(&effort.id)?;
        println!("Parent ({}): {}", p.parent_type, effort.title);
        for card in &effort.cards {
            println!(
                "  {}: {} — {}{}",
                p.child_type,
                card.phase_id,
                card.title,
                if card.gated { " [human-gated]" } else { "" }
            );
            if !card.description.is_empty() {
                println!("    {}", card.description.replace('\n', "\n    "));
            }
        }
    }
    println!("New cards publish automatically. Publication does not authorize gated execution.");
    Ok(())
}
fn save_profile(
    wf: &Path,
    b: &Board,
    profile: &Profile,
    previous_hash: Option<&str>,
) -> Result<()> {
    profile.validate()?;
    for effort in &profile.efforts {
        profile.for_effort(effort)?;
    }
    let home = crate::project_home_of(wf);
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
async fn login(store: &Credentials, args: &Args) -> Result<()> {
    match args.auth_method.unwrap_or(AuthMethod::Oauth) {
        AuthMethod::Oauth => {
            if args.site.is_some() || args.cloud_id.is_some() {
                bail!("--site and --cloud-id require --auth-method api-token");
            }
            oauth::login(store, args.client_id.as_deref(), args.redirect_port).await
        }
        AuthMethod::ApiToken => {
            if args.client_id.is_some() || args.redirect_port != 0 {
                bail!("OAuth client/callback options do not apply to API-token login");
            }
            let site = match &args.site {
                Some(site) => site.clone(),
                None => prompt("Jira site URL (https://example.atlassian.net): ")?,
            };
            let cloud = match &args.cloud_id {
                Some(cloud) => cloud.clone(),
                None => prompt("Jira cloud ID (UUID): ")?,
            };
            let email = prompt("Atlassian account email: ")?;
            api_token::login(store, site, cloud, email).await
        }
    }
}

async fn sites(mcp: &mut Mcp) -> Result<Value> {
    if let Some(site) = mcp.api_site().await? {
        // API tokens are not cloud-bound and cannot enumerate OAuth grants.
        Ok(json!([site]))
    } else {
        mcp.call("getAccessibleAtlassianResources", json!({})).await
    }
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
fn preparation_request(
    args: &Args,
    previous: Option<&Profile>,
    sites: &Value,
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
        request.board_url = url.clone();
    }
    if request.board_url.is_empty() {
        if let Some(p) = previous {
            if let Some(site) = objects(sites)
                .into_iter()
                .find(|s| s["id"] == p.cloud_id)
                .and_then(|s| s["url"].as_str())
            {
                request.board_url = format!(
                    "{}/jira/software/projects/{}/boards/{}",
                    site.trim_end_matches('/'),
                    p.project_key,
                    p.board_id
                );
            }
        }
    }
    if request.board_url.is_empty() && interactive {
        request.board_url = prompt("Paste the Jira board URL: ")?;
    }
    if request.board_url.is_empty() {
        bail!("provide --board-url or a preparation request with board_url");
    }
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
async fn setup(wf: &Path, b: &Board, store: &Credentials, args: &Args) -> Result<()> {
    let previous = existing_profile(wf)?;
    let credentials = if args.auth_method.is_some() {
        login(store, args).await?;
        store.get().await?
    } else {
        match store.get().await {
            Ok(value) => value,
            Err(_) => {
                login(store, args).await?;
                store.get().await?
            }
        }
    };
    let mut mcp = Mcp::with_credentials(store.clone(), credentials)?;
    mcp.initialize().await?;
    let sites = sites(&mut mcp).await?;
    let request = preparation_request(args, previous.as_ref(), &sites, true)?;
    let draft = super::setup::prepare(
        &mut mcp,
        &sites,
        b,
        previous.as_ref(),
        request,
        &store.identity,
    )
    .await?;
    show_preparation(&draft);
    if !draft.questions.is_empty() {
        bail!("setup needs the decisions above; your coding agent can resolve them with visibility prepare --input REQUEST.json, then show one summary for approval");
    }
    let profile = draft.profile.as_ref().context("prepared Jira profile")?;
    print_hierarchy(b, profile)?;
    confirm("Save this connection and authorize publication? [yes/no] ")?;
    draft.verify(b, previous.as_ref(), &draft.approval_hash)?;
    let fresh = super::setup::prepare(
        &mut mcp,
        &sites,
        b,
        previous.as_ref(),
        draft.request.clone(),
        &store.identity,
    )
    .await?;
    if fresh.approval_hash != draft.approval_hash {
        bail!("Jira metadata or recommended settings changed; prepare again and renew approval");
    }
    save_profile(wf, b, profile, Some(&draft.previous_profile))?;
    println!("Jira publishing enabled. Run sync to publish accepted work.");
    Ok(())
}

pub async fn run_once(wf: &Path, retry: bool) -> Result<Receipts> {
    let home = crate::project_home_of(wf);
    let _lease = publication_lock(&home)?;
    let profile = load_profile(&home)?;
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
    let mut mcp = Mcp::new(Credentials::new(&profile.credential_id))?;
    mcp.initialize().await?;
    let b = board::read(&board::path(wf))?;
    publish::sync(&home, &mut Jira::new(mcp, profile.clone()), &profile, &b).await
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
        Action::Setup | Action::Login | Action::Review | Action::Resolve
    ) && !io::stdin().is_terminal()
        && !(matches!(args.action, Action::Review) && args.approve.is_some())
    {
        bail!("visibility setup/login/review/resolve requires an interactive host terminal");
    }
    if args.approve.is_some() && !matches!(args.action, Action::Review) {
        bail!("--approve applies only to review of a prepared connection");
    }
    let b = board::read(&board::path(wf))?;
    let home = crate::project_home_of(wf);
    let store = Credentials::new(format!("koi-{}", b.project_id));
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
        Action::Setup => return setup(wf, &b, &store, &args).await,
        Action::Login => return login(&store, &args).await,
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
    // Reject stale/tampered approvals before reading credentials or contacting Jira.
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
            if args.approve.is_some() {
                bail!("noninteractive approval requires a generated Jira preparation");
            }
            None
        }
    } else {
        None
    };
    let mut mcp = Mcp::new(store.clone())?;
    mcp.initialize().await?;
    if matches!(args.action, Action::Discover) {
        let sites = sites(&mut mcp).await?;
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({"tools":mcp.tools,"sites":sites}))?
        );
        return Ok(());
    }
    if matches!(args.action, Action::Prepare) {
        let sites = sites(&mut mcp).await?;
        let request = preparation_request(&args, previous.as_ref(), &sites, false)?;
        let draft =
            super::setup::prepare(mcp, &sites, &b, previous.as_ref(), request, &store.identity)
                .await?;
        println!("{}", serde_json::to_string_pretty(&draft)?);
        return Ok(());
    }
    if let Some(draft) = prepared {
        let sites = sites(&mut mcp).await?;
        let fresh = super::setup::prepare(
            mcp,
            &sites,
            &b,
            previous.as_ref(),
            draft.request.clone(),
            &store.identity,
        )
        .await?;
        if fresh.approval_hash != draft.approval_hash {
            bail!(
                "Jira metadata or recommended settings changed; prepare again and renew approval"
            );
        }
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
        println!("Jira publishing enabled. Run sync to publish accepted work.");
        return Ok(());
    }
    if matches!(args.action, Action::Review) {
        let mut value = input_value(&args)?;
        value["schema_version"] = 1.into();
        value["credential_id"] = store.identity.clone().into();
        value["reviewed"] = true.into();
        let profile: Profile = serde_json::from_value(value)?;
        profile.validate()?;
        let mut adapter = Jira::new(mcp, profile.clone());
        let mut discoveries = BTreeMap::new();
        for (name, args) in [
            ("getJiraBoardConfig", json!({"boardId":profile.board_id})),
            (
                "listJiraProjectIssueTypesMetadata",
                json!({"projectIdOrKey":profile.project_key}),
            ),
            (
                "listJiraStatuses",
                json!({"mode":"project","projectKey":profile.project_key}),
            ),
        ] {
            discoveries.insert(name.to_owned(), adapter.call(name, args).await?);
        }
        for kind in ["parent", "child"] {
            let template = profile
                .metadata_args
                .get(kind)
                .context("profile needs metadata_args for parent/child")?;
            discoveries.insert(
                format!("{kind}_fields"),
                adapter
                    .call("getJiraIssueTypeMetaWithFields", template.clone())
                    .await?,
            );
        }
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({"profile":profile,"discovered":discoveries}))?
        );
        print_hierarchy(&b, &profile)?;
        confirm("Save this connection and authorize creation/comments/transitions for listed efforts? [yes/no] ")?;
        save_profile(wf, &b, &profile, None)?;
        return Ok(());
    }
    let profile = load_profile(&home)?;
    let mut adapter = Jira::new(mcp, profile.clone());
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
