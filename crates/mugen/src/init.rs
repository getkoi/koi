//! `mugen init` — an interactive **config wizard** that sets up how the driver runs
//! a project (ADR-0007 / ADR-0004).
//!
//! It writes the driver's per-project config under `.mugen/run/` — `config.yml` and,
//! when the flow is tengu, `tengu.yml` — plus durable sandbox settings in
//! `.mugen/sandbox.yml` and a `CONTEXT.md` stub that points the reader at
//! `/junji begin`. It does **not** lay the markdown skeleton: that stays the skill's
//! `begin` verb (sourced from the skill's `references/`), which also surveys the repo.
//! So `init` owns only driver-owned files; the skill owns the markdown.
//!
//! Interaction: a TTY with no `--yes` gets the wizard; `--yes`, explicit flags, or
//! no TTY (CI) write the resolved values without prompting (ADR-0004 — never hang
//! unattended). Re-running loads the existing config as the wizard's defaults
//! (reconfigure); the skeleton (`WORKLOG.md`, a filled `CONTEXT.md`) is never
//! touched.

use anyhow::{bail, Context, Result};
use inquire::{Confirm, CustomType, InquireError, Select, Text};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use yokai::config::{
    self, load_sandbox, project_home_of, sandbox_config_path, Flow, PermissionChoice,
    SandboxBackend, SANDBOX_DOCKERFILE_NAME,
};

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
    /// Repo-owned OCI image — required when [`Self::sandbox_enabled`].
    sandbox_image: String,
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

/// The placeholder written to `.mugen/run/CONTEXT.md`. Its only jobs are to exist
/// (marking the folder initialized) and to point a reader at `/junji begin`, which
/// replaces it with the real skeleton.
pub const CONTEXT_STUB: &str = r#"# junji — not scaffolded yet

This folder was created by `mugen init`, which wrote the driver's config under
`.mugen/run/` (`config.yml`) and durable sandbox settings in `.mugen/sandbox.yml`.
The junji *working files* have **not** been written yet — this `CONTEXT.md` is a
placeholder.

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
    let project_home = project_home_of(&working_folder);

    maybe_print_migration_hint(&project_home, &working_folder);

    // Existing config becomes the defaults, so a re-run is a reconfigure rather than
    // a reset. The *wizard* defaults a new project's flow to tengu (ADR-0007); the
    // binary's no-config fallback stays oni (in `config::resolve`).
    let proj = config::load_project(&working_folder).unwrap_or_default();
    let anu = config::load_tengu(&working_folder).unwrap_or_default();
    let sandbox_file = load_sandbox(&project_home).unwrap_or_default();
    let sandbox_backend = sandbox_file.backend.unwrap_or_default();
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
        sandbox_enabled: sandbox_file.enabled.unwrap_or(false),
        sandbox_backend,
        sandbox_image: sandbox_file.image.unwrap_or_default(),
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
        let mut r = defaults;
        // Non-interactive: if sandbox is on but image unset, use the suggested local tag.
        if r.sandbox_enabled && r.sandbox_image.trim().is_empty() {
            r.sandbox_image = suggested_sandbox_image_tag(&opts.repo);
        }
        r
    };

    validate_sandbox(&resolved)?;
    write_config(&working_folder, &resolved)?;
    let wrote_dockerfile =
        write_sandbox_dockerfile_if_absent(&project_home, &resolved, &opts.repo)?;
    write_context_stub_if_absent(&working_folder)?;
    let wrote_gitignore = ensure_gitignore(&opts.repo)?;

    report(&working_folder, &resolved, wrote_dockerfile, &opts.repo);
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

fn validate_sandbox(r: &Resolved) -> Result<()> {
    if r.sandbox_enabled && r.sandbox_image.trim().is_empty() {
        bail!(
            "sandbox enabled requires an OCI `image` in .mugen/sandbox.yml \
             (repo-owned template — ADR-0027)"
        );
    }
    Ok(())
}

