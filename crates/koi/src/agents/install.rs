//! Installing, updating and removing registry agents (ADR-0073).
//!
//! An install is explicit and atomic:
//!
//! 1. **Plan.** Pick this platform's archive (or the npm package when there is no archive) and
//!    its checksum: the registry's `sha256`, else the GitHub release digest for a GitHub
//!    release asset. No checksum → refused, nothing downloaded. uvx packages are refused (koi
//!    cannot verify them yet).
//! 2. **Stage.** Under an exclusive install lock, download into `<id>/.staging-<pid>-<n>/`, verify
//!    the sha256 (mismatch → staging removed, nothing installed), extract safely
//!    ([`super::archive`]) and check the declared command is a file inside the extracted tree.
//!    npm packages install with `--ignore-scripts` (no lifecycle scripts) at the exact version,
//!    and npm's lockfile integrity is recorded.
//! 3. **Commit.** Rename the staged tree to `<id>/v_<version>/`, then write `installed.json`
//!    (temp file + rename). The record is written last: an interrupted install leaves only a
//!    staging folder, which no run ever reads and the next install removes.
//! 4. **Clean up.** Remove older versions nobody holds a lease on; keep the rest.
//!
//! Nothing downloaded is ever executed here: no installer, no post-install script.

use super::archive;
use super::source::{self, Http, ARCHIVE_LIMITS};
use anyhow::{bail, ensure, Context, Result};
use koi_shared::acp_agents::{
    self, agent_dir, version_dir_name, Checksum, DistKind, InstallRecord, Known, RECORD_FILE,
    RECORD_FORMAT,
};
use koi_shared::registry::{self, BinaryTarget, PackageDist, Registry, RegistryAgent};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Runs the package manager for npm-distributed agents. Production: [`RealTools`].
pub trait Tools {
    /// `npm install` `spec` into `root` with lifecycle scripts disabled.
    fn npm_install(&self, root: &Path, spec: &str) -> Result<()>;
}

/// The real package manager: `npm install --prefix <root> --ignore-scripts --save-exact`.
pub struct RealTools;

impl Tools for RealTools {
    fn npm_install(&self, root: &Path, spec: &str) -> Result<()> {
        let out = Command::new("npm")
            .arg("install")
            .arg("--prefix")
            .arg(root)
            .args([
                "--ignore-scripts",
                "--save-exact",
                "--no-audit",
                "--no-fund",
                "--no-update-notifier",
                "--loglevel=error",
                spec,
            ])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| {
                anyhow::anyhow!(
                    "could not run npm ({e}); install Node.js 18+ to install an npm-distributed agent"
                )
            })?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            let tail: Vec<&str> = err.lines().rev().take(6).collect();
            bail!(
                "npm install {spec} failed ({}): {}",
                out.status,
                tail.into_iter().rev().collect::<Vec<_>>().join(" | ")
            );
        }
        Ok(())
    }
}

/// What will be installed, decided before anything is downloaded.
#[derive(Debug, Clone)]
pub struct Plan {
    pub known: Known,
    pub agent: RegistryAgent,
    pub step: Step,
}

#[derive(Debug, Clone)]
pub enum Step {
    Binary {
        platform: String,
        target: BinaryTarget,
        checksum: Checksum,
    },
    Npm {
        package: PackageDist,
    },
}

impl Plan {
    /// The lines `koi agents install` prints before it downloads: what, version, from where,
    /// and the checksum it will verify.
    pub fn describe(&self) -> Vec<String> {
        let trust = if self.known.verified() {
            "verified"
        } else {
            "unverified: koi does not test this agent"
        };
        let mut lines = vec![format!(
            "{} {} ({}, {trust})",
            self.agent.name, self.agent.version, self.agent.id
        )];
        match &self.step {
            Step::Binary {
                platform,
                target,
                checksum,
            } => {
                lines.push(format!("  download: {} ({platform})", target.archive));
                lines.push(format!(
                    "  sha256:   {} (from {})",
                    checksum.value,
                    source_label(&checksum.source)
                ));
            }
            Step::Npm { package } => {
                lines.push(format!(
                    "  npm:      {}@{} from the npm registry (scripts disabled; npm verifies each package's integrity)",
                    package.name, package.version
                ));
            }
        }
        lines
    }
}

fn source_label(source: &str) -> &str {
    match source {
        "registry" => "the ACP registry",
        "github-release-digest" => "the GitHub release digest",
        "npm-registry" => "the npm registry",
        other => other,
    }
}

