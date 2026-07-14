//! Sandbox launcher (ADR-0020 / ADR-0021 / ADR-0024 / ADR-0026) — host thin path that ensures a
//! named Linux VM and execs the inner supervisor. Dispatches on
//! [`crate::config::SandboxBackend`]: Docker Sandboxes (`sbx`) or Apple Container
//! (`container`).

use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::{parse_memory_bytes, RunConfig, SandboxBackend};
use crate::toolchain::{
    self, ToolPin, IN_VM_KIT_STAMP_DIR, IN_VM_MUGEN_DIR, IN_VM_SETUP_MARKER,
    IN_VM_TOOLCHAINS_MARKER, SETUP_SCRIPT_NAME,
};

/// Env var set on sandbox exec so the inner `yokai` does not re-enter the launcher.
pub const INNER_ENV: &str = "YOKAI_SANDBOX_INNER";

/// In-VM install dir for copied Linux binaries (Docker Sandboxes `agent` user layout).
pub const IN_VM_BIN_DIR: &str = "/home/agent/.local/bin";

/// In-VM install dir for Apple Container (root-oriented distro images).
pub const APPLE_IN_VM_BIN_DIR: &str = "/usr/local/bin";

/// Marker / state dir inside an Apple Container sandbox.
pub const APPLE_IN_VM_MUGEN_DIR: &str = "/var/lib/mugen";
pub const APPLE_IN_VM_SETUP_MARKER: &str = "/var/lib/mugen/sandbox-setup.done";
pub const APPLE_IN_VM_BASE_TOOLS_MARKER: &str = "/var/lib/mugen/base-tools.done";

fn apple_agent_marker(agent: &str) -> String {
    format!("{APPLE_IN_VM_MUGEN_DIR}/agent-{agent}.done")
}

/// Whether the host process should sandbox-exec instead of running the supervisor locally.
pub fn should_launch_sandbox(enabled: bool, force_host: bool, inner: bool) -> bool {
    enabled && !force_host && !inner
}

/// True when this process is already the in-sandbox supervisor.
pub fn is_inner() -> bool {
    match std::env::var(INNER_ENV) {
        Ok(v) => v == "1" || v.eq_ignore_ascii_case("true"),
        Err(_) => false,
    }
}

/// Default sandbox name: `yokai-<repo-basename>`, sanitized for backend `--name`.
pub fn default_sandbox_name(repo: &Path) -> String {
    let base = repo
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("project");
    let sanitized: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' || c == '+' {
                c
            } else {
                '-'
            }
        })
        .collect();
    format!("yokai-{sanitized}")
}

pub fn resolved_sandbox_name(cfg: &RunConfig) -> String {
    cfg.sandbox
        .name
        .clone()
        .unwrap_or_else(|| default_sandbox_name(&cfg.repo))
}

/// Kit directory name for an agent: `yokai-claude`, `yokai-cursor`, `yokai-opencode`.
pub fn kit_name_for_agent(agent: &str) -> String {
    format!("yokai-{agent}")
}

/// Root that holds installed kits (`…/kits/yokai-<agent>/spec.yaml`).
pub fn kit_root() -> PathBuf {
    if let Ok(p) = std::env::var("YOKAI_KIT_ROOT") {
        return PathBuf::from(p);
    }
    dirs_data_mugen().join("kits")
}

fn dirs_data_mugen() -> PathBuf {
    if let Ok(p) = std::env::var("MUGEN_DATA_DIR") {
        return PathBuf::from(p);
    }
    home_dir()
        .map(|h| h.join(".local/share/mugen"))
        .unwrap_or_else(|| PathBuf::from(".local/share/mugen"))
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// Host-side Linux binary directory (`yokai-linux-<arch>`, `mugen-linux-<arch>`).
pub fn linux_bin_dir() -> PathBuf {
    dirs_data_mugen().join("bin")
}

/// Host architecture label used in artifact filenames (matches `uname -m` linux names).
pub fn host_linux_arch() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "aarch64",
        "x86_64" => "x86_64",
        other => other,
    }
}

pub fn linux_artifact_path(tool: &str) -> PathBuf {
    linux_bin_dir().join(format!("{tool}-linux-{}", host_linux_arch()))
}

pub fn kit_dir_for_agent(agent: &str) -> PathBuf {
    kit_root().join(kit_name_for_agent(agent))
}

/// Resolve a kit directory by share name (`yokai-claude`, `yokai-toolchain-rust`, …).
pub fn resolve_kit_named(kit_name: &str) -> Result<PathBuf> {
    let installed = kit_root().join(kit_name);
    if installed.join("spec.yaml").is_file() {
        return Ok(installed);
    }
    if let Some(found) = find_repo_kit_named(kit_name) {
        return Ok(found);
    }
    bail!(
        "sandbox kit not found `{kit_name}` — expected {}/spec.yaml \
         (run ./install.sh to install kits to ~/.local/share/mugen/kits/)",
        installed.display()
    )
}

/// Resolve a kit directory: installed share path, else repo-relative for local dev.
pub fn resolve_kit_dir(agent: &str) -> Result<PathBuf> {
    resolve_kit_named(&kit_name_for_agent(agent))
}

