//! `mugen init` — an interactive **config wizard** that sets up how the driver runs
//! a project (ADR-0007).
//!
//! It writes the driver's per-project config — `.mugen/config.yml` and, when the
//! flow is tengu, `.mugen/tengu.yml` — plus a `CONTEXT.md` stub that points the
//! reader at `/junji begin`. It does **not** lay the markdown skeleton: that stays
//! the skill's `begin` verb (sourced from the skill's `references/`), which also
//! surveys the repo. So `init` owns only driver-owned files; the skill owns the
//! markdown.
//!
//! Interaction: a TTY with no `--yes` gets the wizard; `--yes`, explicit flags, or
//! no TTY (CI) write the resolved values without prompting (ADR-0004 — never hang
//! unattended). Re-running loads the existing config as the wizard's defaults
//! (reconfigure); the skeleton (`WORKLOG.md`, a filled `CONTEXT.md`) is never
//! touched.

use anyhow::{Context, Result};
use inquire::{Confirm, CustomType, InquireError, MultiSelect, Select, Text};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use yokai::config::{self, Flow, PermissionChoice, SandboxBackend, APPLE_DEFAULT_IMAGE};
use yokai::toolchain::{self, ToolPin};

/// What `init` was asked for: where to write, and any pre-supplied values (flags).
/// `None` fields fall back to the existing config, then to built-in defaults.
pub struct InitOptions {
    pub working_folder: PathBuf,
    pub repo: PathBuf,
    /// Skip the wizard; write the resolved values silently (CI / scripting).
    pub yes: bool,
    pub agent: Option<String>,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub flow: Option<Flow>,
    pub permission: Option<PermissionChoice>,
    pub tengu_max_iters: Option<u32>,
}

/// The fully-resolved settings the wizard confirms and writes.
#[derive(Debug, Clone)]
struct Resolved {
    agent: String,
    model: Option<String>,
    effort: Option<String>,
    flow: Flow,
    permission: PermissionChoice,
    tengu_max_iters: u32,
    tengu_judge: bool,
    sandbox_enabled: bool,
    sandbox_backend: SandboxBackend,
    /// Pinned toolchains when sandbox is enabled on the Docker backend (ADR-0021).
    sandbox_tools: Vec<ToolPin>,
}

/// One row in the model picker — displays as the agent's label (with its context window),
/// and carries the opaque id to write (`None` = "(agent default)", leave it unset).
struct ModelChoice {
    label: String,
    id: Option<String>,
}

impl std::fmt::Display for ModelChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label)
    }
}

/// Compact token count for the picker label: `200k`, `1M`, `1.5M`.
fn human_tokens(n: u64) -> String {
    if n >= 1_000_000 && n.is_multiple_of(1_000_000) {
        format!("{}M", n / 1_000_000)
    } else if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{}k", n / 1_000)
    } else {
        n.to_string()
    }
}

/// Build the model picker from the agent's menu: a leading "(agent default)" (unset) then
/// each model, labelled with its context window and a "(current)" tag for the agent's
/// default. The second value is the cursor's start index — the configured model if it's
/// still offered, else "(agent default)". Pure, so it's unit-tested without a live agent.
fn build_model_choices(menu: &tori::ModelMenu, want: Option<&str>) -> (Vec<ModelChoice>, usize) {
    let mut choices = vec![ModelChoice {
        label: "(agent default)".to_string(),
        id: None,
    }];
    for m in &menu.models {
        let win = m
            .context_window
            .map(|w| format!("  ·  {} ctx", human_tokens(w)))
            .unwrap_or_default();
        let current = if menu.current.as_deref() == Some(m.id.as_str()) {
            "  (current)"
        } else {
            ""
        };
        choices.push(ModelChoice {
            label: format!("{}{}{}", m.name, win, current),
            id: Some(m.id.clone()),
        });
    }
    let start = want
        .and_then(|w| choices.iter().position(|c| c.id.as_deref() == Some(w)))
        .unwrap_or(0);
    (choices, start)
}

/// The placeholder written to `.mugen/CONTEXT.md`. Its only jobs are to exist
/// (marking the folder initialized) and to point a reader at `/junji begin`, which
/// replaces it with the real skeleton.
pub const CONTEXT_STUB: &str = r#"# junji — not scaffolded yet

This folder was created by `mugen init`, which wrote the driver's config
(`config.yml`). The junji *working files* have **not** been written yet — this
`CONTEXT.md` is a placeholder.

## Next step

Open this repo in Claude Code and run:

    /junji begin