/// Decide how to install `known` from `reg` on `platforms`, including the checksum. Refuses
/// (with the reason and what to do instead) rather than plan an unverified install.
pub fn plan(known: &Known, reg: &Registry, platforms: &[&str], http: &dyn Http) -> Result<Plan> {
    let agent = reg.get(&known.id).cloned().with_context(|| {
        format!(
            "`{}` is not in the ACP registry; see `koi agents list`",
            known.requested
        )
    })?;
    let dist = &agent.distribution;
    let target = platforms
        .iter()
        .find_map(|p| dist.binary.get(*p).map(|t| (p.to_string(), t.clone())));
    if let Some((platform, target)) = target {
        let checksum = match &target.sha256 {
            Some(h) => Some(Checksum {
                algorithm: "sha256".into(),
                value: h.clone(),
                source: "registry".into(),
            }),
            None => source::github_digest(http, &target.archive)
                .with_context(|| format!("looking up the GitHub digest of {}", target.archive))?
                .map(|h| Checksum {
                    algorithm: "sha256".into(),
                    value: h,
                    source: "github-release-digest".into(),
                }),
        };
        match (checksum, &dist.npx) {
            (Some(checksum), _) => {
                return Ok(Plan {
                    known: known.clone(),
                    agent: agent.clone(),
                    step: Step::Binary {
                        platform,
                        target,
                        checksum,
                    },
                })
            }
            (None, Some(_)) => {} // fall through to the npm package, which npm verifies
            (None, None) => bail!(
                "refusing to install `{}` {}: the registry publishes no sha256 for {}, and it is \
                 not a GitHub release asset with a digest. koi never installs an unverified \
                 archive.{}",
                known.requested,
                agent.version,
                target.archive,
                path_advice(known)
            ),
        }
    }
    if let Some(package) = &dist.npx {
        return Ok(Plan {
            known: known.clone(),
            agent: agent.clone(),
            step: Step::Npm {
                package: package.clone(),
            },
        });
    }
    if dist.uvx.is_some() {
        bail!(
            "refusing to install `{}`: it is distributed as a uvx (PyPI) package, and koi cannot \
             verify a checksum for those yet.{}",
            known.requested,
            path_advice(known)
        );
    }
    bail!(
        "`{}` has no build for this platform ({}); available: {}",
        known.requested,
        platforms.join(" or "),
        dist.binary.keys().cloned().collect::<Vec<_>>().join(", ")
    )
}

fn path_advice(known: &Known) -> String {
    match known.alias.and_then(|a| a.path_programs.first()) {
        Some((program, args)) => format!(
            " Install it yourself instead: put `{}` on PATH and koi uses it.",
            std::iter::once(*program)
                .chain(args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ")
        ),
        None => " Install it yourself instead and put its ACP binary on PATH.".into(),
    }
}

/// An exclusive per-agent install lock (`<id>/install.lock`), released on drop.
struct InstallLock(#[allow(dead_code)] fs::File);

fn lock_agent(dir: &Path) -> Result<InstallLock> {
    fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("install.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(InstallLock(file)),
        Err(_) => bail!(
            "another koi is installing into {} right now; try again when it finishes",
            dir.display()
        ),
    }
}

fn unique(prefix: &str) -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{prefix}-{}-{n}", std::process::id())
}

/// Remove leftovers of interrupted installs and cleanups (`.staging-*`, `.retired-*`).
fn sweep(dir: &Path) {
    if let Ok(entries) = fs::read_dir(dir) {
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with(".staging-") || name.starts_with(".retired-") {
                let _ = fs::remove_dir_all(e.path());
            }
        }
    }
}

/// Run a plan: stage, verify, extract, commit, record. Returns the new record.
pub fn execute(
    plan: &Plan,
    agents_dir: &Path,
    http: &dyn Http,
    tools: &dyn Tools,
) -> Result<InstallRecord> {
    let id = &plan.agent.id;
    ensure!(registry::valid_id(id), "{id:?} is not a registry id");
    let dir = agent_dir(agents_dir, id);
    let _lock = lock_agent(&dir)?;
    sweep(&dir);
    let staging = dir.join(unique(".staging"));
    fs::create_dir_all(&staging)?;
    let result = stage(plan, &staging, http, tools).and_then(|staged| commit(plan, &dir, staged));
    let _ = fs::remove_dir_all(&staging);
    result
}

/// A staged, verified tree waiting to be committed.
struct Staged {
    root: PathBuf,
    /// The command relative to the tree's root.
    command: PathBuf,
    kind: DistKind,
    platform: String,
    args: Vec<String>,
    env: std::collections::BTreeMap<String, String>,
    checksum: Checksum,
    source: String,
}