fn find_repo_kit_named(kit_name: &str) -> Option<PathBuf> {
    let rel = PathBuf::from("crates/yokai/sandbox/kits").join(kit_name);
    let mut dir = std::env::current_dir().ok()?;
    for _ in 0..8 {
        let candidate = dir.join(&rel);
        if candidate.join("spec.yaml").is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            break;
        }
    }
    None
}

/// Walk up from cwd (and optionally from this binary's ancestors) for the mugen workspace root.
fn find_mugen_workspace() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    for _ in 0..10 {
        if dir.join("Cargo.toml").is_file() && dir.join("crates/yokai").is_dir() {
            return Some(dir);
        }
        if !dir.pop() {
            break;
        }
    }
    None
}

fn build_linux_artifacts_script(workspace: &Path) -> PathBuf {
    workspace.join("scripts/build-linux-artifacts.sh")
}

/// Build Linux ELFs via `scripts/build-linux-artifacts.sh` (Docker / sbx / container).
fn ensure_host_linux_artifacts() -> Result<()> {
    let yokai_src = linux_artifact_path("yokai");
    if yokai_src.is_file() {
        return Ok(());
    }
    let workspace = find_mugen_workspace().ok_or_else(|| {
        anyhow::anyhow!(
            "Linux yokai missing at {} and no mugen checkout found to build from — \
             run ./install.sh from a mugen clone (uses Docker, sbx, or Apple container on macOS), \
             or set cwd to the repo",
            yokai_src.display()
        )
    })?;
    let script = build_linux_artifacts_script(&workspace);
    if !script.is_file() {
        bail!(
            "Linux yokai missing and {} not found — update your mugen checkout",
            script.display()
        );
    }
    eprintln!(
        "yokai: building Linux sandbox artifacts via {} …",
        script.display()
    );
    let status = Command::new("bash")
        .arg(&script)
        .arg(&workspace)
        .status()
        .with_context(|| format!("running {}", script.display()))?;
    if !status.success() {
        bail!(
            "failed to build Linux artifacts — is Docker, sbx, or `container` available? \
             Retry: bash {} {}",
            script.display(),
            workspace.display()
        );
    }
    if !yokai_src.is_file() {
        bail!(
            "build finished but {} is still missing",
            yokai_src.display()
        );
    }
    Ok(())
}

/// Ensure sandbox exists for the configured backend, then exec inner yokai.
pub fn launch(cfg: &RunConfig, argv: &[String]) -> Result<()> {
    cfg.sandbox.validate()?;
    match cfg.sandbox.backend {
        SandboxBackend::Docker => launch_docker(cfg, argv),
        SandboxBackend::Apple => launch_apple(cfg, argv),
    }
}

// ── Docker Sandboxes (`sbx`) ─────────────────────────────────────────────────

fn launch_docker(cfg: &RunConfig, argv: &[String]) -> Result<()> {
    which_sbx()?;
    let name = resolved_sandbox_name(cfg);
    let agent_kit = resolve_kit_dir(&cfg.agent)?;
    let toolchain_kits = resolve_toolchain_kits(&cfg.sandbox.tools)?;
    let repo = cfg
        .repo
        .canonicalize()
        .with_context(|| format!("canonicalizing repo {}", cfg.repo.display()))?;

    if !docker_sandbox_exists(&name)? {
        create_docker_sandbox(&name, &agent_kit, &cfg.agent, &toolchain_kits, &repo)?;
    }

    ensure_linux_binaries_docker(&name)?;
    ensure_toolchains(&name, &cfg.sandbox.tools)?;
    ensure_setup_script_docker(&name, &cfg.working_folder)?;

    let status = exec_inner_docker(&name, &repo, argv)?;
    if status.success() {
        Ok(())
    } else {
        let code = status.code().unwrap_or(1);
        bail!("sandbox yokai exited with status {code}");
    }
}

fn ensure_linux_binaries_docker(sandbox: &str) -> Result<()> {
    ensure_host_linux_artifacts()?;
    let yokai_src = linux_artifact_path("yokai");
    let mugen_src = linux_artifact_path("mugen");
    let mkdir = Command::new("sbx")
        .args(["exec", sandbox, "--", "mkdir", "-p", IN_VM_BIN_DIR])
        .status()
        .context("sbx exec mkdir")?;
    if !mkdir.success() {
        bail!("could not create {IN_VM_BIN_DIR} inside sandbox `{sandbox}`");
    }

    cp_into_docker(sandbox, &yokai_src, &format!("{IN_VM_BIN_DIR}/yokai"))?;
    if mugen_src.is_file() {
        cp_into_docker(sandbox, &mugen_src, &format!("{IN_VM_BIN_DIR}/mugen"))?;
    }
    let chmod = Command::new("sbx")
        .args([
            "exec",
            sandbox,
            "--",
            "chmod",
            "+x",
            &format!("{IN_VM_BIN_DIR}/yokai"),
        ])
        .status()
        .context("chmod yokai in sandbox")?;
    if !chmod.success() {
        bail!("chmod +x failed for in-sandbox yokai");
    }
    if mugen_src.is_file() {
        let _ = Command::new("sbx")
            .args([
                "exec",
                sandbox,
                "--",
                "chmod",
                "+x",
                &format!("{IN_VM_BIN_DIR}/mugen"),
            ])
            .status();
    }
    Ok(())
}