`begin` replaces this stub with the real `CONTEXT.md` skeleton, lays down
`HOW-WE-WORK.md`, `WORKLOG.md`, and `phases/`, and surveys the repo to pre-fill the
observable parts of `CONTEXT.md` (orientation, file map, toolchain). After that:

- `/junji plan` — turn your RFC/ADR/PRD/idea into `PLAN.md` (reason + grill), and
  pin the verification bar.
- `/junji refine` — break the plan into an ordered phase list.
- `/junji next` — run one phase end to end (repeat until done).
- `/junji consolidate` — collapse everything into one repo-native spec.

Full pipeline: `begin → plan → refine → next ↺ → consolidate`.
"#;

/// Run the wizard (or the non-interactive path) and write the config.
pub async fn run(opts: InitOptions) -> Result<()> {
    let working_folder = opts.working_folder.clone();

    // Existing config becomes the defaults, so a re-run is a reconfigure rather than
    // a reset. The *wizard* defaults a new project's flow to tengu (ADR-0007); the
    // binary's no-config fallback stays oni (in `config::resolve`).
    let proj = config::load_project(&working_folder).unwrap_or_default();
    let anu = config::load_tengu(&working_folder).unwrap_or_default();
    let sandbox_tools = proj
        .sandbox
        .as_ref()
        .and_then(|s| s.tools.as_ref())
        .map(|specs| toolchain::parse_tool_pins(specs).unwrap_or_default())
        .unwrap_or_default();
    let sandbox_backend = proj
        .sandbox
        .as_ref()
        .and_then(|s| s.backend)
        .unwrap_or_default();
    let defaults = Resolved {
        agent: opts.agent.or(proj.agent).unwrap_or_else(|| "claude".into()),
        model: opts.model.or(proj.model),
        effort: opts.effort.or(proj.effort),
        flow: opts.flow.or(proj.flow).unwrap_or(Flow::Tengu),
        permission: opts
            .permission
            .or(proj.permission)
            .unwrap_or(PermissionChoice::ApproveAll),
        tengu_max_iters: opts.tengu_max_iters.or(anu.max_iters).unwrap_or(3),
        tengu_judge: anu.judge.unwrap_or(true),
        sandbox_enabled: proj
            .sandbox
            .as_ref()
            .and_then(|s| s.enabled)
            .unwrap_or(false),
        sandbox_backend,
        sandbox_tools,
    };

    let interactive =
        !opts.yes && std::io::stdin().is_terminal() && std::io::stdout().is_terminal();

    let resolved = if interactive {
        match wizard(&defaults, &opts.repo).await {
            Ok(r) => r,
            Err(e) => {
                // A clean Ctrl-C / Esc means "cancel" — not an error.
                if let Some(ie) = e.downcast_ref::<InquireError>() {
                    if matches!(
                        ie,
                        InquireError::OperationCanceled | InquireError::OperationInterrupted
                    ) {
                        println!("\n… init cancelled — nothing written.");
                        return Ok(());
                    }
                }
                return Err(e);
            }
        }
    } else {
        defaults
    };

    write_config(&working_folder, &resolved)?;
    write_context_stub_if_absent(&working_folder)?;
    let wrote_gitignore = ensure_gitignore(&opts.repo)?;

    report(&working_folder, &resolved);
    if wrote_gitignore {
        println!(
            "  wrote {} (ignore coding-agent / tool droppings)",
            opts.repo.join(".gitignore").display()
        );
    }
    if !is_git_repo(&opts.repo).await {
        println!("  note: not inside a git repo — `.mugen/` is committed durable memory; `git init` first");
    }
    Ok(())
}

// ── the wizard ──────────────────────────────────────────────────────────────

/// ANSI styling — kept tiny and local; the cockpit uses ratatui, the wizard is a
/// linear prompt flow (ADR-0007), so a styled banner + inquire is all it needs.
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";
const CYAN: &str = "\x1b[36m";
const RESET: &str = "\x1b[0m";

fn banner() {
    println!();
    println!("  {CYAN}╭───────────────────────────────────────────────────────────╮{RESET}");
    println!("  {CYAN}│{RESET}  {BOLD}mugen{RESET} — durable memory for long engineering projects   {CYAN}│{RESET}");
    println!("  {CYAN}│{RESET}  {DIM}the filesystem is memory; the context window is cache{RESET}    {CYAN}│{RESET}");
    println!("  {CYAN}╰───────────────────────────────────────────────────────────╯{RESET}");
    println!();
    println!("  {DIM}pipeline{RESET}  init → begin → plan → refine → next ↺ → consolidate");
    println!(
        "  {DIM}you are here{RESET}  {BOLD}init{RESET} — set how the driver runs this project."
    );
    println!("  {DIM}begin/plan/… run inside Claude Code via the /junji skill; this just{RESET}");
    println!("  {DIM}writes .mugen/config.yml.{RESET}");
    println!();
}