fn stage(plan: &Plan, staging: &Path, http: &dyn Http, tools: &dyn Tools) -> Result<Staged> {
    let root = staging.join("root");
    match &plan.step {
        Step::Binary {
            platform,
            target,
            checksum,
        } => {
            let format = archive::format_of(&target.archive)?;
            registry::validate_cmd(&target.cmd).map_err(anyhow::Error::msg)?;
            let parts = registry::cmd_components(&target.cmd);
            let download = staging.join("download");
            source::download(http, &target.archive, &download, ARCHIVE_LIMITS)?;
            let actual = crate::skills::sha256_file(&download)?;
            ensure!(
                actual == checksum.value,
                "checksum mismatch for {}: expected {} (from {}), got {actual}; nothing was installed",
                target.archive,
                checksum.value,
                source_label(&checksum.source)
            );
            archive::extract(
                &download,
                format,
                &root,
                parts.last().copied().unwrap_or(""),
            )?;
            let command: PathBuf = parts.iter().collect();
            check_command(&root, &command)?;
            Ok(Staged {
                root,
                command,
                kind: DistKind::Binary,
                platform: platform.clone(),
                args: target.args.clone(),
                env: target.env.clone(),
                checksum: checksum.clone(),
                source: target.archive.clone(),
            })
        }
        Step::Npm { package } => {
            fs::create_dir_all(&root)?;
            fs::write(
                root.join("package.json"),
                "{\"name\": \"koi-agent\", \"private\": true}\n",
            )?;
            let spec = format!("{}@{}", package.name, package.version);
            tools.npm_install(&root, &spec)?;
            let (bin, checksum) = npm_result(&root, package)?;
            let command = PathBuf::from("node_modules/.bin").join(&bin);
            check_command(&root, &command)?;
            Ok(Staged {
                root,
                command,
                kind: DistKind::Npx,
                platform: String::new(),
                args: package.args.clone(),
                env: package.env.clone(),
                checksum,
                source: format!("npm:{spec}"),
            })
        }
    }
}

/// The declared command must be a file inside the extracted tree, after resolving symlinks.
fn check_command(root: &Path, command: &Path) -> Result<()> {
    let path = root.join(command);
    let canon = path.canonicalize().with_context(|| {
        format!(
            "the archive has no {} (the registry's declared command)",
            command.display()
        )
    })?;
    ensure!(
        canon.starts_with(root.canonicalize()?) && canon.is_file(),
        "the declared command {} is not a file inside the archive",
        command.display()
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&canon)?.permissions().mode();
        if mode & 0o111 == 0 {
            fs::set_permissions(&canon, fs::Permissions::from_mode((mode | 0o755) & 0o777))?;
        }
    }
    Ok(())
}

/// The package npm installed: exact version, the lockfile's integrity (refused without one),
/// and the executable to launch.
fn npm_result(root: &Path, package: &PackageDist) -> Result<(String, Checksum)> {
    let lock: serde_json::Value = serde_json::from_slice(
        &fs::read(root.join("package-lock.json")).context("npm wrote no package-lock.json")?,
    )?;
    let entry = &lock["packages"][format!("node_modules/{}", package.name)];
    ensure!(
        entry["version"].as_str() == Some(package.version.as_str()),
        "npm installed {} {:?}, not the pinned {}",
        package.name,
        entry["version"].as_str(),
        package.version
    );
    let integrity = entry["integrity"]
        .as_str()
        .filter(|i| i.starts_with("sha512-"))
        .with_context(|| {
            format!(
                "npm recorded no sha512 integrity for {}; refusing an unverified package",
                package.name
            )
        })?;
    let manifest: serde_json::Value = serde_json::from_slice(&fs::read(
        root.join("node_modules")
            .join(&package.name)
            .join("package.json"),
    )?)?;
    let unscoped = package.name.rsplit('/').next().unwrap_or(&package.name);
    let bin = match &manifest["bin"] {
        serde_json::Value::String(_) => unscoped.to_string(),
        serde_json::Value::Object(map) if map.len() == 1 => map.keys().next().unwrap().clone(),
        serde_json::Value::Object(map) if map.contains_key(unscoped) => unscoped.to_string(),
        _ => bail!("{} declares no single executable to launch", package.name),
    };
    ensure!(
        !bin.is_empty() && !bin.contains(['/', '\\']) && bin != "..",
        "{} declares an unsafe executable name {bin:?}",
        package.name
    );
    Ok((
        bin,
        Checksum {
            algorithm: "sha512".into(),
            value: integrity.to_string(),
            source: "npm-registry".into(),
        },
    ))
}