fn resolve_toolchain_kits(tools: &[ToolPin]) -> Result<Vec<(ToolPin, PathBuf)>> {
    let mut out = Vec::with_capacity(tools.len());
    for pin in tools {
        let path = resolve_kit_named(&pin.kit_name())?;
        out.push((pin.clone(), path));
    }
    Ok(out)
}

fn which_sbx() -> Result<()> {
    match Command::new("sbx").arg("version").output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(_) | Err(_) => bail!(
            "`sbx` not found or not working — install Docker Sandboxes \
             (https://docs.docker.com/ai/sandboxes/) and run `sbx login`. \
             Or pass `--host` to run yokai on this machine."
        ),
    }
}

fn docker_sandbox_exists(name: &str) -> Result<bool> {
    let out = Command::new("sbx")
        .args(["ls"])
        .output()
        .context("running `sbx ls`")?;
    if !out.status.success() {
        bail!("`sbx ls` failed");
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .lines()
        .skip(1)
        .any(|line| line.split_whitespace().next().is_some_and(|n| n == name)))
}

/// Whether the named sandbox appears for the given backend (doctor probes).
pub fn sandbox_is_present(backend: SandboxBackend, name: &str) -> Result<bool> {
    match backend {
        SandboxBackend::Docker => docker_sandbox_exists(name),
        SandboxBackend::Apple => apple_container_exists(name),
    }
}

/// Run a bash -lc script inside the sandbox; returns stdout on success.
pub fn exec_bash_capture(backend: SandboxBackend, sandbox: &str, script: &str) -> Result<String> {
    let out = match backend {
        SandboxBackend::Docker => sbx_exec_bash(sandbox, script)?,
        SandboxBackend::Apple => container_exec_bash(sandbox, script)?,
    };
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!("{stdout}{stderr}")
    }
}

fn create_docker_sandbox(
    name: &str,
    agent_kit: &Path,
    agent: &str,
    toolchain_kits: &[(ToolPin, PathBuf)],
    repo: &Path,
) -> Result<()> {
    let kit_name = kit_name_for_agent(agent);
    let mut cmd = Command::new("sbx");
    cmd.arg("create")
        .arg("--name")
        .arg(name)
        .arg("--kit")
        .arg(agent_kit);
    for (_, path) in toolchain_kits {
        cmd.arg("--kit").arg(path);
    }
    cmd.arg(&kit_name).arg(repo);
    let status = cmd.status().context("running `sbx create`")?;
    if !status.success() {
        bail!(
            "`sbx create` failed for sandbox `{name}` with agent kit {} — \
             check `sbx login` and that each kit's spec.yaml is valid",
            agent_kit.display()
        );
    }
    Ok(())
}

fn sbx_exec_bash(sandbox: &str, script: &str) -> Result<std::process::Output> {
    Command::new("sbx")
        .args(["exec", sandbox, "--", "bash", "-lc", script])
        .output()
        .context("sbx exec bash")
}

fn sbx_exec_bash_ok(sandbox: &str, script: &str) -> Result<()> {
    let out = sbx_exec_bash(sandbox, script)?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!(
            "sbx exec failed in `{sandbox}`: {}\n{stdout}{stderr}",
            out.status
        )
    }
}

fn read_applied_pins(sandbox: &str) -> Result<Vec<String>> {
    let out = sbx_exec_bash(
        sandbox,
        &format!(
            "mkdir -p {IN_VM_MUGEN_DIR} {IN_VM_KIT_STAMP_DIR}; \
             test -f {IN_VM_TOOLCHAINS_MARKER} && cat {IN_VM_TOOLCHAINS_MARKER} || true"
        ),
    )?;
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect())
}

fn kit_stamp_present(sandbox: &str, id: &str) -> Result<bool> {
    let stamp = toolchain::kit_stamp_path(id);
    let out = sbx_exec_bash(sandbox, &format!("test -f {stamp}"))?;
    Ok(out.status.success())
}

fn add_toolchain_kit(sandbox: &str, pin: &ToolPin) -> Result<()> {
    let kit = resolve_kit_named(&pin.kit_name())?;
    eprintln!(
        "yokai: adding toolchain kit {} to sandbox `{sandbox}` …",
        pin.kit_name()
    );
    let status = Command::new("sbx")
        .args(["kit", "add", sandbox])
        .arg(&kit)
        .status()
        .with_context(|| format!("sbx kit add {} {}", sandbox, kit.display()))?;
    if !status.success() {
        bail!(
            "`sbx kit add` failed for {} on `{sandbox}` — \
             recreate the sandbox or check the kit at {}",
            pin.kit_name(),
            kit.display()
        );
    }
    Ok(())
}

fn write_applied_pins(sandbox: &str, pins: &[ToolPin]) -> Result<()> {
    let mut lines = format!("mkdir -p {IN_VM_MUGEN_DIR}\n: > {IN_VM_TOOLCHAINS_MARKER}\n");
    for p in pins {
        lines.push_str(&format!(
            "printf '%s\\n' {q} >> {IN_VM_TOOLCHAINS_MARKER}\n",
            q = shell_escape(&p.as_spec())
        ));
    }
    sbx_exec_bash_ok(sandbox, &lines)
}

