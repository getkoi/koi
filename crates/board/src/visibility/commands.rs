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
    collections::{BTreeMap, BTreeSet},
    io::{self, IsTerminal, Write},
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Action {
    Setup,
    Login,
    Discover,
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
fn choose(label: &str, items: &[Value]) -> Result<Value> {
    if items.is_empty() {
        bail!("no available {label}");
    }
    println!("{label}:");
    for (i, item) in items.iter().enumerate() {
        println!(
            "  {}. {}",
            i + 1,
            item["name"]
                .as_str()
                .or_else(|| item["url"].as_str())
                .unwrap_or("unnamed")
        );
    }
    let index = prompt("Choose number: ")?
        .parse::<usize>()
        .context("invalid selection")?;
    items
        .get(index.wrapping_sub(1))
        .cloned()
        .context("invalid selection")
}
fn list(value: &Value, predicate: impl Fn(&Value) -> bool) -> Vec<Value> {
    objects(value)
        .into_iter()
        .filter(|o| predicate(o))
        .cloned()
        .collect()
}
fn id(value: &Value) -> Result<String> {
    match value {
        Value::String(s) => Ok(s.clone()),
        Value::Number(n) => Ok(n.to_string()),
        _ => bail!("missing metadata identity"),
    }
}
fn board_statuses(statuses: &Value, board_ids: &BTreeSet<String>) -> BTreeMap<String, Value> {
    // Project results group statuses by issue type. Their IDs can overlap.
    objects(statuses)
        .into_iter()
        .filter_map(|group| group["statuses"].as_array())
        .flatten()
        .filter(|status| status["name"].is_string())
        .filter_map(|status| {
            id(&status["id"])
                .ok()
                .filter(|id| board_ids.contains(id))
                .map(|id| (id, status.clone()))
        })
        .collect()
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
fn save_profile(wf: &Path, b: &Board, profile: &Profile) -> Result<()> {
    profile.validate()?;
    for effort in &profile.efforts {
        profile.for_effort(effort)?;
    }
    let home = crate::project_home_of(wf);
    let _lock = board::lock(&home)?;
    if board::read(&board::path(wf))?.revision != b.revision {
        bail!("board changed during publication review; reopen setup");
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

async fn setup(wf: &Path, b: &Board, store: &Credentials, args: &Args) -> Result<()> {
    let effort = b.active()?;
    if effort.cards.is_empty() {
        bail!("refine the effort into executable cards before reviewing publication");
    }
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
    let site = choose(
        "Atlassian site",
        &list(&sites, |o| o["id"].is_string() && o["url"].is_string()),
    )?;
    let profile = Profile {
        schema_version: 1,
        cloud_id: required(&site, "id")?.into(),
        board_id: Value::Null,
        project_key: String::new(),
        parent_type: String::new(),
        child_type: String::new(),
        states: BTreeMap::new(),
        parent_states: None,
        efforts: vec![effort.id.clone()],
        credential_id: store.identity.clone(),
        reviewed: false,
        required_fields: BTreeMap::new(),
        metadata_args: BTreeMap::new(),
        effort_settings: BTreeMap::new(),
        extra: BTreeMap::new(),
    };
    let mut adapter = Jira::new(mcp, profile);
    let boards = adapter.pages("listJiraBoards", json!({})).await?;
    let selected = choose(
        "Jira board",
        &list(&boards, |o| {
            !o["id"].is_null()
                && o["name"].is_string()
                && matches!(o["type"].as_str(), Some("scrum" | "kanban" | "simple"))
        }),
    )?;
    adapter.profile.board_id = selected["id"].clone();
    let config = adapter
        .call("getJiraBoardConfig", json!({"boardId":selected["id"]}))
        .await?;
    let location = objects(&config)
        .into_iter()
        .find_map(|o| o.get("location").filter(|o| o.is_object()));
    let default = location
        .and_then(|o| o["projectKey"].as_str())
        .unwrap_or("");
    let project = prompt(&format!("Jira project key [{default}]: "))?;
    adapter.profile.project_key = if project.is_empty() {
        default.into()
    } else {
        project
    };
    if adapter.profile.project_key.is_empty()
        || !adapter
            .profile
            .project_key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric())
    {
        bail!("invalid project key");
    }
    let mode = choose(
        "Hierarchy",
        &[
            json!({"name":"Issue with subtasks","mode":"issue_subtasks"}),
            json!({"name":"Epic with tasks","mode":"epic_tasks"}),
        ],
    )?;
    let epic_tasks = mode["mode"] == "epic_tasks";
    let metadata = adapter
        .pages(
            "listJiraProjectIssueTypesMetadata",
            json!({"projectIdOrKey":adapter.profile.project_key}),
        )
        .await?;
    let types = list(&metadata, |o| {
        !o["id"].is_null() && o["name"].is_string() && o["subtask"].is_boolean()
    });
    let epic = |t: &Value| {
        t["hierarchyLevel"].as_i64().unwrap_or(
            if t["name"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("epic"))
            {
                1
            } else {
                0
            },
        ) >= 1
    };
    for kind in ["parent", "child"] {
        let candidates: Vec<_> = types
            .iter()
            .filter(|t| {
                if kind == "parent" {
                    t["subtask"] == false && epic(t) == epic_tasks
                } else {
                    t["subtask"] == !epic_tasks && !epic(t)
                }
            })
            .cloned()
            .collect();
        let ty = choose(&format!("{kind} issue type"), &candidates)?;
        if kind == "parent" {
            adapter.profile.parent_type = required(&ty, "name")?.into();
        } else {
            adapter.profile.child_type = required(&ty, "name")?.into();
        }
        let args = json!({"projectIdOrKey":adapter.profile.project_key,"issueTypeId":ty["id"]});
        adapter
            .profile
            .metadata_args
            .insert(kind.into(), args.clone());
        let fields = adapter
            .pages("getJiraIssueTypeMetaWithFields", args)
            .await?;
        let mut defaults = serde_json::Map::new();
        for field in objects(&fields) {
            let key = field["fieldId"].as_str().or_else(|| field["key"].as_str());
            if let Some(key) = key.filter(|key| {
                field["required"] == true
                    && ![
                        "summary",
                        "description",
                        "project",
                        "issuetype",
                        "parent",
                        "labels",
                    ]
                    .contains(key)
            }) {
                let value = prompt(&format!(
                    "Required {kind} field {} (JSON value): ",
                    field["name"].as_str().unwrap_or(key)
                ))?;
                defaults.insert(key.into(), serde_json::from_str(&value)?);
            }
        }
        let extra=prompt(&format!("Additional {kind} defaults needed by this board's filter (JSON object, blank for none): "))?;
        if !extra.is_empty() {
            defaults.extend(serde_json::from_str::<serde_json::Map<String, Value>>(
                &extra,
            )?);
        }
        adapter
            .profile
            .required_fields
            .insert(kind.into(), defaults);
    }
    let status_ids: BTreeSet<_> = objects(&config)
        .into_iter()
        .filter_map(|o| o["statuses"].as_array())
        .flatten()
        .filter_map(|o| id(&o["id"]).ok())
        .collect();
    let statuses = adapter
        .call(
            "listJiraStatuses",
            json!({"mode":"project","projectKey":adapter.profile.project_key}),
        )
        .await?;
    let by_id = board_statuses(&statuses, &status_ids);
    for state in ["todo", "active", "done"] {
        let target = choose(
            &format!("Remote status for {state}"),
            &by_id.values().cloned().collect::<Vec<_>>(),
        )?;
        let equivalent: Vec<String> =
            prompt("Additional equivalent status IDs, comma separated (blank for none): ")?
                .split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        if equivalent.iter().any(|s| !by_id.contains_key(s)) {
            bail!("equivalent status is not on the selected board");
        }
        adapter.profile.states.insert(
            state.into(),
            Rule {
                target: id(&target["id"])?,
                equivalent,
                from: vec![],
            },
        );
    }
    for (target, source) in [("active", "todo"), ("done", "active")] {
        let rule = adapter
            .profile
            .states
            .get(source)
            .context("source mapping")?;
        let from = std::iter::once(rule.target.clone())
            .chain(rule.equivalent.iter().cloned())
            .collect();
        adapter
            .profile
            .states
            .get_mut(target)
            .context("target mapping")?
            .from = from;
    }
    let mut p = adapter.profile;
    p.extra
        .insert("hierarchy_mode".into(), mode["mode"].clone());
    p.reviewed = true;
    println!(
        "\nPublish to {} / {} / {}",
        site["url"], selected["name"], p.project_key
    );
    print_hierarchy(b, &p)?;
    for (state, rule) in &p.states {
        println!("  {state} → {}", by_id[&rule.target]["name"]);
    }
    confirm("Authorize this hierarchy, progress comments and reviewed transitions? [yes/no] ")?;
    let home = crate::project_home_of(wf);
    if home.join("adapters/jira.json").exists() {
        let previous = load_profile(&home)?;
        p.efforts = previous
            .efforts
            .into_iter()
            .chain(p.efforts)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        p.effort_settings = previous.effort_settings;
    }
    let value = serde_json::to_value(&p)?;
    let settings = [
        "parent_type",
        "child_type",
        "states",
        "required_fields",
        "hierarchy_mode",
    ]
    .into_iter()
    .map(|k| (k.into(), value[k].clone()))
    .collect::<serde_json::Map<_, _>>();
    p.effort_settings.insert(effort.id.clone(), settings.into());
    save_profile(wf, b, &p)?;
    println!("Jira publishing enabled. Run sync to create the reviewed hierarchy.");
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
    {
        bail!("visibility setup/login/review/resolve requires an interactive host terminal");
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
        save_profile(wf, &b, &profile)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn board_status_choices_exclude_issue_types_with_overlapping_ids() {
        let statuses = json!([
            {"id":"10001","name":"Task","statuses":[
                {"id":"10000","name":"To Do"},
                {"id":"10001","name":"In Progress"},
                {"id":"10002","name":"In Review"},
                {"id":"10003","name":"Done"},
                {"id":"10004","name":"Not on this board"}
            ]},
            {"id":"10002","name":"Epic","statuses":[
                {"id":"10000","name":"To Do"},
                {"id":"10003","name":"Done"}
            ]}
        ]);
        let board_ids = ["10000", "10001", "10002", "10003"]
            .map(String::from)
            .into();
        let choices = board_statuses(&statuses, &board_ids);
        let names: Vec<_> = choices
            .values()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["To Do", "In Progress", "In Review", "Done"]);
    }
}
