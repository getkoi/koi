//! `koi setup` — scaffold the **durable project home** at `.koi/` (ADR-0004 /
//! ADR-0032). Once per repo; runs are configured separately by `koi init` and
//! driven by `yokai` — setup never initiates a run.
//!
//! It owns every durable, cross-run write:
//!
//! - `.koi/sensors/` + a README pointer (never an executable sensor — the bar is
//!   authored by the yokai skill / `/junji plan`, ADR-0005 / ADR-0029)
//! - `.koi/sandbox.yml` — the durable isolation declaration (ADR-0027)
//! - `.koi/Dockerfile.sandbox` — write-if-absent when sandbox is on (ADR-0028)
//! - the managed repo-root `.gitignore` block (`init` also ensures it, as a safety
//!   net — the marker keeps re-runs idempotent)
//!
//! Interaction mirrors `init`: a TTY with no `--yes` gets the ratatui step strip
//! (ADR-0030); `--yes` or no TTY (CI) writes the resolved values silently — flags
//! pre-seed either path. Re-running loads the existing `sandbox.yml` as defaults
//! (reconfigure, not reset); hand-edited files are never overwritten.

use anyhow::{bail, Context, Result};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use yokai::config::{
    self, load_sandbox, sandbox_config_path, PermissionChoice, SandboxBackend,
    SANDBOX_DOCKERFILE_NAME, SETUP_SCRIPT_NAME,
};
use yokai::sensors::SENSORS_DIR_NAME;

use crate::init::Resolved;

/// What `setup` was asked for: where the project home lives, and any pre-supplied
/// values (flags). `None` fields fall back to the existing `sandbox.yml`, then to
/// built-in defaults.
pub struct SetupOptions {
    pub project_home: PathBuf,
    pub repo: PathBuf,
    /// Skip the wizard; write the resolved values silently (CI / scripting).
    pub yes: bool,
    pub sandbox: Option<bool>,
    pub backend: Option<SandboxBackend>,
    pub image: Option<String>,
    /// Agents the Dockerfile scaffold targets (repeatable). Unioned with agents from
    /// `.koi/run/config.yml` roles when present. Not written anywhere.
    pub agents: Vec<String>,
}

/// The pointer written once into `.koi/sensors/README.md`. Deliberately not a
/// sensor: discovery matches only `*.sh` (ADR-0029), and setup never writes an
/// executable script — a scaffolded always-pass sensor would defeat the bar.
pub const SENSORS_README: &str = r#"# Sensors — the verification bar

Each `*.sh` in this folder is one atomic sensor: one concern, exit 0 ⇒ pass.
The driver runs them in filename order, fail-fast; the gate is green only when
every sensor passes. No `*.sh` here ⇒ the gate FAILS CLOSED and every phase
halts red — this folder must not stay empty.

`koi setup` never writes sensor scripts for you. To author them:

- the **yokai skill** (`skills/yokai/`) surveys the repo and wires a bar per stack
- `/junji plan` pins the verification bar these scripts encode

Convention: `NN-name.sh` so order reads at a glance (`10-build.sh`,
`20-test.sh`, `30-lint.sh`). Smoke-test from the repo root:

    bash .koi/sensors/<name>.sh

This README is not a sensor (only `*.sh` is discovered). Scripts here are
durable — they survive `/junji consolidate` (framework ADR-0004 / ADR-0005;
driver ADR-0029).
"#;

/// What a run of `setup` actually touched — drives the report.
struct Wrote {
    sensors_readme: bool,
    dockerfile: bool,
    gitignore: bool,
}

/// Collect distinct agents for the Dockerfile scaffold (ADR-0038): CLI `--agent`
/// values, then config.yml default + `roles.*.agent`, else `claude`.
fn collect_scaffold_agents(cli_agents: &[String], project_home: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let push = |out: &mut Vec<String>, a: &str| {
        let a = a.trim();
        if a.is_empty() {
            return;
        }
        if !out.iter().any(|x| x == a) {
            out.push(a.to_string());
        }
    };
    for a in cli_agents {
        push(&mut out, a);
    }
    let proj = config::load_project(&project_home.join("run")).unwrap_or_default();
    if let Some(a) = &proj.agent {
        push(&mut out, a);
    }
    if let Some(roles) = &proj.roles {
        for ov in [
            roles.plan.as_ref(),
            roles.coder.as_ref(),
            roles.judge.as_ref(),
            roles.seal.as_ref(),
            roles.triage.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(a) = &ov.agent {
                push(&mut out, a);
            }
        }
    }
    if out.is_empty() {
        out.push("claude".into());
    }
    // Stable order: claude → cursor → opencode → codex → others.
    out.sort_by_key(|a| match a.as_str() {
        "claude" => 0,
        "cursor" => 1,
        "opencode" => 2,
        "codex" => 3,
        _ => 4,
    });
    out
}