fn shell_escape(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\"'\"'"))
}

fn pin_applied(applied: &[String], pin: &ToolPin) -> bool {
    applied.iter().any(|a| a == &pin.as_spec())
}

/// Add missing toolchain kits and (re)apply version pins (ADR-0021).
fn ensure_toolchains(sandbox: &str, desired: &[ToolPin]) -> Result<()> {
    if desired.is_empty() {
        return Ok(());
    }
    let applied = read_applied_pins(sandbox)?;

    for pin in desired {
        if !kit_stamp_present(sandbox, &pin.id)? {
            add_toolchain_kit(sandbox, pin)?;
        }
        if pin_applied(&applied, pin) {
            continue;
        }
        eprintln!(
            "yokai: pinning toolchain {} in `{sandbox}` …",
            pin.as_spec()
        );
        let cmd = toolchain::pin_shell_command(pin)?;
        sbx_exec_bash_ok(sandbox, &cmd)?;
    }

    write_applied_pins(sandbox, desired)?;
    Ok(())
}

fn ensure_setup_script_docker(sandbox: &str, working_folder: &Path) -> Result<()> {
    let script = working_folder.join(SETUP_SCRIPT_NAME);
    if !script.is_file() {
        return Ok(());
    }
    let check = sbx_exec_bash(sandbox, &format!("test -f {IN_VM_SETUP_MARKER}"))?;
    if check.status.success() {
        return Ok(());
    }
    let abs = script
        .canonicalize()
        .with_context(|| format!("canonicalizing {}", script.display()))?;
    eprintln!(
        "yokai: running sandbox setup script {} once …",
        abs.display()
    );
    sbx_exec_bash_ok(
        sandbox,
        &format!(
            "set -euo pipefail; bash {}; mkdir -p {IN_VM_MUGEN_DIR}; date -u > {IN_VM_SETUP_MARKER}",
            shell_escape(&abs.display().to_string())
        ),
    )?;
    Ok(())
}

fn cp_into_docker(sandbox: &str, host: &Path, dest: &str) -> Result<()> {
    let dest_spec = format!("{sandbox}:{dest}");
    let status = Command::new("sbx")
        .arg("cp")
        .arg(host)
        .arg(&dest_spec)
        .status()
        .with_context(|| format!("sbx cp {} → {dest_spec}", host.display()))?;
    if !status.success() {
        bail!("`sbx cp` failed for {}", host.display());
    }
    Ok(())
}

fn exec_inner_docker(
    sandbox: &str,
    repo: &Path,
    argv: &[String],
) -> Result<std::process::ExitStatus> {
    let mut args: Vec<String> = Vec::new();
    args.push("exec".into());
    let tty = std::io::stdout().is_terminal();
    if tty {
        args.push("-it".into());
    }
    args.push("-e".into());
    args.push(format!("{INNER_ENV}=1"));
    args.push("-w".into());
    args.push(repo.display().to_string());
    args.push(sandbox.into());
    args.push("--".into());
    args.push("yokai".into());
    for a in argv.iter().skip(1) {
        args.push(a.clone());
    }

    Command::new("sbx")
        .args(&args)
        .status()
        .context("running `sbx exec`")
}

// ── Apple Container (`container`) ────────────────────────────────────────────

fn launch_apple(cfg: &RunConfig, argv: &[String]) -> Result<()> {
    which_container()?;
    ensure_container_system()?;
    let name = resolved_sandbox_name(cfg);
    let image = cfg.sandbox.resolved_image().to_string();
    let memory = cfg.sandbox.resolved_memory().to_string();
    let cpus = cfg.sandbox.resolved_cpus();
    let repo = cfg
        .repo
        .canonicalize()
        .with_context(|| format!("canonicalizing repo {}", cfg.repo.display()))?;

    ensure_apple_container(&name, &image, &repo, &memory, cpus)?;
    ensure_linux_binaries_apple(&name)?;
    ensure_base_tools_apple(&name)?;
    ensure_agent_apple(&name, &cfg.agent)?;
    ensure_setup_script_apple(&name, &cfg.working_folder)?;

    let status = exec_inner_apple(&name, &repo, argv)?;
    if status.success() {
        Ok(())
    } else {
        let code = status.code().unwrap_or(1);
        bail!("sandbox yokai exited with status {code}");
    }
}

fn which_container() -> Result<()> {
    match Command::new("container")
        .args(["system", "version"])
        .output()
    {
        Ok(o) if o.status.success() => Ok(()),
        Ok(_) | Err(_) => bail!(
            "`container` not found or not working — install Apple Container \
             (https://github.com/apple/container) on macOS 26 + Apple silicon, \
             then run `container system start`. Or pass `--host` / use backend: docker."
        ),
    }
}