fn maybe_print_migration_hint(project_home: &Path, working_folder: &Path) {
    let legacy_config = project_home.join("config.yml");
    let run_dir = project_home.join("run");
    if legacy_config.is_file() && !run_dir.is_dir() && working_folder != project_home {
        eprintln!(
            "  note: legacy flat layout detected at {} — move driver/skill files into {}/ \
             and extract the sandbox block into {}/sandbox.yml, then re-run `mugen init`",
            legacy_config.display(),
            run_dir.display(),
            project_home.display()
        );
    }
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
    println!("  {DIM}writes .mugen/run/config.yml and .mugen/sandbox.yml.{RESET}");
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

    let (sandbox_backend, sandbox_image) = if sandbox_enabled {
        let backend = {
            let choice = Select::new(
                "Sandbox backend — which engine?",
                vec![
                    "docker — Docker Sandboxes (`sbx`)",
                    "apple — Apple Container (`container`; macOS 26 + Apple silicon)",
                ],
            )
            .with_starting_cursor(match d.sandbox_backend {
                SandboxBackend::Docker => 0,
                SandboxBackend::Apple => 1,
            })
            .with_help_message("docker is the default; apple uses repo-owned OCI images")
            .prompt()?;
            if choice.starts_with("apple") {
                SandboxBackend::Apple
            } else {
                SandboxBackend::Docker
            }
        };
        let image = prompt_sandbox_image(d, repo)?;
        (backend, image)
    } else {
        (SandboxBackend::Docker, String::new())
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
        sandbox_image,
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

/// Ask for the repo-owned OCI image when sandbox is enabled (both backends).
fn prompt_sandbox_image(d: &Resolved, repo: &Path) -> Result<String> {
    let suggested = if d.sandbox_image.trim().is_empty() {
        suggested_sandbox_image_tag(repo)
    } else {
        d.sandbox_image.clone()
    };
    let build_cmd = sandbox_build_command(d.sandbox_backend, &suggested);
    let v = Text::new("Sandbox OCI image — tag built from .mugen/Dockerfile.sandbox?")
        .with_initial_value(&suggested)
        .with_help_message(&build_cmd)
        .prompt()?;
    let v = v.trim().to_string();
    if v.is_empty() {
        bail!("sandbox enabled requires an OCI image");
    }
    if is_agentless_stock_image(&v) {
        eprintln!(
            "  {DIM}warning{RESET}: `{v}` is a stock base without a coding agent — \
             build `.mugen/{SANDBOX_DOCKERFILE_NAME}` (agent baked in) or preflight will fail"
        );
    }
    Ok(v)
}

/// One-liner to build `.mugen/Dockerfile.sandbox` for the chosen backend.
fn sandbox_build_command(backend: SandboxBackend, tag: &str) -> String {
    match backend {
        SandboxBackend::Apple => format!(
            "container build -f .mugen/{SANDBOX_DOCKERFILE_NAME} -t {tag} .  (Apple — no Docker Desktop)"
        ),
        SandboxBackend::Docker => format!(
            "docker build -f .mugen/{SANDBOX_DOCKERFILE_NAME} -t {tag} .  (needs Docker daemon)"
        ),
    }
}

/// Local image tag suggestion: `mugen-<repo-basename>-sandbox`.
fn suggested_sandbox_image_tag(repo: &Path) -> String {
    let base = repo
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("project");
    let sanitized: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("mugen-{sanitized}-sandbox")
}

/// Stock bases that do not include a coding agent CLI (ADR-0028 footgun list).
fn is_agentless_stock_image(image: &str) -> bool {
    let lower = image.to_ascii_lowercase();
    let name = lower.split('/').next_back().unwrap_or(&lower);
    matches!(
        name,
        "node:22-bookworm"
            | "node:22"
            | "node:20-bookworm"
            | "node:20"
            | "ubuntu:24.04"
            | "ubuntu:22.04"
            | "debian:bookworm"
            | "debian:12"
    ) || name.starts_with("node:")
        || name.starts_with("ubuntu:")
        || name.starts_with("debian:")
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
            format!(
                "enabled ({}/{}; repo-owned OCI image)",
                r.sandbox_backend.as_str(),
                r.sandbox_image
            )
        } else {
            "disabled (host)".into()
        }
    ));
    s
}

// ── writing the files ─────────────────────────────────────────────────────────