fn commit(plan: &Plan, dir: &Path, staged: Staged) -> Result<InstallRecord> {
    let name = version_dir_name(&plan.agent.version);
    let final_dir = dir.join(&name);
    if final_dir.exists() {
        // The same version, left without a record (or a broken one): replace it, unless a run
        // is using it.
        ensure!(
            !acp_agents::in_use(&final_dir),
            "{} is in use by a running agent; stop it and run the command again",
            final_dir.display()
        );
        let retired = dir.join(unique(".retired"));
        fs::rename(&final_dir, &retired)?;
        let _ = fs::remove_dir_all(&retired);
    }
    fs::rename(&staged.root, &final_dir)
        .with_context(|| format!("moving the new version into {}", final_dir.display()))?;
    let record = InstallRecord {
        format: RECORD_FORMAT,
        id: plan.agent.id.clone(),
        name: plan.agent.name.clone(),
        version: plan.agent.version.clone(),
        kind: staged.kind,
        platform: staged.platform,
        dir: name,
        command: final_dir.join(&staged.command),
        args: staged.args,
        env: staged.env,
        checksum: Some(staged.checksum),
        source: staged.source,
        installed_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    };
    write_record(dir, &record)?;
    Ok(record)
}

fn write_record(dir: &Path, record: &InstallRecord) -> Result<()> {
    let tmp = dir.join(format!(".{RECORD_FILE}.{}.tmp", std::process::id()));
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&serde_json::to_vec_pretty(record)?)?;
    file.write_all(b"\n")?;
    file.sync_all()?;
    fs::rename(&tmp, dir.join(RECORD_FILE))?;
    Ok(())
}

/// What cleanup did with one old version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cleaned {
    Removed(String),
    KeptInUse(String),
}

/// Remove every version folder of `id` except `keep`, skipping versions a running agent holds
/// a lease on. A version is moved aside before deletion so a half-deleted folder never looks
/// installed.
pub fn cleanup(agents_dir: &Path, id: &str, keep: Option<&str>) -> Result<Vec<Cleaned>> {
    let dir = agent_dir(agents_dir, id);
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(&dir) else {
        return Ok(out);
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().to_string())
        .filter(|n| n.starts_with(acp_agents::VERSION_DIR_PREFIX))
        .collect();
    names.sort();
    for name in names {
        if Some(name.as_str()) == keep {
            continue;
        }
        let version_dir = dir.join(&name);
        let lease = acp_agents::lease_path(&version_dir);
        // Hold the lease file exclusively while deleting, so no run can take it meanwhile.
        let guard = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lease)?;
        if guard.try_lock().is_err() {
            out.push(Cleaned::KeptInUse(name));
            continue;
        }
        let retired = dir.join(unique(".retired"));
        fs::rename(&version_dir, &retired)?;
        fs::remove_dir_all(&retired)?;
        let _ = fs::remove_file(&lease);
        drop(guard);
        out.push(Cleaned::Removed(name));
    }
    Ok(out)
}

/// Forget `id`: remove its record first (no new run will pick it), then every version not in
/// use. Returns what cleanup did; versions in use stay until a later `remove` or install.
pub type Removed = (Option<InstallRecord>, Vec<Cleaned>);

pub fn remove(agents_dir: &Path, id: &str) -> Result<Option<Removed>> {
    let dir = agent_dir(agents_dir, id);
    let record = acp_agents::read_record(agents_dir, id).ok().flatten();
    let has_versions = fs::read_dir(&dir).is_ok_and(|mut e| {
        e.any(|e| {
            e.is_ok_and(|e| {
                e.file_name()
                    .to_string_lossy()
                    .starts_with(acp_agents::VERSION_DIR_PREFIX)
            })
        })
    });
    if record.is_none() && !has_versions {
        return Ok(None);
    }
    let _lock = lock_agent(&dir)?;
    let _ = fs::remove_file(dir.join(RECORD_FILE));
    sweep(&dir);
    let cleaned = cleanup(agents_dir, id, None)?;
    if cleaned.iter().all(|c| matches!(c, Cleaned::Removed(_))) {
        drop(_lock);
        let _ = fs::remove_file(dir.join("install.lock"));
        let _ = fs::remove_dir(&dir);
    }
    Ok(Some((record, cleaned)))
}