/// Ensure the Apple Container system service is up (idempotent).
pub fn ensure_container_system() -> Result<()> {
    let status = Command::new("container")
        .args(["system", "status"])
        .output()
        .context("running `container system status`")?;
    if status.status.success() {
        return Ok(());
    }
    eprintln!("yokai: starting Apple Container system service …");
    let start = Command::new("container")
        .args(["system", "start"])
        .status()
        .context("running `container system start`")?;
    if !start.success() {
        bail!(
            "`container system start` failed — install Apple Container and start the service \
             (https://github.com/apple/container)"
        );
    }
    Ok(())
}

fn apple_container_exists(name: &str) -> Result<bool> {
    let out = Command::new("container")
        .args(["ls", "-a", "-q"])
        .output()
        .context("running `container ls -a`")?;
    if !out.status.success() {
        // Fallback: table format may still list names.
        let out = Command::new("container")
            .args(["ls", "-a"])
            .output()
            .context("running `container ls -a`")?;
        if !out.status.success() {
            bail!("`container ls` failed");
        }
        let text = String::from_utf8_lossy(&out.stdout);
        return Ok(text.lines().any(|line| {
            line.split_whitespace()
                .any(|tok| tok == name || tok.ends_with(&format!("/{name}")))
        }));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().any(|line| {
        let id = line.trim();
        id == name || id.ends_with(&format!("/{name}"))
    }))
}