/// The interactive flow. Returns `Err` carrying an `InquireError` if the user
/// cancels (the caller maps that to a clean exit).
async fn wizard(d: &Resolved, repo: &Path) -> Result<Resolved> {
    banner();

    let agents = vec!["claude", "cursor", "opencode"];
    let agent_start = agents
        .iter()
        .position(|agent| *agent == d.agent)
        .unwrap_or(0);
    let agent = Select::new("Agent — which coding tool should the driver drive?", agents)
    .with_starting_cursor(agent_start)
    .with_help_message(
        "it does the actual work; configure authentication in the selected agent before running",
    )
    .prompt()?
    .to_string();

    let model = prompt_model(&agent, d, repo).await?;

    let effort = optional_text(
        "Effort / reasoning level (blank = the agent's default)",
        d.effort.as_deref().unwrap_or(""),
        "an opaque level the agent offers, e.g. high — a bad value halts pre-turn, listing the menu",
    )?;

    let flow = {
        let choice = Select::new(
            "Flow — how each phase is implemented?",
            vec![
                "tengu — 3-act self-correction loop (Plan → Build → Seal)",
                "oni — one agent turn per phase",
            ],
        )
        .with_starting_cursor(match d.flow {
            Flow::Tengu => 0,
            Flow::Oni => 1,
        })
        .with_help_message(
            "tengu converges against the gate with an advisory review judge each pass",
        )
        .prompt()?;
        if choice.starts_with("tengu") {
            Flow::Tengu
        } else {
            Flow::Oni
        }
    };

    let permission = {
        let choice = Select::new(
            "Permission — how much may the agent do unattended?",
            vec![
                "approve-all — auto-approve everything (unattended default)",
                "approve-reads — approve reads, deny writes",
                "deny-all — a dry run",
            ],
        )
        .with_starting_cursor(match d.permission {
            PermissionChoice::ApproveAll => 0,
            PermissionChoice::ApproveReads => 1,
            PermissionChoice::DenyAll => 2,
        })
        .with_help_message("the safety net is the gate + git, not per-action prompts")
        .prompt()?;
        if choice.starts_with("approve-reads") {
            PermissionChoice::ApproveReads
        } else if choice.starts_with("deny-all") {
            PermissionChoice::DenyAll
        } else {
            PermissionChoice::ApproveAll
        }
    };

    let sandbox_enabled = Confirm::new("Run yokai inside a sandbox?")
        .with_default(d.sandbox_enabled)
        .with_help_message(
            "isolates the agent + supervisor in a Linux VM (docker/`sbx` or Apple Container); default is host",
        )
        .prompt()?;

    let (sandbox_backend, sandbox_tools) = if sandbox_enabled {
        let backend = {
            let choice = Select::new(
                "Sandbox backend — which engine?",
                vec![
                    "docker — Docker Sandboxes (`sbx`; kits + toolchains)",
                    "apple — Apple Container (`container`; macOS 26 + Apple silicon)",
                ],
            )
            .with_starting_cursor(match d.sandbox_backend {
                SandboxBackend::Docker => 0,
                SandboxBackend::Apple => 1,
            })
            .with_help_message("docker is the default; apple is an MVP without toolchain kits")
            .prompt()?;
            if choice.starts_with("apple") {
                SandboxBackend::Apple
            } else {
                SandboxBackend::Docker
            }
        };
        let tools = if backend == SandboxBackend::Docker {
            prompt_sandbox_tools(d)?
        } else {
            Vec::new()
        };
        (backend, tools)
    } else {
        (SandboxBackend::Docker, Vec::new())
    };

    // tengu-only tuning (the safe subset; the gate stays authoritative, the judge
    // advisory — those are junji's contract, not asked here).
    let (tengu_max_iters, tengu_judge) = if flow == Flow::Tengu {
        let iters = CustomType::<u32>::new("Tengu: max correction iterations per phase?")
            .with_default(d.tengu_max_iters)
            .with_help_message(
                "the agent gets this many passes to turn the gate green before halting",
            )
            .prompt()?;
        let judge = Confirm::new("Tengu: run the advisory review judge each iteration?")
            .with_default(d.tengu_judge)
            .with_help_message(
                "a read-only reviewer that can request another pass, never bypass the gate",
            )
            .prompt()?;
        (iters, judge)
    } else {
        (d.tengu_max_iters, d.tengu_judge)
    };

    let resolved = Resolved {
        agent,
        model,
        effort,
        flow,
        permission,
        tengu_max_iters,
        tengu_judge,
        sandbox_enabled,
        sandbox_backend,
        sandbox_tools,
    };

    // Final confirmation — show exactly what lands on disk.
    println!();
    print!("{}", summary(&resolved));
    let ok = Confirm::new("Write this config?")
        .with_default(true)
        .prompt()?;
    if !ok {
        return Err(InquireError::OperationCanceled.into());
    }
    Ok(resolved)
}