#[cfg(test)]
mod tests {
    use super::super::archive::tests::{tar_gz, zip_with};
    use super::super::source::tests::FakeHttp;
    use super::*;
    use koi_shared::acp_agents::{lookup, resolve, Lease, NotInstalled, Source};

    fn sha(bytes: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        Sha256::digest(bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    const PLATFORM: &str = "darwin-aarch64";

    fn registry_with(id: &str, version: &str, dist: serde_json::Value) -> Registry {
        let doc = serde_json::json!({"version": "1.0.0", "agents": [{
            "id": id, "name": format!("{id} agent"), "version": version,
            "description": "test", "distribution": dist
        }]});
        registry::parse(&serde_json::to_vec(&doc).unwrap()).unwrap()
    }

    fn binary_dist(url: &str, sha256: Option<&str>) -> serde_json::Value {
        let mut t = serde_json::json!({"archive": url, "cmd": "./bin/agent", "args": ["acp"]});
        if let Some(h) = sha256 {
            t["sha256"] = serde_json::json!(h);
        }
        serde_json::json!({"binary": {PLATFORM: t}})
    }

    fn agent_tar() -> Vec<u8> {
        tar_gz(&[
            ("bin/", tar::EntryType::Directory, b""),
            (
                "bin/agent",
                tar::EntryType::Regular,
                b"#!/bin/sh\necho agent\n",
            ),
        ])
    }

    struct NoTools;
    impl Tools for NoTools {
        fn npm_install(&self, _: &Path, _: &str) -> Result<()> {
            bail!("npm must not run here")
        }
    }

    fn install(
        reg: &Registry,
        name: &str,
        agents: &Path,
        http: &FakeHttp,
    ) -> Result<InstallRecord> {
        let known = lookup(name).unwrap();
        let p = plan(&known, reg, &[PLATFORM], http)?;
        execute(&p, agents, http, &NoTools)
    }

    fn entries(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir)
            .map(|e| {
                e.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }

    #[test]
    fn a_good_checksum_installs_records_and_resolves() {
        let tmp = tempfile::tempdir().unwrap();
        let url = "https://example.com/goose-1.0.0.tar.gz";
        let bytes = agent_tar();
        let http = FakeHttp::with(&[(url, bytes.clone())]);
        let reg = registry_with("goose", "1.0.0", binary_dist(url, Some(&sha(&bytes))));
        let p = plan(&lookup("goose").unwrap(), &reg, &[PLATFORM], &http).unwrap();
        let text = p.describe().join("\n");
        assert!(text.contains(url) && text.contains(&sha(&bytes)), "{text}");
        assert!(text.contains("unverified"), "{text}");

        let rec = execute(&p, tmp.path(), &http, &NoTools).unwrap();
        assert_eq!(rec.version, "1.0.0");
        assert_eq!(rec.kind, DistKind::Binary);
        assert_eq!(rec.args, vec!["acp"]);
        assert_eq!(rec.checksum.as_ref().unwrap().source, "registry");
        assert_eq!(rec.source, url);
        assert_eq!(rec.command, tmp.path().join("goose/v_1.0.0/bin/agent"));
        let r = resolve("goose", None, Some(tmp.path())).unwrap();
        assert!(matches!(r.source, Source::Registry(_)));
        // No staging or retired leftovers.
        assert_eq!(
            entries(&tmp.path().join("goose")),
            vec!["install.lock", "installed.json", "v_1.0.0"]
        );
    }

    /// Security sensor (`crates/tori/SECURITY.md`, "Only the resolved launch"; ADR-0073):
    /// a wrong checksum is refused and leaves nothing behind.
    #[test]
    fn a_wrong_checksum_is_rejected_and_leaves_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let url = "https://example.com/goose.tar.gz";
        let http = FakeHttp::with(&[(url, agent_tar())]);
        let reg = registry_with("goose", "1.0.0", binary_dist(url, Some(&"0".repeat(64))));
        let err = install(&reg, "goose", tmp.path(), &http).unwrap_err();
        assert!(format!("{err:#}").contains("checksum mismatch"), "{err:#}");
        assert_eq!(entries(&tmp.path().join("goose")), vec!["install.lock"]);
        assert!(matches!(
            resolve("goose", None, Some(tmp.path())),
            Err(NotInstalled::Missing(_))
        ));
    }

    /// Security sensor (`crates/tori/SECURITY.md`, "Only the resolved launch"; ADR-0073):
    /// no checksum anywhere → refused before any download.
    #[test]
    fn a_missing_checksum_is_refused_before_downloading() {
        let tmp = tempfile::tempdir().unwrap();
        let url = "https://downloads.example.com/cursor.tar.gz";
        let http = FakeHttp::with(&[(url, agent_tar())]);
        let reg = registry_with("cursor", "2026.12.02", binary_dist(url, None));
        let err = install(&reg, "cursor", tmp.path(), &http).unwrap_err();
        let msg = format!("{err:#}");
        assert!(msg.contains("refusing to install"), "{msg}");
        assert!(msg.contains("cursor-agent acp"), "{msg}");
        assert!(http.requests().is_empty(), "nothing may be downloaded");
        assert!(!tmp.path().join("cursor").exists());
    }

    #[test]
    fn a_github_release_without_registry_sha_uses_the_release_digest() {
        let tmp = tempfile::tempdir().unwrap();
        let url = "https://github.com/acme/goose/releases/download/v1.0.0/goose.tar.gz";
        let api = "https://api.github.com/repos/acme/goose/releases/tags/v1.0.0";
        let bytes = agent_tar();
        let release = serde_json::json!({"assets": [
            {"name": "goose.tar.gz", "digest": format!("sha256:{}", sha(&bytes))}
        ]});
        let http = FakeHttp::with(&[
            (url, bytes.clone()),
            (api, serde_json::to_vec(&release).unwrap()),
        ]);
        let reg = registry_with("goose", "1.0.0", binary_dist(url, None));
        let rec = install(&reg, "goose", tmp.path(), &http).unwrap();
        assert_eq!(
            rec.checksum.unwrap().source,
            "github-release-digest".to_string()
        );
        // And a digest that does not match the download is still a mismatch.
        let tmp2 = tempfile::tempdir().unwrap();
        let wrong = serde_json::json!({"assets": [
            {"name": "goose.tar.gz", "digest": format!("sha256:{}", "1".repeat(64))}
        ]});
        let http = FakeHttp::with(&[(url, bytes), (api, serde_json::to_vec(&wrong).unwrap())]);
        assert!(install(&reg, "goose", tmp2.path(), &http).is_err());
        assert!(!tmp2.path().join("goose/installed.json").exists());
    }

    #[test]
    fn hostile_archives_are_refused_and_leave_nothing() {
        for bytes in [
            tar_gz(&[("../escape", tar::EntryType::Regular, b"x")]),
            tar_gz(&[("bin/agent", tar::EntryType::Symlink, b"")]),
            tar_gz(&[("/abs/agent", tar::EntryType::Regular, b"x")]),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let agents = tmp.path().join("agents");
            let url = "https://example.com/goose.tar.gz";
            let http = FakeHttp::with(&[(url, bytes.clone())]);
            let reg = registry_with("goose", "1.0.0", binary_dist(url, Some(&sha(&bytes))));
            assert!(install(&reg, "goose", &agents, &http).is_err());
            assert_eq!(entries(&agents.join("goose")), vec!["install.lock"]);
            assert!(!tmp.path().join("escape").exists());
            assert!(!agents.join("escape").exists());
        }
    }

    #[test]
    fn a_declared_command_missing_from_the_archive_is_refused() {
        let tmp = tempfile::tempdir().unwrap();
        let url = "https://example.com/goose.zip";
        let bytes = zip_with(&[("other", Some(0o100755), b"x")]);
        let http = FakeHttp::with(&[(url, bytes.clone())]);
        let reg = registry_with("goose", "1.0.0", binary_dist(url, Some(&sha(&bytes))));
        let err = install(&reg, "goose", tmp.path(), &http).unwrap_err();
        assert!(format!("{err:#}").contains("bin/agent"), "{err:#}");
        assert!(!tmp.path().join("goose/installed.json").exists());
    }

    #[test]
    fn non_https_archives_never_reach_the_network() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::default();
        // The registry parser already drops an http:// target; a plan built by hand is still
        // refused at download time.
        let reg = registry_with(
            "goose",
            "1.0.0",
            binary_dist("https://example.com/a.tar.gz", Some(&"a".repeat(64))),
        );
        let mut p = plan(&lookup("goose").unwrap(), &reg, &[PLATFORM], &http).unwrap();
        if let Step::Binary { target, .. } = &mut p.step {
            target.archive = "http://example.com/a.tar.gz".into();
        }
        let err = execute(&p, tmp.path(), &http, &NoTools).unwrap_err();
        assert!(format!("{err:#}").contains("https only"), "{err:#}");
        assert!(http.requests().is_empty());
    }

    /// An install interrupted mid-download leaves only staging, which no run reads and the
    /// next install sweeps.
    #[test]
    fn an_interrupted_install_leaves_no_half_installed_version() {
        let tmp = tempfile::tempdir().unwrap();
        let url = "https://example.com/goose.tar.gz";
        let bytes = agent_tar();
        let http = FakeHttp::with(&[(url, bytes.clone())]);
        *http.cut_after.lock().unwrap() = Some(10);
        let reg = registry_with("goose", "1.0.0", binary_dist(url, Some(&sha(&bytes))));
        assert!(install(&reg, "goose", tmp.path(), &http).is_err());
        assert!(!tmp.path().join("goose/v_1.0.0").exists());
        assert!(!tmp.path().join("goose/installed.json").exists());
        // A leftover staging folder from a killed process is swept by the next install.
        fs::create_dir_all(tmp.path().join("goose/.staging-1-2/root/bin")).unwrap();
        *http.cut_after.lock().unwrap() = None;
        install(&reg, "goose", tmp.path(), &http).unwrap();
        assert_eq!(
            entries(&tmp.path().join("goose")),
            vec!["install.lock", "installed.json", "v_1.0.0"]
        );
    }

    #[test]
    fn update_is_explicit_recorded_and_keeps_a_version_in_use() {
        let tmp = tempfile::tempdir().unwrap();
        let (u1, u2) = (
            "https://example.com/goose-1.0.0.tar.gz",
            "https://example.com/goose-1.1.0.tar.gz",
        );
        let bytes = agent_tar();
        let http = FakeHttp::with(&[(u1, bytes.clone()), (u2, bytes.clone())]);
        let v1 = registry_with("goose", "1.0.0", binary_dist(u1, Some(&sha(&bytes))));
        install(&v1, "goose", tmp.path(), &http).unwrap();

        // A newer registry changes nothing until an explicit update.
        let v2 = registry_with("goose", "1.1.0", binary_dist(u2, Some(&sha(&bytes))));
        let rec = acp_agents::read_record(tmp.path(), "goose")
            .unwrap()
            .unwrap();
        assert_eq!(acp_agents::update_available(&v2, &rec), Some("1.1.0"));
        assert_eq!(
            resolve("goose", None, Some(tmp.path())).unwrap().program,
            tmp.path().join("goose/v_1.0.0/bin/agent")
        );

        // A run holds 1.0.0; the update installs 1.1.0 and keeps 1.0.0.
        let lease = Lease::acquire(&tmp.path().join("goose/v_1.0.0")).unwrap();
        let rec = install(&v2, "goose", tmp.path(), &http).unwrap();
        assert_eq!(rec.version, "1.1.0");
        let cleaned = cleanup(tmp.path(), "goose", Some(&rec.dir)).unwrap();
        assert_eq!(cleaned, vec![Cleaned::KeptInUse("v_1.0.0".into())]);
        assert!(tmp.path().join("goose/v_1.0.0/bin/agent").is_file());
        assert_eq!(
            resolve("goose", None, Some(tmp.path())).unwrap().program,
            tmp.path().join("goose/v_1.1.0/bin/agent")
        );
        // Once the run ends, cleanup removes it.
        drop(lease);
        let cleaned = cleanup(tmp.path(), "goose", Some(&rec.dir)).unwrap();
        assert_eq!(cleaned, vec![Cleaned::Removed("v_1.0.0".into())]);
        assert!(!tmp.path().join("goose/v_1.0.0").exists());
    }

    #[test]
    fn remove_forgets_the_record_and_keeps_a_version_in_use() {
        let tmp = tempfile::tempdir().unwrap();
        let url = "https://example.com/goose.tar.gz";
        let bytes = agent_tar();
        let http = FakeHttp::with(&[(url, bytes.clone())]);
        let reg = registry_with("goose", "1.0.0", binary_dist(url, Some(&sha(&bytes))));
        install(&reg, "goose", tmp.path(), &http).unwrap();
        let lease = Lease::acquire(&tmp.path().join("goose/v_1.0.0")).unwrap();
        let (_, cleaned) = remove(tmp.path(), "goose").unwrap().unwrap();
        assert_eq!(cleaned, vec![Cleaned::KeptInUse("v_1.0.0".into())]);
        assert!(matches!(
            resolve("goose", None, Some(tmp.path())),
            Err(NotInstalled::Missing(_))
        ));
        drop(lease);
        remove(tmp.path(), "goose").unwrap().unwrap();
        assert!(!tmp.path().join("goose").exists());
        assert!(remove(tmp.path(), "goose").unwrap().is_none());
    }

    struct FakeNpm {
        integrity: Option<&'static str>,
        version: &'static str,
    }
    impl Tools for FakeNpm {
        fn npm_install(&self, root: &Path, spec: &str) -> Result<()> {
            assert_eq!(spec, "@agentclientprotocol/codex-acp@2.13.0");
            let pkg = root.join("node_modules/@agentclientprotocol/codex-acp");
            fs::create_dir_all(pkg.join("bin")).unwrap();
            fs::write(pkg.join("bin/codex-acp.js"), "#!/usr/bin/env node\n").unwrap();
            fs::write(
                pkg.join("package.json"),
                r#"{"name":"@agentclientprotocol/codex-acp","bin":{"codex-acp":"bin/codex-acp.js"}}"#,
            )
            .unwrap();
            fs::create_dir_all(root.join("node_modules/.bin")).unwrap();
            #[cfg(unix)]
            std::os::unix::fs::symlink(
                "../@agentclientprotocol/codex-acp/bin/codex-acp.js",
                root.join("node_modules/.bin/codex-acp"),
            )
            .unwrap();
            let mut entry = serde_json::json!({"version": self.version});
            if let Some(i) = self.integrity {
                entry["integrity"] = serde_json::json!(i);
            }
            let lock = serde_json::json!({"packages": {
                "node_modules/@agentclientprotocol/codex-acp": entry
            }});
            fs::write(root.join("package-lock.json"), lock.to_string()).unwrap();
            Ok(())
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_npm_agent_installs_pinned_with_scripts_off_and_its_integrity_recorded() {
        let tmp = tempfile::tempdir().unwrap();
        let reg = registry::parse(include_bytes!(
            "../../../koi-shared/tests/fixtures/registry.json"
        ))
        .unwrap();
        let http = FakeHttp::default();
        let p = plan(&lookup("codex").unwrap(), &reg, &[PLATFORM], &http).unwrap();
        assert!(p.describe().join("\n").contains("scripts disabled"));
        let rec = execute(
            &p,
            tmp.path(),
            &http,
            &FakeNpm {
                integrity: Some("sha512-abc"),
                version: "2.13.0",
            },
        )
        .unwrap();
        assert_eq!(rec.kind, DistKind::Npx);
        assert_eq!(rec.source, "npm:@agentclientprotocol/codex-acp@2.13.0");
        assert_eq!(rec.checksum.as_ref().unwrap().value, "sha512-abc");
        let r = resolve("codex", None, Some(tmp.path())).unwrap();
        assert_eq!(
            r.program,
            tmp.path()
                .join("codex-acp/v_2.13.0/node_modules/.bin/codex-acp")
        );
        // No integrity, or another version than pinned: refused, nothing recorded.
        for (integrity, version) in [(None, "2.13.0"), (Some("sha512-x"), "2.14.0")] {
            let tmp = tempfile::tempdir().unwrap();
            assert!(execute(&p, tmp.path(), &http, &FakeNpm { integrity, version }).is_err());
            assert!(!tmp.path().join("codex-acp/installed.json").exists());
        }
    }

    #[test]
    fn uvx_agents_are_refused_with_the_reason() {
        let reg = registry::parse(include_bytes!(
            "../../../koi-shared/tests/fixtures/registry.json"
        ))
        .unwrap();
        let err = plan(
            &lookup("fast-agent").unwrap(),
            &reg,
            &[PLATFORM],
            &FakeHttp::default(),
        )
        .unwrap_err();
        assert!(format!("{err:#}").contains("uvx"), "{err:#}");
    }

    #[test]
    fn the_real_registry_plans_verified_agents_as_documented() {
        let reg = registry::parse(include_bytes!(
            "../../../koi-shared/tests/fixtures/registry.json"
        ))
        .unwrap();
        let http = FakeHttp::default();
        // claude and opencode: archives with the registry's sha256.
        for name in ["claude", "opencode", "antigravity"] {
            let p = plan(&lookup(name).unwrap(), &reg, &[PLATFORM], &http).unwrap();
            assert!(
                matches!(&p.step, Step::Binary { checksum, .. } if checksum.source == "registry"),
                "{name}"
            );
        }
        // codex: npm only.
        let p = plan(&lookup("codex").unwrap(), &reg, &[PLATFORM], &http).unwrap();
        assert!(matches!(p.step, Step::Npm { .. }));
        // cursor: no checksum, not a GitHub release → refused, nothing fetched.
        assert!(plan(&lookup("cursor").unwrap(), &reg, &[PLATFORM], &http).is_err());
        assert!(http.requests().is_empty());
    }
}