fn apple_container_running(name: &str) -> Result<bool> {
    let out = Command::new("container")
        .args(["ls", "-q"])
        .output()
        .context("running `container ls`")?;
    if !out.status.success() {
        return Ok(false);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(text.lines().any(|line| {
        let id = line.trim();
        id == name || id.ends_with(&format!("/{name}"))
    }))
}

fn ensure_apple_container(
    name: &str,
    image: &str,
    repo: &Path,
    memory: &str,
    cpus: u32,
) -> Result<()> {
    if apple_container_exists(name)? {
        if !apple_container_running(name)? {
            eprintln!("yokai: starting Apple Container `{name}` …");
            let status = Command::new("container")
                .args(["start", name])
                .status()
                .context("running `container start`")?;
            if !status.success() {
                bail!("`container start {name}` failed");
            }
        }
        warn_if_apple_undersized(name, memory, cpus);
        return Ok(());
    }

    let mount = format!("{}:{}", repo.display(), repo.display());
    let args = apple_run_args(name, image, &mount, memory, cpus);
    eprintln!(
        "yokai: creating Apple Container `{name}` from {image} \
         (--memory {memory} --cpus {cpus}, mount {mount}) …"
    );
    let status = Command::new("container")
        .args(&args)
        .status()
        .context("running `container run`")?;
    if !status.success() {
        bail!(
            "`container run` failed for `{name}` with image `{image}` — \
             check `container system start` and that the image can be pulled"
        );
    }
    Ok(())
}

/// Build `container run …` argv for a new Apple sandbox (pure; unit-tested).
pub(crate) fn apple_run_args(
    name: &str,
    image: &str,
    mount: &str,
    memory: &str,
    cpus: u32,
) -> Vec<String> {
    vec![
        "run".into(),
        "-d".into(),
        "--name".into(),
        name.into(),
        "--memory".into(),
        memory.into(),
        "--cpus".into(),
        cpus.to_string(),
        "-v".into(),
        mount.into(),
        image.into(),
        "sleep".into(),
        "infinity".into(),
    ]
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppleLsEntry {
    #[serde(default)]
    configuration: Option<AppleLsConfiguration>,
    /// Some CLI versions put limits on the root object.
    #[serde(default)]
    memory_in_bytes: Option<u64>,
    #[serde(default)]
    memory_limit_bytes: Option<u64>,
    #[serde(default)]
    cpus: Option<u32>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppleLsConfiguration {
    #[serde(default)]
    memory_in_bytes: Option<u64>,
    #[serde(default)]
    memory_limit_bytes: Option<u64>,
    #[serde(default)]
    cpus: Option<u32>,
    #[serde(default)]
    resources: Option<AppleLsResources>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct AppleLsResources {
    #[serde(default)]
    memory_in_bytes: Option<u64>,
    #[serde(default)]
    memory_limit_bytes: Option<u64>,
    #[serde(default)]
    cpus: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AppleVmLimits {
    memory_bytes: Option<u64>,
    cpus: Option<u32>,
}

fn apple_limits_from_ls_entry(entry: &AppleLsEntry) -> AppleVmLimits {
    let cfg = entry.configuration.as_ref();
    let res = cfg.and_then(|c| c.resources.as_ref());
    let memory_bytes = entry
        .memory_limit_bytes
        .or(entry.memory_in_bytes)
        .or_else(|| cfg.and_then(|c| c.memory_limit_bytes.or(c.memory_in_bytes)))
        .or_else(|| res.and_then(|r| r.memory_limit_bytes.or(r.memory_in_bytes)));
    let cpus = entry
        .cpus
        .or_else(|| cfg.and_then(|c| c.cpus))
        .or_else(|| res.and_then(|r| r.cpus));
    AppleVmLimits { memory_bytes, cpus }
}

/// Whether an existing Apple sandbox is below the configured target (ADR-0026).
pub(crate) fn apple_vm_undersized(
    limits: AppleVmLimits,
    want_memory: &str,
    want_cpus: u32,
) -> Result<bool> {
    let want_mem = parse_memory_bytes(want_memory)?;
    // Allow 1 MiB slack for rounding in inspect output.
    let mem_low = limits
        .memory_bytes
        .is_some_and(|have| have + 1024 * 1024 < want_mem);
    let cpu_low = limits.cpus.is_some_and(|have| have < want_cpus);
    Ok(mem_low || cpu_low)
}

fn warn_if_apple_undersized(name: &str, want_memory: &str, want_cpus: u32) {
    let Ok(Some(limits)) = apple_container_limits(name) else {
        return;
    };
    if !apple_vm_undersized(limits, want_memory, want_cpus).unwrap_or(false) {
        return;
    }
    let have_mem = limits
        .memory_bytes
        .map(|b| format!("{:.1} GiB", b as f64 / (1024.0 * 1024.0 * 1024.0)))
        .unwrap_or_else(|| "?".into());
    let have_cpus = limits
        .cpus
        .map(|c| c.to_string())
        .unwrap_or_else(|| "?".into());
    eprintln!(
        "yokai: warning: Apple Container `{name}` is undersized \
         (have ~{have_mem} / {have_cpus} CPUs; want {want_memory} / {want_cpus} CPUs). \
         VM limits are fixed at create — recreate to apply:\n  \
         container stop {name} && container rm {name}\n  \
         then re-run yokai (in-VM agent auth will need a fresh login)"
    );
}

fn apple_container_limits(name: &str) -> Result<Option<AppleVmLimits>> {
    let out = Command::new("container")
        .args(["ls", "-a", "--format", "json"])
        .output()
        .context("running `container ls --format json`")?;
    if !out.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    Ok(parse_apple_ls_limits_json(&text, name))
}

/// Parse `container ls --format json` for one sandbox's memory/CPU limits.
pub(crate) fn parse_apple_ls_limits_json(text: &str, name: &str) -> Option<AppleVmLimits> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    // CLI may emit a JSON array or NDJSON.
    if trimmed.starts_with('[') {
        let rows: Vec<serde_json::Value> = serde_json::from_str(trimmed).ok()?;
        for row in rows {
            if apple_ls_row_matches(&row, name) {
                let entry: AppleLsEntry = serde_json::from_value(row).ok()?;
                return Some(apple_limits_from_ls_entry(&entry));
            }
        }
        return None;
    }
    for line in trimmed.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let row: serde_json::Value = serde_json::from_str(line).ok()?;
        if apple_ls_row_matches(&row, name) {
            let entry: AppleLsEntry = serde_json::from_value(row).ok()?;
            return Some(apple_limits_from_ls_entry(&entry));
        }
    }
    None
}

fn apple_ls_row_matches(row: &serde_json::Value, name: &str) -> bool {
    for key in ["name", "id", "ID", "containerName"] {
        if let Some(v) = row.get(key).and_then(|v| v.as_str()) {
            if v == name || v.ends_with(&format!("/{name}")) {
                return true;
            }
        }
    }
    // configuration.hostname / labels sometimes carry the name
    if let Some(cfg) = row.get("configuration") {
        if let Some(v) = cfg.get("hostname").and_then(|v| v.as_str()) {
            if v == name {
                return true;
            }
        }
    }
    false
}

fn container_exec_bash(sandbox: &str, script: &str) -> Result<std::process::Output> {
    Command::new("container")
        .args(["exec", sandbox, "bash", "-lc", script])
        .output()
        .context("container exec bash")
}

fn container_exec_bash_ok(sandbox: &str, script: &str) -> Result<()> {
    let out = container_exec_bash(sandbox, script)?;
    if out.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&out.stderr);
        let stdout = String::from_utf8_lossy(&out.stdout);
        bail!(
            "container exec failed in `{sandbox}`: {}\n{stdout}{stderr}",
            out.status
        )
    }
}

fn ensure_linux_binaries_apple(sandbox: &str) -> Result<()> {
    ensure_host_linux_artifacts()?;
    let yokai_src = linux_artifact_path("yokai");
    let mugen_src = linux_artifact_path("mugen");
    container_exec_bash_ok(sandbox, &format!("mkdir -p {APPLE_IN_VM_BIN_DIR}"))?;

    cp_into_apple(sandbox, &yokai_src, &format!("{APPLE_IN_VM_BIN_DIR}/yokai"))?;
    if mugen_src.is_file() {
        cp_into_apple(sandbox, &mugen_src, &format!("{APPLE_IN_VM_BIN_DIR}/mugen"))?;
    }
    container_exec_bash_ok(
        sandbox,
        &format!("chmod +x {APPLE_IN_VM_BIN_DIR}/yokai"),
    )?;
    if mugen_src.is_file() {
        let _ = container_exec_bash_ok(
            sandbox,
            &format!("chmod +x {APPLE_IN_VM_BIN_DIR}/mugen"),
        );
    }
    Ok(())
}

/// How Apple ensure provisions the configured agent (no kit parity — headless recipes only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppleAgentRecipe {
    /// `npm install -g opencode-ai@latest` then verify `opencode` on PATH.
    NpmOpencodeAi,
    /// Image already has Node; verify `node` + `npx` (tori uses the ACP adapter via npx).
    VerifyNodeNpx,
    /// No reliable headless Linux install — caller must fail with guidance.
    UnsupportedCursor,
}