/// Ask for the model. When the agent can be reached, list its real models and let the
/// user pick (the window each exposes is shown), so they choose rather than guess an
/// opaque id. Listing opens a no-cost session — no turn is spent. Falls back to free-text
/// entry when the agent isn't installed/logged-in or exposes no model menu, so `init`
/// never hard-depends on a live agent.
async fn prompt_model(agent: &str, d: &Resolved, repo: &Path) -> Result<Option<String>> {
    println!();
    println!(
        "  {DIM}querying {agent} for its available models… (opens a session; no turn is spent){RESET}"
    );
    let menu = match tori::list_models(agent, repo).await {
        Ok(m) if !m.models.is_empty() => m,
        Ok(_) => {
            println!("  {DIM}{agent} exposes no model menu over ACP — enter an id by hand{RESET}");
            return optional_text(
                "Model (blank = the agent's default)",
                d.model.as_deref().unwrap_or(""),
                "an opaque id the agent offers, e.g. opus",
            );
        }
        Err(e) => {
            let why = e.to_string();
            let why = why.lines().next().unwrap_or("unavailable");
            println!("  {DIM}couldn't list {agent}'s models ({why}){RESET}");
            println!("  {DIM}enter an id by hand, or run `mugen doctor` to check the agent is logged in{RESET}");
            return optional_text(
                "Model (blank = the agent's default)",
                d.model.as_deref().unwrap_or(""),
                "an opaque id the agent offers, e.g. opus",
            );
        }
    };

    let (choices, start) = build_model_choices(&menu, d.model.as_deref());
    let choice = Select::new("Model — pick from what the agent offers", choices)
        .with_starting_cursor(start)
        .with_help_message(
            "the context window each model exposes is shown; (agent default) leaves it unset",
        )
        .prompt()?;
    Ok(choice.id)
}

/// A text prompt where empty submission means "unset" (`None`).
fn optional_text(message: &str, initial: &str, help: &str) -> Result<Option<String>> {
    let v = Text::new(message)
        .with_initial_value(initial)
        .with_help_message(help)
        .prompt()?;
    let v = v.trim();
    Ok(if v.is_empty() {
        None
    } else {
        Some(v.to_string())
    })
}

fn summary(r: &Resolved) -> String {
    let mut s = String::new();
    s.push_str(&format!("  {DIM}agent{RESET}       {}\n", r.agent));
    s.push_str(&format!(
        "  {DIM}model{RESET}       {}\n",
        r.model.as_deref().unwrap_or("(agent default)")
    ));
    s.push_str(&format!(
        "  {DIM}effort{RESET}      {}\n",
        r.effort.as_deref().unwrap_or("(agent default)")
    ));
    s.push_str(&format!(
        "  {DIM}flow{RESET}        {}\n",
        flow_kebab(r.flow)
    ));
    s.push_str(&format!(
        "  {DIM}permission{RESET}  {}\n",
        perm_kebab(r.permission)
    ));
    if r.flow == Flow::Tengu {
        s.push_str(&format!(
            "  {DIM}tengu{RESET}      max_iters={}, judge={}\n",
            r.tengu_max_iters, r.tengu_judge
        ));
    }
    s.push_str(&format!(
        "  {DIM}sandbox{RESET}    {}\n",
        if r.sandbox_enabled {
            match r.sandbox_backend {
                SandboxBackend::Apple => {
                    format!("enabled (apple / {APPLE_DEFAULT_IMAGE}; in-VM auth)")
                }
                SandboxBackend::Docker => {
                    if r.sandbox_tools.is_empty() {
                        "enabled (docker, no toolchains)".to_string()
                    } else {
                        let pins: Vec<String> =
                            r.sandbox_tools.iter().map(|p| p.as_spec()).collect();
                        format!("enabled (docker) — tools: {}", pins.join(", "))
                    }
                }
            }
        } else {
            "disabled (host)".into()
        }
    ));
    s
}