fn write_config(working_folder: &Path, r: &Resolved) -> Result<()> {
    let project_home = project_home_of(working_folder);
    std::fs::create_dir_all(working_folder)
        .with_context(|| format!("creating {}", working_folder.display()))?;
    std::fs::create_dir_all(&project_home)
        .with_context(|| format!("creating {}", project_home.display()))?;

    let cfg_path = config::project_config_path(working_folder);
    std::fs::write(&cfg_path, render_config_yml(r))
        .with_context(|| format!("writing {}", cfg_path.display()))?;

    let sandbox_path = sandbox_config_path(&project_home);
    std::fs::write(&sandbox_path, render_sandbox_yml(r))
        .with_context(|| format!("writing {}", sandbox_path.display()))?;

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
        "# .mugen/run/config.yml — how the junji driver runs this project (ADR-0007 / ADR-0004).
# Written by `mugen init`; read by `yokai` / `mugen doctor`.
# Precedence: CLI flag > this file > built-in default.
# Per-run choices (--once, --headless, --guarded, --host) are NOT here — they are
# launch flags, never persisted.
# Durable sandbox settings live in ../sandbox.yml (project home).

agent: {agent}              # claude | cursor | opencode
{model}
{effort}
flow: {flow}                # oni | tengu
permission: {perm}          # approve-all | approve-reads | deny-all
",
        agent = r.agent,
        model = model,
        effort = effort,
        flow = flow_kebab(r.flow),
        perm = perm_kebab(r.permission),
    )
}

fn render_sandbox_yml(r: &Resolved) -> String {
    if !r.sandbox_enabled {
        return "# .mugen/sandbox.yml — durable sandbox declaration (ADR-0027 / ADR-0028).
# Written by `mugen init`; read by `yokai` / `mugen doctor`.
# When enabled, bare `yokai` launches into a Linux VM from the image built via
# .mugen/Dockerfile.sandbox. Use `yokai --host` to force the local supervisor.

enabled: false
# backend: docker          # docker | apple
# name: yokai-myproj       # optional — default yokai-<repo-basename>
# image: mugen-myproj-sandbox  # required when enabled — build .mugen/Dockerfile.sandbox
# memory: 8g               # Apple VM RAM only (default 8g; ADR-0026)
# cpus: 4                  # Apple VM CPUs only (default 4)
# After rebuilding the image, recreate the named sandbox (ADR-0028).
"
        .into();
    }

    let apple_hints = if r.sandbox_backend == SandboxBackend::Apple {
        "\n# memory: 8g               # Apple VM RAM (default 8g; ADR-0026)\n# cpus: 4                  # Apple VM CPUs (default 4)"
    } else {
        ""
    };

    format!(
        "# .mugen/sandbox.yml — durable sandbox declaration (ADR-0027 / ADR-0028).
# Written by `mugen init`; read by `yokai` / `mugen doctor`.
# Build the image from .mugen/Dockerfile.sandbox, then set `image:` to that tag.
# After rebuilding the image, recreate the named sandbox.
# Use `yokai --host` to force the local supervisor.

enabled: true
backend: {backend}
image: {image}
# name: yokai-myproj         # optional — default yokai-<repo-basename>{apple_hints}
",
        backend = r.sandbox_backend.as_str(),
        image = r.sandbox_image,
        apple_hints = apple_hints,
    )
}