/// Map `config.agent` to the Apple bootstrap recipe.
pub fn apple_agent_recipe(agent: &str) -> Result<AppleAgentRecipe> {
    match agent {
        "opencode" => Ok(AppleAgentRecipe::NpmOpencodeAi),
        "claude" => Ok(AppleAgentRecipe::VerifyNodeNpx),
        "cursor" => Ok(AppleAgentRecipe::UnsupportedCursor),
        other => bail!(
            "unsupported agent `{other}` for Apple sandbox — use claude, cursor, or opencode"
        ),
    }
}

/// Shell fragment that installs / verifies the agent (for tests + ensure).
pub fn apple_agent_ensure_script(agent: &str) -> Result<String> {
    let marker = apple_agent_marker(agent);
    match apple_agent_recipe(agent)? {
        AppleAgentRecipe::NpmOpencodeAi => Ok(format!(
            "set -euo pipefail; \
             if test -f {marker} && command -v opencode >/dev/null 2>&1; then exit 0; fi; \
             command -v npm >/dev/null 2>&1 || {{ echo 'npm not found — Apple default image needs Node'; >&2; exit 1; }}; \
             npm install -g opencode-ai@latest; \
             command -v opencode >/dev/null 2>&1 || {{ echo 'opencode not on PATH after npm install -g opencode-ai'; >&2; exit 1; }}; \
             mkdir -p {APPLE_IN_VM_MUGEN_DIR}; date -u > {marker}"
        )),
        AppleAgentRecipe::VerifyNodeNpx => Ok(format!(
            "set -euo pipefail; \
             if test -f {marker} && command -v node >/dev/null 2>&1 && command -v npx >/dev/null 2>&1; then exit 0; fi; \
             command -v node >/dev/null 2>&1 || {{ echo 'node not found — use image node:22-bookworm or install Node'; >&2; exit 1; }}; \
             command -v npx >/dev/null 2>&1 || {{ echo 'npx not found — Node install is incomplete'; >&2; exit 1; }}; \
             mkdir -p {APPLE_IN_VM_MUGEN_DIR}; date -u > {marker}"
        )),
        AppleAgentRecipe::UnsupportedCursor => bail!(
            "Apple sandbox cannot auto-install Cursor (`cursor-agent`) — use \
             sandbox.backend: docker, a custom sandbox.image that includes cursor-agent, \
             or install it in .mugen/sandbox-setup.sh"
        ),
    }
}

fn ensure_base_tools_apple(sandbox: &str) -> Result<()> {
    let check = container_exec_bash(
        sandbox,
        &format!(
            "test -f {APPLE_IN_VM_BASE_TOOLS_MARKER} && command -v git >/dev/null 2>&1"
        ),
    )?;
    if check.status.success() {
        return Ok(());
    }
    eprintln!("yokai: installing base tools (git) in Apple Container `{sandbox}` …");
    container_exec_bash_ok(
        sandbox,
        &format!(
            "set -euo pipefail; \
             export DEBIAN_FRONTEND=noninteractive; \
             apt-get update -qq; \
             apt-get install -y -qq git ca-certificates >/dev/null; \
             command -v git >/dev/null 2>&1; \
             mkdir -p {APPLE_IN_VM_MUGEN_DIR}; date -u > {APPLE_IN_VM_BASE_TOOLS_MARKER}"
        ),
    )?;
    Ok(())
}

fn ensure_agent_apple(sandbox: &str, agent: &str) -> Result<()> {
    // Cursor fails before any exec — clear host-side error.
    let script = apple_agent_ensure_script(agent)?;
    eprintln!("yokai: ensuring agent `{agent}` in Apple Container `{sandbox}` …");
    container_exec_bash_ok(sandbox, &script)?;
    Ok(())
}

fn cp_into_apple(sandbox: &str, host: &Path, dest: &str) -> Result<()> {
    let dest_spec = format!("{sandbox}:{dest}");
    let status = Command::new("container")
        .arg("cp")
        .arg(host)
        .arg(&dest_spec)
        .status()
        .with_context(|| format!("container cp {} → {dest_spec}", host.display()))?;
    if !status.success() {
        bail!("`container cp` failed for {}", host.display());
    }
    Ok(())
}

fn ensure_setup_script_apple(sandbox: &str, working_folder: &Path) -> Result<()> {
    let script = working_folder.join(SETUP_SCRIPT_NAME);
    if !script.is_file() {
        return Ok(());
    }
    let check = container_exec_bash(sandbox, &format!("test -f {APPLE_IN_VM_SETUP_MARKER}"))?;
    if check.status.success() {
        return Ok(());
    }
    let abs = script
        .canonicalize()
        .with_context(|| format!("canonicalizing {}", script.display()))?;
    eprintln!(
        "yokai: running sandbox setup script {} once …",
        abs.display()
    );
    container_exec_bash_ok(
        sandbox,
        &format!(
            "set -euo pipefail; bash {}; mkdir -p {APPLE_IN_VM_MUGEN_DIR}; \
             date -u > {APPLE_IN_VM_SETUP_MARKER}",
            shell_escape(&abs.display().to_string())
        ),
    )?;
    Ok(())
}