/// Catalog multiselect for sandbox toolchains (ADR-0021). Empty selection is valid.
fn prompt_sandbox_tools(d: &Resolved) -> Result<Vec<ToolPin>> {
    #[derive(Clone)]
    struct ToolChoice {
        id: &'static str,
        label: String,
    }
    impl std::fmt::Display for ToolChoice {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(f, "{}", self.label)
        }
    }

    let choices: Vec<ToolChoice> = toolchain::CATALOG
        .iter()
        .map(|e| ToolChoice {
            id: e.id,
            label: format!("{} → {}@{}", e.label, e.id, e.default_version),
        })
        .collect();
    let pre: Vec<usize> = choices
        .iter()
        .enumerate()
        .filter_map(|(i, c)| d.sandbox_tools.iter().any(|p| p.id == c.id).then_some(i))
        .collect();

    let selected = MultiSelect::new(
        "Sandbox toolchains (space to toggle; empty = agent-only)",
        choices,
    )
    .with_default(&pre)
    .with_help_message(
        "installed into the VM so gate.sh can find cargo/node; extras → .mugen/sandbox-setup.sh",
    )
    .prompt()?;

    Ok(selected
        .into_iter()
        .filter_map(|c| toolchain::default_pin_for_id(c.id))
        .collect())
}

// ── writing the files ─────────────────────────────────────────────────────────

fn write_config(working_folder: &Path, r: &Resolved) -> Result<()> {
    std::fs::create_dir_all(working_folder)
        .with_context(|| format!("creating {}", working_folder.display()))?;

    let cfg_path = config::project_config_path(working_folder);
    std::fs::write(&cfg_path, render_config_yml(r))
        .with_context(|| format!("writing {}", cfg_path.display()))?;

    // tengu.yml is only meaningful when the flow is tengu; leave any existing one
    // alone otherwise (dormant, not clobbered).
    if r.flow == Flow::Tengu {
        let anu_path = config::tengu_config_path(working_folder);
        std::fs::write(&anu_path, render_tengu_yml(r))
            .with_context(|| format!("writing {}", anu_path.display()))?;
    }
    Ok(())
}

fn render_config_yml(r: &Resolved) -> String {
    // Optional fields render as a live key when set, else a commented hint so the
    // reader sees the knob exists.
    let model = match &r.model {
        Some(m) => format!("model: {m}"),
        None => "# model:                # opaque id, e.g. opus — blank ⇒ agent default".into(),
    };
    let effort = match &r.effort {
        Some(e) => format!("effort: {e}"),
        None => "# effort:               # opaque level, e.g. high — blank ⇒ agent default".into(),
    };
    format!(
        "# .mugen/config.yml — how the junji driver runs this project (ADR-0007).
# Written by `mugen init`; read by `yokai` / `mugen doctor`.
# Precedence: CLI flag > this file > built-in default.
# Per-run choices (--once, --headless, --guarded, --host) are NOT here — they are
# launch flags, never persisted.

agent: {agent}              # claude | cursor | opencode
{model}
{effort}
flow: {flow}                # oni | tengu
permission: {perm}          # approve-all | approve-reads | deny-all

# Sandbox run mode (ADR-0020 / ADR-0021 / ADR-0024 / ADR-0026). When enabled, bare `yokai`
# launches into a Linux VM (`backend: docker` needs `sbx`; `apple` needs Apple
# Container). Use `yokai --host` to force the local supervisor.
# tools: always-pinned id@version — Docker backend only.
sandbox:
  enabled: {sandbox}
  backend: {backend}
{image}  # name: yokai-myproj     # optional — default yokai-<repo-basename>
{tools}
",
        agent = r.agent,
        model = model,
        effort = effort,
        flow = flow_kebab(r.flow),
        perm = perm_kebab(r.permission),
        sandbox = r.sandbox_enabled,
        backend = r.sandbox_backend.as_str(),
        image = render_sandbox_image(r),
        tools = render_sandbox_tools(r),
    )
}

fn render_sandbox_image(r: &Resolved) -> String {
    if r.sandbox_enabled && r.sandbox_backend == SandboxBackend::Apple {
        format!(
            "  image: {APPLE_DEFAULT_IMAGE}\n  # memory: 8g           # Apple VM RAM (default 8g; ADR-0026)\n  # cpus: 4              # Apple VM CPUs (default 4)\n"
        )
    } else {
        String::new()
    }
}

