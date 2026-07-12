//! Docker Sandbox launcher (ADR-0020) — host thin path that ensures a sandbox and
//! `sbx exec`s the inner supervisor.

use anyhow::{bail, Context, Result};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::config::RunConfig;

/// Env var set on `sbx exec` so the inner `yokai` does not re-enter the launcher.
pub const INNER_ENV: &str = "YOKAI_SANDBOX_INNER";

/// In-VM install dir for copied Linux binaries (on the sandbox `agent` user's PATH layout).
pub const IN_VM_BIN_DIR: &str = "/home/agent/.local/bin";

/// Whether the host process should `sbx exec` instead of running the supervisor locally.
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

/// Default sandbox name: `yokai-<repo-basename>`, sanitized for `sbx --name`.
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

/// Resolve a kit directory: installed share path, else repo-relative for local dev.
pub fn resolve_kit_dir(agent: &str) -> Result<PathBuf> {
    let installed = kit_dir_for_agent(agent);
    if installed.join("spec.yaml").is_file() {
        return Ok(installed);
    }
    // Dev fallback: crates/yokai/sandbox/kits/yokai-<agent> relative to CARGO_MANIFEST_DIR
    // is only available in tests; at runtime walk up from cwd looking for the kit tree.
    if let Some(found) = find_repo_kit(agent) {
        return Ok(found);
    }
    bail!(
        "sandbox kit not found for agent `{agent}` — expected {}/spec.yaml \
         (run ./install.sh to install kits to ~/.local/share/mugen/kits/)",
        installed.display()
    )
}

fn find_repo_kit(agent: &str) -> Option<PathBuf> {
    let rel = PathBuf::from("crates/yokai/sandbox/kits").join(kit_name_for_agent(agent));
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

/// Build Linux ELFs via `scripts/build-linux-artifacts.sh` (Docker on macOS).
fn ensure_host_linux_artifacts() -> Result<()> {
    let yokai_src = linux_artifact_path("yokai");
    if yokai_src.is_file() {
        return Ok(());
    }
    let workspace = find_mugen_workspace().ok_or_else(|| {
        anyhow::anyhow!(
            "Linux yokai missing at {} and no mugen checkout found to build from — \
             run ./install.sh from a mugen clone (uses Docker on macOS), or set cwd to the repo",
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
            "failed to build Linux artifacts — is Docker running? \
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

fn ensure_linux_binaries(sandbox: &str) -> Result<()> {
    ensure_host_linux_artifacts()?;
    let yokai_src = linux_artifact_path("yokai");
    let mugen_src = linux_artifact_path("mugen");
    // Ensure destination dir exists inside the sandbox.
    let mkdir = Command::new("sbx")
        .args(["exec", sandbox, "--", "mkdir", "-p", IN_VM_BIN_DIR])
        .status()
        .context("sbx exec mkdir")?;
    if !mkdir.success() {
        bail!("could not create {IN_VM_BIN_DIR} inside sandbox `{sandbox}`");
    }

    cp_into(sandbox, &yokai_src, &format!("{IN_VM_BIN_DIR}/yokai"))?;
    if mugen_src.is_file() {
        cp_into(sandbox, &mugen_src, &format!("{IN_VM_BIN_DIR}/mugen"))?;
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

/// Ensure sandbox exists, copy Linux binaries, `sbx exec` yokai with the same argv.
/// Does not return on success — replaces the process via waiting on `sbx exec` exit.
pub fn launch(cfg: &RunConfig, argv: &[String]) -> Result<()> {
    which_sbx()?;
    let name = resolved_sandbox_name(cfg);
    let kit = resolve_kit_dir(&cfg.agent)?;
    let repo = cfg
        .repo
        .canonicalize()
        .with_context(|| format!("canonicalizing repo {}", cfg.repo.display()))?;

    if !sandbox_exists(&name)? {
        create_sandbox(&name, &kit, &cfg.agent, &repo)?;
    }

    ensure_linux_binaries(&name)?;

    let status = exec_inner(&name, &repo, argv)?;
    if status.success() {
        Ok(())
    } else {
        let code = status.code().unwrap_or(1);
        bail!("sandbox yokai exited with status {code}");
    }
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

fn sandbox_exists(name: &str) -> Result<bool> {
    let out = Command::new("sbx")
        .args(["ls"])
        .output()
        .context("running `sbx ls`")?;
    if !out.status.success() {
        bail!("`sbx ls` failed");
    }
    let text = String::from_utf8_lossy(&out.stdout);
    // First column is SANDBOX name.
    Ok(text
        .lines()
        .skip(1)
        .any(|line| line.split_whitespace().next().is_some_and(|n| n == name)))
}

fn create_sandbox(name: &str, kit: &Path, agent: &str, repo: &Path) -> Result<()> {
    let kit_name = kit_name_for_agent(agent);
    let status = Command::new("sbx")
        .arg("create")
        .arg("--name")
        .arg(name)
        .arg("--kit")
        .arg(kit)
        .arg(&kit_name)
        .arg(repo)
        .status()
        .context("running `sbx create`")?;
    if !status.success() {
        bail!(
            "`sbx create` failed for sandbox `{name}` with kit {} — \
             check `sbx login` and that the kit's spec.yaml is valid",
            kit.display()
        );
    }
    Ok(())
}

fn cp_into(sandbox: &str, host: &Path, dest: &str) -> Result<()> {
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

fn exec_inner(sandbox: &str, repo: &Path, argv: &[String]) -> Result<std::process::ExitStatus> {
    // Rebuild argv: skip the host binary path; pass flags through. Invoke the
    // in-VM `yokai` on PATH — the sandbox image already puts `/home/agent/.local/bin`
    // first (where we `sbx cp` binaries) and keeps agent CLIs (e.g. opencode under
    // npm-global). Do not override PATH or those tools disappear.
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
    // Forward original argv except argv[0].
    for a in argv.iter().skip(1) {
        args.push(a.clone());
    }

    Command::new("sbx")
        .args(&args)
        .status()
        .context("running `sbx exec`")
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
}