fn exec_inner_apple(
    sandbox: &str,
    repo: &Path,
    argv: &[String],
) -> Result<std::process::ExitStatus> {
    let mut args: Vec<String> = Vec::new();
    args.push("exec".into());
    let tty = std::io::stdout().is_terminal();
    if tty {
        args.push("-it".into());
    }
    args.push("-e".into());
    args.push(format!("{INNER_ENV}=1"));
    args.push("-w".into());
    args.push(repo.display().to_string());
    args.push(sandbox.into());
    args.push("yokai".into());
    for a in argv.iter().skip(1) {
        args.push(a.clone());
    }

    Command::new("container")
        .args(&args)
        .status()
        .context("running `container exec`")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision_table() {
        assert!(should_launch_sandbox(true, false, false));
        assert!(!should_launch_sandbox(false, false, false));
        assert!(!should_launch_sandbox(true, true, false));
        assert!(!should_launch_sandbox(true, false, true));
        assert!(!should_launch_sandbox(true, true, true));
    }

    #[test]
    fn default_name_sanitizes() {
        assert_eq!(
            default_sandbox_name(Path::new("/tmp/my_proj")),
            "yokai-my-proj"
        );
        assert_eq!(
            default_sandbox_name(Path::new("/tmp/ok-name")),
            "yokai-ok-name"
        );
    }

    #[test]
    fn kit_name() {
        assert_eq!(kit_name_for_agent("opencode"), "yokai-opencode");
    }

    #[test]
    fn apple_paths_are_root_oriented() {
        assert!(APPLE_IN_VM_BIN_DIR.starts_with('/'));
        assert!(APPLE_IN_VM_SETUP_MARKER.starts_with(APPLE_IN_VM_MUGEN_DIR));
        assert!(APPLE_IN_VM_BASE_TOOLS_MARKER.starts_with(APPLE_IN_VM_MUGEN_DIR));
    }

    #[test]
    fn apple_agent_recipes() {
        assert_eq!(
            apple_agent_recipe("opencode").unwrap(),
            AppleAgentRecipe::NpmOpencodeAi
        );
        assert_eq!(
            apple_agent_recipe("claude").unwrap(),
            AppleAgentRecipe::VerifyNodeNpx
        );
        assert_eq!(
            apple_agent_recipe("cursor").unwrap(),
            AppleAgentRecipe::UnsupportedCursor
        );
        assert!(apple_agent_recipe("codex").is_err());
    }

    #[test]
    fn apple_agent_ensure_script_opencode_uses_opencode_ai_package() {
        let script = apple_agent_ensure_script("opencode").unwrap();
        assert!(script.contains("npm install -g opencode-ai@latest"), "{script}");
        assert!(script.contains("command -v opencode"), "{script}");
        assert!(script.contains(&apple_agent_marker("opencode")), "{script}");
    }

    #[test]
    fn apple_agent_ensure_script_claude_verifies_node() {
        let script = apple_agent_ensure_script("claude").unwrap();
        assert!(!script.contains("npm install"), "{script}");
        assert!(script.contains("command -v node"), "{script}");
        assert!(script.contains("command -v npx"), "{script}");
    }

    #[test]
    fn apple_agent_ensure_script_cursor_fails() {
        let err = apple_agent_ensure_script("cursor").unwrap_err().to_string();
        assert!(err.contains("cursor-agent"), "{err}");
        assert!(err.contains("docker") || err.contains("sandbox-setup"), "{err}");
    }

    #[test]
    fn apple_run_args_include_memory_and_cpus() {
        let args = apple_run_args(
            "yokai-demo",
            "node:22-bookworm",
            "/tmp/repo:/tmp/repo",
            "8g",
            4,
        );
        assert_eq!(
            args,
            vec![
                "run",
                "-d",
                "--name",
                "yokai-demo",
                "--memory",
                "8g",
                "--cpus",
                "4",
                "-v",
                "/tmp/repo:/tmp/repo",
                "node:22-bookworm",
                "sleep",
                "infinity",
            ]
        );
    }

    #[test]
    fn apple_vm_undersized_detects_1gib_vs_8g() {
        let limits = AppleVmLimits {
            memory_bytes: Some(1024 * 1024 * 1024),
            cpus: Some(4),
        };
        assert!(apple_vm_undersized(limits, "8g", 4).unwrap());
        let ok = AppleVmLimits {
            memory_bytes: Some(8 * 1024 * 1024 * 1024),
            cpus: Some(4),
        };
        assert!(!apple_vm_undersized(ok, "8g", 4).unwrap());
    }

    #[test]
    fn parse_apple_ls_limits_json_array() {
        let json = r#"[{
            "name": "yokai-demo",
            "configuration": {
                "resources": {
                    "memoryInBytes": 1073741824,
                    "cpus": 4
                }
            }
        }]"#;
        let limits = parse_apple_ls_limits_json(json, "yokai-demo").expect("limits");
        assert_eq!(limits.memory_bytes, Some(1073741824));
        assert_eq!(limits.cpus, Some(4));
        assert!(parse_apple_ls_limits_json(json, "other").is_none());
    }
}