fn render_sandbox_tools(r: &Resolved) -> String {
    if !r.sandbox_enabled {
        return "  # tools: []             # docker only — e.g. [rust@stable, node@22]"
            .into();
    }
    if r.sandbox_backend == SandboxBackend::Apple {
        return "  # tools: []             # not supported on backend: apple (ADR-0024)".into();
    }
    if r.sandbox_tools.is_empty() {
        return "  tools: []".into();
    }
    let mut s = String::from("  tools:\n");
    for p in &r.sandbox_tools {
        s.push_str(&format!("    - {}\n", p.as_spec()));
    }
    // trim trailing newline — format! block already ends the file section
    s.pop();
    s
}

fn render_tengu_yml(r: &Resolved) -> String {
    format!(
        "# .mugen/tengu.yml — tuning for the tengu flow (used only when flow: tengu).
# The gate stays the authoritative sensor and the judge stays advisory — those are
# junji's contract (ADR-0006), not configurable here.

max_iters: {iters}          # coder iterations to turn the gate green before halting
judge: {judge}              # run the advisory review judge each iteration
# judge_model:              # optional — judge on a different model; blank ⇒ reuse model
# guides:                   # feedforward files the coder reads first
#   - docs/style.md
",
        iters = r.tengu_max_iters,
        judge = r.tengu_judge,
    )
}

/// Write the `CONTEXT.md` stub only if no `CONTEXT.md` exists — never overwrite a
/// stub the user filled in, or a real skeleton `begin` laid (ADR-0007: `init` never
/// touches skill-owned markdown).
fn write_context_stub_if_absent(working_folder: &Path) -> Result<()> {
    let path = working_folder.join("CONTEXT.md");
    if path.exists() {
        return Ok(());
    }
    std::fs::write(&path, CONTEXT_STUB).with_context(|| format!("writing {}", path.display()))
}

/// The marker line we grep for to keep [`ensure_gitignore`] idempotent across
/// reconfigure runs.
const GITIGNORE_MARKER: &str = "# --- junji: coding-agent & tool droppings ---";

/// The repo-root `.gitignore` block `init` manages: external coding-agent / tool
/// droppings that would otherwise dirty the working tree and trip junji's
/// post-phase clean-tree check (the `.cursor/` in the motivating halt). The
/// driver's own `.mugen/*.jsonl` audit logs are deliberately NOT listed — the
/// supervisor's dirty-check excludes them, and they must stay *tracked* so
/// `consolidate`'s `git rm -r .mugen/` removes them.
const GITIGNORE_BLOCK: &str = "# --- junji: coding-agent & tool droppings ---
# Written by `mugen init`. These dirty the tree but are never part of a phase's
# deliverable; leaving them tripped junji's post-phase clean-tree check. Edit freely.
.cursor/
.DS_Store
";

/// Ensure the repo-root `.gitignore` carries our managed block. Non-destructive
/// (an existing `.gitignore` keeps its entries; we append) and idempotent (the
/// marker makes a reconfigure re-run a no-op). Returns whether it wrote.
fn ensure_gitignore(repo: &Path) -> Result<bool> {
    let path = repo.join(".gitignore");
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    if existing.contains(GITIGNORE_MARKER) {
        return Ok(false);
    }
    let mut out = existing;
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n'); // don't glue our block onto the user's last line
    }
    if !out.is_empty() {
        out.push('\n'); // a blank line separating our block from theirs
    }
    out.push_str(GITIGNORE_BLOCK);
    std::fs::write(&path, &out).with_context(|| format!("writing {}", path.display()))?;
    Ok(true)
}

fn report(working_folder: &Path, r: &Resolved) {
    let live = working_folder.join("WORKLOG.md").is_file();
    if live {
        println!(
            "✓ reconfigured {} (config only — the working files were left untouched)",
            working_folder.display()
        );
    } else {
        println!("✓ initialized {}", working_folder.display());
    }
    println!(
        "  wrote {}{}",
        config::project_config_path(working_folder).display(),
        if r.flow == Flow::Tengu {
            format!(" + {}", config::tengu_config_path(working_folder).display())
        } else {
            String::new()
        }
    );
    if !live {
        println!("  next: open this repo in Claude Code and run  /junji begin");
    }
}

fn flow_kebab(f: Flow) -> &'static str {
    f.as_str()
}