/// Run the wizard (or the non-interactive path) and scaffold the project home.
pub async fn run(opts: SetupOptions) -> Result<()> {
    let project_home = opts.project_home.clone();

    // The existing declaration becomes the defaults, so a re-run is a reconfigure
    // rather than a reset.
    let sandbox_file = load_sandbox(&project_home).unwrap_or_default();
    let scaffold_agents = collect_scaffold_agents(&opts.agents, &project_home);
    let agent = scaffold_agents
        .first()
        .cloned()
        .unwrap_or_else(|| "claude".into());
    let defaults = Resolved {
        agent,
        model: None,
        effort: None,
        session_options: Default::default(),
        permission: PermissionChoice::ApproveAll,
        max_iters: None,
        build_judge: true,
        recovery: true,
        sandbox_enabled: opts.sandbox.or(sandbox_file.enabled).unwrap_or(false),
        sandbox_backend: opts.backend.or(sandbox_file.backend).unwrap_or_default(),
        sandbox_image: opts.image.or(sandbox_file.image).unwrap_or_default(),
        role_overrides_enabled: false,
        roles: Default::default(),
        swarm_enabled: false,
        swarm_max_workers: yokai::config::DEFAULT_MAX_WORKERS,
        scaffold_agents,
    };

    let interactive =
        !opts.yes && std::io::stdin().is_terminal() && std::io::stdout().is_terminal();

    let resolved = if interactive {
        match crate::wizard::run_setup(&defaults, &opts.repo).await? {
            Some(r) => r,
            None => {
                println!("\n… setup cancelled — nothing written.");
                return Ok(());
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

    std::fs::create_dir_all(&project_home)
        .with_context(|| format!("creating {}", project_home.display()))?;
    let wrote = Wrote {
        sensors_readme: write_sensors_scaffold(&project_home)?,
        dockerfile: write_sandbox_dockerfile_if_absent(&project_home, &resolved, &opts.repo)?,
        gitignore: ensure_gitignore(&opts.repo)?,
    };
    let sandbox_path = sandbox_config_path(&project_home);
    std::fs::write(&sandbox_path, render_sandbox_yml(&resolved))
        .with_context(|| format!("writing {}", sandbox_path.display()))?;

    report(&project_home, &resolved, &wrote, &opts.repo);
    if !crate::init::is_git_repo(&opts.repo).await {
        println!(
            "  note: not inside a git repo — `.koi/` is committed durable memory; `git init` first"
        );
    }
    Ok(())
}

/// Ensure `.koi/sensors/` exists and carries the README pointer. Never touches
/// an existing README and never writes a `*.sh`. Returns whether the README was written.
fn write_sensors_scaffold(project_home: &Path) -> Result<bool> {
    let sensors_dir = project_home.join(SENSORS_DIR_NAME);
    std::fs::create_dir_all(&sensors_dir)
        .with_context(|| format!("creating {}", sensors_dir.display()))?;
    let readme = sensors_dir.join("README.md");
    if readme.exists() {
        return Ok(false);
    }
    std::fs::write(&readme, SENSORS_README)
        .with_context(|| format!("writing {}", readme.display()))?;
    Ok(true)
}

pub(crate) fn validate_sandbox(r: &Resolved) -> Result<()> {
    if r.sandbox_enabled && r.sandbox_image.trim().is_empty() {
        bail!(
            "sandbox enabled requires an OCI `image` in .koi/sandbox.yml \
             (repo-owned template — ADR-0027)"
        );
    }
    Ok(())
}

// ── helpers shared with the ratatui wizard ────────────────────────────────────

/// One-liner to build `.koi/Dockerfile.sandbox` for the chosen backend.
pub(crate) fn sandbox_build_command(backend: SandboxBackend, tag: &str) -> String {
    match backend {
        SandboxBackend::Apple => format!(
            "container build -f .koi/{SANDBOX_DOCKERFILE_NAME} -t {tag} .  (Apple — no Docker Desktop)"
        ),
        SandboxBackend::Docker => format!(
            "docker build -f .koi/{SANDBOX_DOCKERFILE_NAME} -t {tag} .  (needs Docker daemon)"
        ),
    }
}

/// Local image tag suggestion: `koi-<repo-basename>-sandbox`.
pub(crate) fn suggested_sandbox_image_tag(repo: &Path) -> String {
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
    format!("koi-{sanitized}-sandbox")
}

/// Stock bases that do not include a coding agent CLI (ADR-0028 footgun list).
pub(crate) fn is_agentless_stock_image(image: &str) -> bool {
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

// ── writing the files ─────────────────────────────────────────────────────────

pub(crate) fn render_sandbox_yml(r: &Resolved) -> String {
    if !r.sandbox_enabled {
        return "# .koi/sandbox.yml — durable sandbox declaration (ADR-0027 / ADR-0028).
# Written by `koi setup`; read by `yokai` / `koi doctor`.
# When enabled, bare `yokai` launches into a Linux VM from the image built via
# .koi/Dockerfile.sandbox. Use `yokai --host` to force the local supervisor.

enabled: false
# backend: docker          # docker | apple
# name: yokai-myproj       # optional — default yokai-<repo-basename>
# image: koi-myproj-sandbox  # required when enabled — build .koi/Dockerfile.sandbox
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
        "# .koi/sandbox.yml — durable sandbox declaration (ADR-0027 / ADR-0028).
# Written by `koi setup`; read by `yokai` / `koi doctor`.
# Build the image from .koi/Dockerfile.sandbox, then set `image:` to that tag.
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

/// The marker line we grep for to keep [`ensure_gitignore`] idempotent across
/// reconfigure runs. Must stay byte-identical across releases — repos initialized
/// by older versions rely on it to avoid duplicate blocks.
const GITIGNORE_MARKER: &str = "# --- junji: coding-agent & tool droppings ---";

/// The repo-root `.gitignore` block the koi CLI manages: external coding-agent /
/// tool droppings that would otherwise dirty the working tree and trip junji's
/// post-phase clean-tree check (the `.cursor/` in the motivating halt). The
/// driver's own `.koi/*.jsonl` audit logs are deliberately NOT listed — the
/// supervisor's dirty-check excludes them, and they must stay *tracked* so
/// `consolidate`'s `git rm -r .koi/run/` removes them; durable project-home files stay.
const GITIGNORE_BLOCK: &str = "# --- junji: coding-agent & tool droppings ---
# Managed by the koi CLI (`koi setup`; `init` ensures it too). These dirty the
# tree but are never part of a phase's deliverable; leaving them tripped junji's
# post-phase clean-tree check. Edit freely.
.cursor/
.DS_Store
";

/// Ensure the repo-root `.gitignore` carries our managed block. Non-destructive
/// (an existing `.gitignore` keeps its entries; we append) and idempotent (the
/// marker makes a re-run a no-op). Returns whether it wrote.
pub(crate) fn ensure_gitignore(repo: &Path) -> Result<bool> {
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

/// Write `.koi/Dockerfile.sandbox` once when sandbox is enabled (ADR-0028).
/// Never overwrites a hand-maintained file. Returns whether it wrote.
pub(crate) fn write_sandbox_dockerfile_if_absent(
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

/// Agent-aware Dockerfile body for the project home (ADR-0028 / ADR-0038).
fn render_sandbox_dockerfile(r: &Resolved, image_tag: &str) -> String {
    let from = match r.sandbox_backend {
        SandboxBackend::Docker => "docker/sandbox-templates:shell-docker",
        SandboxBackend::Apple => "node:22-bookworm",
    };
    let agents = if r.scaffold_agents.is_empty() {
        vec![r.agent.clone()]
    } else {
        r.scaffold_agents.clone()
    };
    let agent_install = agents
        .iter()
        .map(|a| agent_install_block(a))
        .collect::<Vec<_>>()
        .join("\n");
    let agents_label = agents.join("+");
    let user_footer = match r.sandbox_backend {
        SandboxBackend::Docker => "USER agent\nWORKDIR /home/agent\n",
        SandboxBackend::Apple => "WORKDIR /workspace\n",
    };

    format!(
        "# .koi/Dockerfile.sandbox — build the sandbox OCI image (ADR-0028).\n\
# Scaffolded by `koi setup` for agent(s) `{agents}` / backend `{backend}`.\n\
# Edit freely; setup will not overwrite this file.\n\
#\n\
#   {build_cmd}\n\
#   # then ensure .koi/sandbox.yml has: image: {tag}\n\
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
        agents = agents_label,
        backend = r.sandbox_backend.as_str(),
        tag = image_tag,
        build_cmd = sandbox_build_command(r.sandbox_backend, image_tag),
        from = from,
        agent_install = agent_install,
        user_footer = user_footer,
    )
}

fn agent_install_block(agent: &str) -> String {
    match agent {
        "opencode" => "# OpenCode CLI (tori drives `opencode acp`)\n\
RUN npm install -g opencode-ai@latest \\\n\
 && command -v opencode\n"
            .to_string(),
        "claude" => "# Claude ACP uses Node/npx; ensure node+npm+npx exist.\n\
# Optional: RUN npm install -g @anthropic-ai/claude-code\n\
RUN command -v node && command -v npm && command -v npx\n"
            .to_string(),
        "codex" => "# Codex ACP (tori drives `codex-acp` / npx @agentclientprotocol/codex-acp)\n\
RUN npm install -g @agentclientprotocol/codex-acp \\\n\
 && command -v codex-acp\n"
            .to_string(),
        "cursor" => "# Cursor Agent must be `cursor-agent` on PATH.\n\
# Bake your vendor binary here, or use optional .koi/sandbox-setup.sh.\n\
RUN echo \"Install cursor-agent into this image before yokai preflight\" >&2 && false\n"
            .to_string(),
        other => {
            format!("# Unknown agent `{other}` — install its CLI so preflight finds it on PATH.\n")
        }
    }
}

fn report(project_home: &Path, r: &Resolved, wrote: &Wrote, repo: &Path) {
    let sensors_dir = project_home.join(SENSORS_DIR_NAME);
    println!("✓ project home {} ready", project_home.display());
    println!("  wrote {}", sandbox_config_path(project_home).display());
    if wrote.sensors_readme {
        println!("  wrote {}", sensors_dir.join("README.md").display());
    }
    if r.sandbox_enabled {
        let df = project_home.join(SANDBOX_DOCKERFILE_NAME);
        let tag = if r.sandbox_image.trim().is_empty() {
            suggested_sandbox_image_tag(repo)
        } else {
            r.sandbox_image.clone()
        };
        if wrote.dockerfile {
            println!("  wrote {}", df.display());
        } else if df.is_file() {
            println!("  kept  {} (already present)", df.display());
        }
        println!(
            "  build: {}",
            sandbox_build_command(r.sandbox_backend, &tag)
        );
        println!("  note: after rebuilding the image, recreate the named sandbox before yokai");
        println!(
            "  note: optional {} runs once per sandbox creation (escape hatch — not scaffolded)",
            project_home.join(SETUP_SCRIPT_NAME).display()
        );
    }
    if wrote.gitignore {
        println!(
            "  wrote {} (ignore coding-agent / tool droppings)",
            repo.join(".gitignore").display()
        );
    }

    let sensors = yokai::sensors::discover(&sensors_dir).unwrap_or_default();
    if sensors.is_empty() {
        println!(
            "⚠ sensors: 0 — the gate fails closed; every phase halts red until you wire your bar"
        );
        println!(
            "  add atomic *.sh (exit 0 ⇒ pass) under {} — see its README, the yokai skill, or /junji plan",
            sensors_dir.display()
        );
    } else {
        let names: Vec<&str> = sensors.iter().map(|s| s.name.as_str()).collect();
        println!("  sensors: {} ({})", sensors.len(), names.join(", "));
    }

    if !config::project_config_path(&project_home.join("run")).is_file() {
        println!("  next: koi init (per-effort run prefs), then open the repo and /junji begin");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("koi-setup-{}-{tag}", std::process::id()))
    }

    /// Fresh temp repo + its `.koi` home. Caller removes the repo at the end.
    fn repo_layout(tag: &str) -> (PathBuf, PathBuf) {
        let repo = scratch(tag);
        let _ = std::fs::remove_dir_all(&repo);
        std::fs::create_dir_all(&repo).unwrap();
        let home = repo.join(".koi");
        (repo, home)
    }

    fn opts(project_home: PathBuf, repo: PathBuf) -> SetupOptions {
        SetupOptions {
            project_home,
            repo,
            yes: true, // non-interactive: no prompts in tests
            sandbox: None,
            backend: None,
            image: None,
            agents: Vec::new(),
        }
    }

    fn resolved(enabled: bool, backend: SandboxBackend, image: &str, agent: &str) -> Resolved {
        Resolved {
            agent: agent.into(),
            model: None,
            effort: None,
            session_options: Default::default(),
            permission: PermissionChoice::ApproveAll,
            max_iters: None,
            build_judge: true,
            recovery: true,
            sandbox_enabled: enabled,
            sandbox_backend: backend,
            sandbox_image: image.into(),
            role_overrides_enabled: false,
            roles: Default::default(),
            swarm_enabled: false,
            swarm_max_workers: yokai::config::DEFAULT_MAX_WORKERS,
            scaffold_agents: vec![agent.into()],
        }
    }

    #[test]
    fn render_sandbox_enabled_apple_includes_image_and_hints() {
        let yml = render_sandbox_yml(&resolved(
            true,
            SandboxBackend::Apple,
            "ubuntu:24.04",
            "claude",
        ));
        assert!(yml.contains("enabled: true"), "{yml}");
        assert!(yml.contains("backend: apple"), "{yml}");
        assert!(yml.contains("image: ubuntu:24.04"), "{yml}");
        assert!(yml.contains("# memory: 8g"), "{yml}");
        assert!(yml.contains("# cpus: 4"), "{yml}");
    }

    #[test]
    fn render_sandbox_enabled_docker_includes_image() {
        let yml = render_sandbox_yml(&resolved(
            true,
            SandboxBackend::Docker,
            "node:22-bookworm",
            "claude",
        ));
        assert!(yml.contains("backend: docker"), "{yml}");
        assert!(yml.contains("image: node:22-bookworm"), "{yml}");
    }

    #[test]
    fn render_sandbox_disabled_stub() {
        let yml = render_sandbox_yml(&resolved(false, SandboxBackend::Docker, "", "claude"));
        assert!(yml.contains("enabled: false"), "{yml}");
        assert!(yml.contains("# image: koi-myproj-sandbox"), "{yml}");
        assert!(yml.contains("Dockerfile.sandbox"), "{yml}");
        assert!(yml.contains("koi setup"), "{yml}");
    }

    #[test]
    fn render_sandbox_dockerfile_union_bakes_multiple_agents() {
        let mut r = resolved(true, SandboxBackend::Docker, "koi-union-sandbox", "claude");
        r.scaffold_agents = vec!["claude".into(), "opencode".into()];
        let df = render_sandbox_dockerfile(&r, "koi-union-sandbox");
        assert!(df.contains("agent(s) `claude+opencode`"), "{df}");
        assert!(
            df.contains("command -v node && command -v npm && command -v npx"),
            "{df}"
        );
        assert!(df.contains("opencode-ai@latest"), "{df}");
    }

    #[test]
    fn render_sandbox_dockerfile_opencode_apple_installs_cli() {
        let r = resolved(
            true,
            SandboxBackend::Apple,
            "koi-landing-sandbox",
            "opencode",
        );
        let df = render_sandbox_dockerfile(&r, "koi-landing-sandbox");
        assert!(df.contains("FROM node:22-bookworm"), "{df}");
        assert!(df.contains("opencode-ai@latest"), "{df}");
        assert!(df.contains("koi-landing-sandbox"), "{df}");
    }

    #[test]
    fn render_sandbox_dockerfile_codex_bakes_adapter() {
        let r = resolved(true, SandboxBackend::Apple, "koi-codex-sandbox", "codex");
        let df = render_sandbox_dockerfile(&r, "koi-codex-sandbox");
        assert!(df.contains("@agentclientprotocol/codex-acp"), "{df}");
        assert!(df.contains("command -v codex-acp"), "{df}");
    }

    #[test]
    fn write_dockerfile_once_and_never_overwrite() {
        let (repo, home) = repo_layout("df-once");
        std::fs::create_dir_all(&home).unwrap();
        let r = resolved(
            true,
            SandboxBackend::Apple,
            "koi-df-once-sandbox",
            "opencode",
        );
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
            "koi-my-proj-sandbox"
        );
    }

    #[test]
    fn agentless_stock_images_detected() {
        assert!(is_agentless_stock_image("node:22-bookworm"));
        assert!(is_agentless_stock_image("ubuntu:24.04"));
        assert!(!is_agentless_stock_image("koi-landing-sandbox"));
    }

    #[tokio::test]
    async fn setup_fresh_repo_scaffolds_home() {
        let (repo, home) = repo_layout("fresh");

        super::run(opts(home.clone(), repo.clone())).await.unwrap();

        // Sandbox declaration defaults off.
        let sandbox = std::fs::read_to_string(home.join("sandbox.yml")).unwrap();
        assert!(sandbox.contains("enabled: false"), "{sandbox}");
        // Sensors folder + README pointer, but nothing executable.
        assert_eq!(
            std::fs::read_to_string(home.join("sensors/README.md")).unwrap(),
            SENSORS_README
        );
        // Gitignore block ensured; no Dockerfile when sandbox is off.
        let gi = std::fs::read_to_string(repo.join(".gitignore")).unwrap();
        assert!(gi.contains(".cursor/"), "{gi}");
        assert!(!home.join(SANDBOX_DOCKERFILE_NAME).exists());
        // Setup never touches the volatile working folder.
        assert!(!home.join("run").exists());

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn setup_readme_is_not_a_sensor() {
        let (repo, home) = repo_layout("readme-not-sensor");

        super::run(opts(home.clone(), repo.clone())).await.unwrap();

        let sensors_dir = home.join(SENSORS_DIR_NAME);
        assert!(!yokai::sensors::has_sensors(&sensors_dir));
        assert!(yokai::sensors::discover(&sensors_dir).unwrap().is_empty());

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn setup_readme_write_if_absent_preserves_hand_edits() {
        let (repo, home) = repo_layout("readme-keep");
        std::fs::create_dir_all(home.join(SENSORS_DIR_NAME)).unwrap();
        std::fs::write(home.join("sensors/README.md"), "# our bar\n").unwrap();

        super::run(opts(home.clone(), repo.clone())).await.unwrap();

        assert_eq!(
            std::fs::read_to_string(home.join("sensors/README.md")).unwrap(),
            "# our bar\n"
        );

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn setup_reconfigure_keeps_existing_sandbox_values() {
        let (repo, home) = repo_layout("reconf");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(
            home.join("sandbox.yml"),
            "enabled: true\nbackend: apple\nimage: my-image\n",
        )
        .unwrap();

        super::run(opts(home.clone(), repo.clone())).await.unwrap();

        let sandbox = std::fs::read_to_string(home.join("sandbox.yml")).unwrap();
        assert!(sandbox.contains("enabled: true"), "{sandbox}");
        assert!(sandbox.contains("backend: apple"), "{sandbox}");
        assert!(sandbox.contains("image: my-image"), "{sandbox}");

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn setup_flags_enable_sandbox_and_scaffold_dockerfile() {
        let (repo, home) = repo_layout("flags");

        let mut o = opts(home.clone(), repo.clone());
        o.sandbox = Some(true);
        o.backend = Some(SandboxBackend::Apple);
        o.agents = vec!["opencode".into()];
        super::run(o).await.unwrap();

        // Image unset ⇒ suggested local tag; Dockerfile scaffolded agent-aware.
        let sandbox = std::fs::read_to_string(home.join("sandbox.yml")).unwrap();
        assert!(sandbox.contains("image: koi-"), "{sandbox}");
        assert!(sandbox.contains("-sandbox"), "{sandbox}");
        let df = std::fs::read_to_string(home.join(SANDBOX_DOCKERFILE_NAME)).unwrap();
        assert!(df.contains("opencode-ai@latest"), "{df}");
        assert!(df.contains("FROM node:22-bookworm"), "{df}");

        // Even a sandbox-on run writes no executable sensor.
        assert!(!yokai::sensors::has_sensors(&home.join(SENSORS_DIR_NAME)));

        let _ = std::fs::remove_dir_all(&repo);
    }

    #[tokio::test]
    async fn setup_gitignore_preserves_existing_and_is_idempotent() {
        let (repo, home) = repo_layout("gi-idem");
        std::fs::write(repo.join(".gitignore"), "target/\n").unwrap();

        // Two runs (setup, then a reconfigure) must not duplicate the block.
        super::run(opts(home.clone(), repo.clone())).await.unwrap();
        super::run(opts(home.clone(), repo.clone())).await.unwrap();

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