fn render_tengu_yml(r: &Resolved) -> String {
    format!(
        "# .mugen/run/tengu.yml — tuning for the tengu flow (used only when flow: tengu).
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
/// `consolidate`'s `git rm -r .mugen/run/` removes them; durable project-home files stay.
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

/// Write `.mugen/Dockerfile.sandbox` once when sandbox is enabled (ADR-0028).
/// Never overwrites a hand-maintained file. Returns whether it wrote.
fn write_sandbox_dockerfile_if_absent(
    project_home: &Path,
    r: &Resolved,
    repo: &Path,
) -> Result<bool> {
    if !r.sandbox_enabled {
        return Ok(false);
    }
    let path = project_home.join(SANDBOX_DOCKERFILE_NAME);
    if path.is_file() {
        return Ok(false);
    }
    std::fs::create_dir_all(project_home)
        .with_context(|| format!("creating {}", project_home.display()))?;
    let tag = if r.sandbox_image.trim().is_empty() {
        suggested_sandbox_image_tag(repo)
    } else {
        r.sandbox_image.clone()
    };
    std::fs::write(&path, render_sandbox_dockerfile(r, &tag))
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(true)
}

/// Agent-aware Dockerfile body for the project home (ADR-0028).
fn render_sandbox_dockerfile(r: &Resolved, image_tag: &str) -> String {
    let from = match r.sandbox_backend {
        SandboxBackend::Docker => "docker/sandbox-templates:shell-docker",
        SandboxBackend::Apple => "node:22-bookworm",
    };
    let agent_install = match r.agent.as_str() {
        "opencode" => "# OpenCode CLI (tori drives `opencode acp`)\n\
RUN npm install -g opencode-ai@latest \\\n\
 && command -v opencode\n"
            .to_string(),
        "claude" => "# Claude ACP uses Node/npx; ensure node+npm+npx exist.\n\
# Optional: RUN npm install -g @anthropic-ai/claude-code\n\
RUN command -v node && command -v npm && command -v npx\n"
            .to_string(),
        "cursor" => "# Cursor Agent must be `cursor-agent` on PATH.\n\
# Bake your vendor binary here, or use optional .mugen/sandbox-setup.sh.\n\
RUN echo \"Install cursor-agent into this image before yokai preflight\" >&2 && false\n"
            .to_string(),
        other => {
            format!("# Unknown agent `{other}` — install its CLI so preflight finds it on PATH.\n")
        }
    };
    let user_footer = match r.sandbox_backend {
        SandboxBackend::Docker => "USER agent\nWORKDIR /home/agent\n",
        SandboxBackend::Apple => "WORKDIR /workspace\n",
    };

    format!(
        "# .mugen/Dockerfile.sandbox — build the sandbox OCI image (ADR-0028).\n\
# Scaffolded by `mugen init` for agent `{agent}` / backend `{backend}`.\n\
# Edit freely; init will not overwrite this file.\n\
#\n\
#   {build_cmd}\n\
#   # then ensure .mugen/sandbox.yml has: image: {tag}\n\
# After rebuilding, recreate the named sandbox (sbx rm / container rm).\n\
\n\
FROM {from}\n\
\n\
USER root\n\
RUN apt-get update -qq \\\n\
 && apt-get install -y -qq curl ca-certificates git \\\n\
 && rm -rf /var/lib/apt/lists/*\n\
\n\
{agent_install}\n\
{user_footer}",
        agent = r.agent,
        backend = r.sandbox_backend.as_str(),
        tag = image_tag,
        build_cmd = sandbox_build_command(r.sandbox_backend, image_tag),
        from = from,
        agent_install = agent_install,
        user_footer = user_footer,
    )
}

fn report(working_folder: &Path, r: &Resolved, wrote_dockerfile: bool, repo: &Path) {
    let project_home = project_home_of(working_folder);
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
        "  wrote {}{} + {}",
        config::project_config_path(working_folder).display(),
        if r.flow == Flow::Tengu {
            format!(" + {}", config::tengu_config_path(working_folder).display())
        } else {
            String::new()
        },
        sandbox_config_path(&project_home).display()
    );
    if r.sandbox_enabled {
        let df = project_home.join(SANDBOX_DOCKERFILE_NAME);
        let tag = if r.sandbox_image.trim().is_empty() {
            suggested_sandbox_image_tag(repo)
        } else {
            r.sandbox_image.clone()
        };
        if wrote_dockerfile {
            println!("  wrote {}", df.display());
        } else if df.is_file() {
            println!("  kept  {} (already present)", df.display());
        }
        println!("  build: {}", sandbox_build_command(r.sandbox_backend, &tag));
        println!("  note: after rebuilding the image, recreate the named sandbox before yokai");
    }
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

    fn run_layout(tag: &str) -> (PathBuf, PathBuf) {
        let repo = scratch(tag);
        let _ = std::fs::remove_dir_all(&repo);
        let home = repo.join(".mugen");
        let run = home.join("run");
        (repo, run)
    }

    #[test]
    fn render_sandbox_enabled_apple_includes_image_and_hints() {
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
            sandbox_image: "ubuntu:24.04".into(),
        };
        let yml = render_sandbox_yml(&r);
        assert!(yml.contains("enabled: true"), "{yml}");
        assert!(yml.contains("backend: apple"), "{yml}");
        assert!(yml.contains("image: ubuntu:24.04"), "{yml}");
        assert!(yml.contains("# memory: 8g"), "{yml}");
        assert!(yml.contains("# cpus: 4"), "{yml}");
    }

    #[test]
    fn render_sandbox_enabled_docker_includes_image() {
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
            sandbox_image: "node:22-bookworm".into(),
        };
        let yml = render_sandbox_yml(&r);
        assert!(yml.contains("backend: docker"), "{yml}");
        assert!(yml.contains("image: node:22-bookworm"), "{yml}");
    }

    #[test]
    fn render_config_has_no_sandbox_block() {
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
            sandbox_image: "node:22".into(),
        };
        let yml = render_config_yml(&r);
        assert!(!yml.contains("sandbox:"), "{yml}");
        assert!(yml.contains(".mugen/run/config.yml"), "{yml}");
    }

    #[test]
    fn render_sandbox_dockerfile_opencode_apple_installs_cli() {
        let r = Resolved {
            agent: "opencode".into(),
            model: None,
            effort: None,
            flow: Flow::Oni,
            permission: PermissionChoice::ApproveAll,
            tengu_max_iters: 3,
            tengu_judge: true,
            sandbox_enabled: true,
            sandbox_backend: SandboxBackend::Apple,
            sandbox_image: "mugen-landing-sandbox".into(),
        };
        let df = render_sandbox_dockerfile(&r, "mugen-landing-sandbox");
        assert!(df.contains("FROM node:22-bookworm"), "{df}");
        assert!(df.contains("opencode-ai@latest"), "{df}");
        assert!(df.contains("mugen-landing-sandbox"), "{df}");
    }

    #[test]
    fn write_dockerfile_once_and_never_overwrite() {
        let (repo, _run) = run_layout("df-once");
        let home = repo.join(".mugen");
        std::fs::create_dir_all(&home).unwrap();
        let r = Resolved {
            agent: "opencode".into(),
            model: None,
            effort: None,
            flow: Flow::Tengu,
            permission: PermissionChoice::ApproveAll,
            tengu_max_iters: 3,
            tengu_judge: true,
            sandbox_enabled: true,
            sandbox_backend: SandboxBackend::Apple,
            sandbox_image: "mugen-df-once-sandbox".into(),
        };
        assert!(write_sandbox_dockerfile_if_absent(&home, &r, &repo).unwrap());
        let path = home.join(SANDBOX_DOCKERFILE_NAME);
        assert!(path.is_file());
        std::fs::write(&path, "# hand-edited\n").unwrap();
        assert!(!write_sandbox_dockerfile_if_absent(&home, &r, &repo).unwrap());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "# hand-edited\n");
        let _ = std::fs::remove_dir_all(&repo);
    }

    #[test]
    fn suggested_tag_sanitizes_repo_basename() {
        assert_eq!(
            suggested_sandbox_image_tag(Path::new("/tmp/My Proj")),
            "mugen-my-proj-sandbox"
        );
    }

    #[test]
    fn agentless_stock_images_detected() {
        assert!(is_agentless_stock_image("node:22-bookworm"));
        assert!(is_agentless_stock_image("ubuntu:24.04"));
        assert!(!is_agentless_stock_image("mugen-landing-sandbox"));
    }

    #[test]
    fn render_sandbox_disabled_stub() {
        let r = Resolved {
            agent: "claude".into(),
            model: None,
            effort: None,
            flow: Flow::Oni,
            permission: PermissionChoice::ApproveAll,
            tengu_max_iters: 3,
            tengu_judge: true,
            sandbox_enabled: false,
            sandbox_backend: SandboxBackend::Docker,
            sandbox_image: String::new(),
        };
        let yml = render_sandbox_yml(&r);
        assert!(yml.contains("enabled: false"), "{yml}");
        assert!(yml.contains("# image: mugen-myproj-sandbox"), "{yml}");
        assert!(yml.contains("Dockerfile.sandbox"), "{yml}");
    }

    #[tokio::test]
    async fn writes_config_stub_and_tengu_by_default() {
        let (repo, run_dir) = run_layout("default");

        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        super::run(o).await.unwrap();

        let cfg = std::fs::read_to_string(run_dir.join("config.yml")).unwrap();
        assert!(cfg.contains("agent: claude"));
        assert!(cfg.contains("flow: tengu")); // wizard/default flow is tengu
        assert!(
            !cfg.contains("sandbox:"),
            "sandbox lives in sandbox.yml: {cfg}"
        );

        let sandbox = std::fs::read_to_string(repo.join(".mugen/sandbox.yml")).unwrap();
        assert!(
            sandbox.contains("enabled: false"),
            "sandbox defaults off in --yes path: {sandbox}"
        );

        // tengu flow ⇒ tengu.yml written.
        assert!(run_dir.join("tengu.yml").is_file());
        // the stub is written, but no skeleton (no WORKLOG).
        let ctx = std::fs::read_to_string(run_dir.join("CONTEXT.md")).unwrap();
        assert_eq!(ctx, CONTEXT_STUB);
        assert!(!run_dir.join("WORKLOG.md").exists());

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn oni_writes_no_tengu_yml() {
        let (repo, run_dir) = run_layout("oni");

        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        o.flow = Some(Flow::Oni);
        super::run(o).await.unwrap();

        let cfg = std::fs::read_to_string(run_dir.join("config.yml")).unwrap();
        assert!(cfg.contains("flow: oni"));
        assert!(!run_dir.join("tengu.yml").exists());
        assert!(repo.join(".mugen/sandbox.yml").is_file());

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn never_overwrites_an_existing_context() {
        let (repo, run_dir) = run_layout("ctx");
        std::fs::create_dir_all(&run_dir).unwrap();
        std::fs::write(run_dir.join("CONTEXT.md"), "# hand-written\n").unwrap();

        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        super::run(o).await.unwrap();

        // CONTEXT untouched; config still written.
        assert_eq!(
            std::fs::read_to_string(run_dir.join("CONTEXT.md")).unwrap(),
            "# hand-written\n"
        );
        assert!(run_dir.join("config.yml").is_file());

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn reconfigure_keeps_existing_values_as_defaults() {
        let (repo, run_dir) = run_layout("reconf");
        std::fs::create_dir_all(&run_dir).unwrap();
        // A live project (WORKLOG present) with a cursor config.
        std::fs::write(run_dir.join("WORKLOG.md"), "# live\n").unwrap();
        std::fs::write(run_dir.join("config.yml"), "agent: cursor\nflow: oni\n").unwrap();

        // Re-run with no overrides: existing values survive (no reset to claude/tengu).
        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        super::run(o).await.unwrap();

        let cfg = std::fs::read_to_string(run_dir.join("config.yml")).unwrap();
        assert!(cfg.contains("agent: cursor"));
        assert!(cfg.contains("flow: oni"));

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn init_persists_opencode_agent_choice() {
        let (repo, run_dir) = run_layout("opencode");

        let mut options = opts(run_dir.clone());
        options.repo = repo.clone();
        options.agent = Some("opencode".to_string());

        super::run(options).await.unwrap();

        let cfg = std::fs::read_to_string(run_dir.join("config.yml")).unwrap();
        assert!(cfg.contains("agent: opencode"));

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn enabled_sandbox_without_image_gets_suggested_tag() {
        let (repo, run_dir) = run_layout("sandbox-no-image");
        std::fs::create_dir_all(repo.join(".mugen")).unwrap();
        std::fs::write(
            repo.join(".mugen/sandbox.yml"),
            "enabled: true\nbackend: apple\n",
        )
        .unwrap();

        let mut o = opts(run_dir.clone());
        o.repo = repo.clone();
        o.agent = Some("opencode".into());
        super::run(o).await.unwrap();

        let sandbox = std::fs::read_to_string(repo.join(".mugen/sandbox.yml")).unwrap();
        assert!(
            sandbox.contains("image: mugen-"),
            "suggested local tag filled in: {sandbox}"
        );
        assert!(
            sandbox.contains("-sandbox"),
            "tag ends with -sandbox: {sandbox}"
        );
        let df = std::fs::read_to_string(repo.join(".mugen/Dockerfile.sandbox")).unwrap();
        assert!(df.contains("opencode-ai@latest"), "{df}");
        assert!(df.contains("FROM node:22-bookworm"), "{df}");

        let _ = std::fs::remove_dir_all(&repo);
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
        let mut o = opts(repo.join(".mugen/run"));
        o.repo = repo.clone();

        super::run(o).await.unwrap();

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
        let mut first = opts(repo.join(".mugen/run"));
        first.repo = repo.clone();
        super::run(first).await.unwrap();
        let mut second = opts(repo.join(".mugen/run"));
        second.repo = repo.clone();
        super::run(second).await.unwrap();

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