fn perm_kebab(p: PermissionChoice) -> &'static str {
    match p {
        PermissionChoice::ApproveAll => "approve-all",
        PermissionChoice::ApproveReads => "approve-reads",
        PermissionChoice::DenyAll => "deny-all",
    }
}

/// Best-effort "is the target inside a git work tree?" — a non-fatal hint only.
async fn is_git_repo(repo: &Path) -> bool {
    tokio::process::Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(repo)
        .output()
        .await
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("mugen-init-{}-{tag}", std::process::id()))
    }

    fn opts(working_folder: PathBuf) -> InitOptions {
        InitOptions {
            // `repo` defaults to the working folder itself so `ensure_gitignore`
            // writes into the per-test temp dir, never the real cwd. Tests that
            // exercise the `.gitignore` set `repo` to a proper temp repo.
            repo: working_folder.clone(),
            working_folder,
            yes: true, // non-interactive: no prompts in tests
            agent: None,
            model: None,
            effort: None,
            flow: None,
            permission: None,
            tengu_max_iters: None,
        }
    }

    #[test]
    fn render_config_includes_apple_backend_and_image() {
        let r = Resolved {
            agent: "claude".into(),
            model: None,
            effort: None,
            flow: Flow::Oni,
            permission: PermissionChoice::ApproveAll,
            tengu_max_iters: 3,
            tengu_judge: true,
            sandbox_enabled: true,
            sandbox_backend: SandboxBackend::Apple,
            sandbox_tools: Vec::new(),
        };
        let yml = render_config_yml(&r);
        assert!(yml.contains("backend: apple"), "{yml}");
        assert!(yml.contains(&format!("image: {APPLE_DEFAULT_IMAGE}")), "{yml}");
        assert!(yml.contains("# memory: 8g"), "{yml}");
        assert!(yml.contains("# cpus: 4"), "{yml}");
        assert!(!yml.contains("tools:\n"), "{yml}");
    }

    #[test]
    fn render_config_docker_keeps_tools() {
        let r = Resolved {
            agent: "claude".into(),
            model: None,
            effort: None,
            flow: Flow::Oni,
            permission: PermissionChoice::ApproveAll,
            tengu_max_iters: 3,
            tengu_judge: true,
            sandbox_enabled: true,
            sandbox_backend: SandboxBackend::Docker,
            sandbox_tools: vec![toolchain::ToolPin::new("rust", "stable")],
        };
        let yml = render_config_yml(&r);
        assert!(yml.contains("backend: docker"), "{yml}");
        assert!(yml.contains("rust@stable"), "{yml}");
        assert!(!yml.contains("image:"), "{yml}");
    }

    #[tokio::test]
    async fn writes_config_stub_and_tengu_by_default() {
        let wf = scratch("default");
        let _ = std::fs::remove_dir_all(&wf);

        run(opts(wf.clone())).await.unwrap();

        let cfg = std::fs::read_to_string(wf.join("config.yml")).unwrap();
        assert!(cfg.contains("agent: claude"));
        assert!(cfg.contains("flow: tengu")); // wizard/default flow is tengu
        assert!(
            cfg.contains("enabled: false"),
            "sandbox defaults off in --yes path: {cfg}"
        );
        assert!(
            cfg.contains("backend: docker"),
            "sandbox backend defaults to docker: {cfg}"
        );
        // tengu flow ⇒ tengu.yml written.
        assert!(wf.join("tengu.yml").is_file());
        // the stub is written, but no skeleton (no WORKLOG).
        let ctx = std::fs::read_to_string(wf.join("CONTEXT.md")).unwrap();
        assert_eq!(ctx, CONTEXT_STUB);
        assert!(!wf.join("WORKLOG.md").exists());

        let _ = std::fs::remove_dir_all(&wf);
    }

    #[tokio::test]
    async fn oni_writes_no_tengu_yml() {
        let wf = scratch("oni");
        let _ = std::fs::remove_dir_all(&wf);

        let mut o = opts(wf.clone());
        o.flow = Some(Flow::Oni);
        run(o).await.unwrap();

        let cfg = std::fs::read_to_string(wf.join("config.yml")).unwrap();
        assert!(cfg.contains("flow: oni"));
        assert!(!wf.join("tengu.yml").exists());

        let _ = std::fs::remove_dir_all(&wf);
    }

    #[tokio::test]
    async fn never_overwrites_an_existing_context() {
        let wf = scratch("ctx");
        let _ = std::fs::remove_dir_all(&wf);
        std::fs::create_dir_all(&wf).unwrap();
        std::fs::write(wf.join("CONTEXT.md"), "# hand-written\n").unwrap();

        run(opts(wf.clone())).await.unwrap();

        // CONTEXT untouched; config still written.
        assert_eq!(
            std::fs::read_to_string(wf.join("CONTEXT.md")).unwrap(),
            "# hand-written\n"
        );
        assert!(wf.join("config.yml").is_file());

        let _ = std::fs::remove_dir_all(&wf);
    }

    #[tokio::test]
    async fn reconfigure_keeps_existing_values_as_defaults() {
        let wf = scratch("reconf");
        let _ = std::fs::remove_dir_all(&wf);
        std::fs::create_dir_all(&wf).unwrap();
        // A live project (WORKLOG present) with a cursor config.
        std::fs::write(wf.join("WORKLOG.md"), "# live\n").unwrap();
        std::fs::write(wf.join("config.yml"), "agent: cursor\nflow: oni\n").unwrap();

        // Re-run with no overrides: existing values survive (no reset to claude/tengu).
        run(opts(wf.clone())).await.unwrap();

        let cfg = std::fs::read_to_string(wf.join("config.yml")).unwrap();
        assert!(cfg.contains("agent: cursor"));
        assert!(cfg.contains("flow: oni"));

        let _ = std::fs::remove_dir_all(&wf);
    }

    #[tokio::test]
    async fn init_persists_opencode_agent_choice() {
        let wf = scratch("opencode");
        let _ = std::fs::remove_dir_all(&wf);
        let mut options = opts(wf.clone());
        options.agent = Some("opencode".to_string());

        run(options).await.unwrap();

        let cfg = std::fs::read_to_string(wf.join("config.yml")).unwrap();
        assert!(cfg.contains("agent: opencode"));

        let _ = std::fs::remove_dir_all(&wf);
    }

    #[test]
    fn human_tokens_compact() {
        assert_eq!(human_tokens(200_000), "200k");
        assert_eq!(human_tokens(1_000_000), "1M");
        assert_eq!(human_tokens(1_500_000), "1.5M");
        assert_eq!(human_tokens(512), "512");
    }

    #[test]
    fn model_choices_label_window_and_select_default() {
        let menu = tori::ModelMenu {
            current: Some("opus".to_string()),
            models: vec![
                tori::ModelInfo {
                    id: "opus".to_string(),
                    name: "Claude Opus".to_string(),
                    description: None,
                    context_window: Some(200_000),
                },
                tori::ModelInfo {
                    id: "sonnet".to_string(),
                    name: "Claude Sonnet".to_string(),
                    description: None,
                    context_window: None,
                },
            ],
        };
        // "(agent default)" + the two models.
        let (choices, start) = build_model_choices(&menu, Some("sonnet"));
        assert_eq!(choices.len(), 3);
        assert!(choices[0].id.is_none());
        // opus shows its window and a "(current)" tag.
        assert!(choices[1].label.contains("200k"));
        assert!(choices[1].label.contains("(current)"));
        // the cursor starts on the configured model (sonnet, index 2).
        assert_eq!(start, 2);
        assert_eq!(choices[2].id.as_deref(), Some("sonnet"));
        // an unknown configured model falls back to "(agent default)".
        let (_c, start0) = build_model_choices(&menu, Some("haiku"));
        assert_eq!(start0, 0);
    }

    #[tokio::test]
    async fn init_writes_a_repo_root_gitignore_for_tool_noise() {
        let repo = scratch("gi-new");
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        let mut o = opts(repo.join(".mugen"));
        o.repo = repo.clone();

        run(o).await.unwrap();

        let gi = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
        assert!(
            gi.contains(".cursor/"),
            "should ignore cursor droppings: {gi}"
        );

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn init_gitignore_preserves_existing_and_is_idempotent() {
        let repo = scratch("gi-idem");
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();

        // Two runs (init, then a reconfigure) must not duplicate the block.
        let mut first = opts(repo.join(".mugen"));
        first.repo = repo.clone();
        run(first).await.unwrap();
        let mut second = opts(repo.join(".mugen"));
        second.repo = repo.clone();
        run(second).await.unwrap();

        let gi = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
        assert!(gi.contains("target/"), "preserves the user's entries: {gi}");
        assert_eq!(
            gi.matches(".cursor/").count(),
            1,
            "a reconfigure re-run must not duplicate the block: {gi}"
        );

        let _ = std::fs::remove_dir_all(&repo);
    }
}
