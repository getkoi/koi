//! `koi agents`: list, install, update and remove ACP agents from the public ACP registry
//! (ADR-0073).
//!
//! Installation and updates happen only here, when the user runs these commands: yokai never
//! downloads or upgrades an agent during a run. Each install prints what it downloads, from
//! where, the version and the checksum it verified. A developer's own binary on PATH still
//! wins over anything installed here.

pub mod archive;
pub mod install;
pub mod source;

use anyhow::{bail, Context, Result};
use koi_shared::acp_agents::{self, Known, Source, ALIASES};
use koi_shared::registry::{self, Registry, REGISTRY_URL};
use source::{Freshness, Http, Origin};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(clap::Args, Debug)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
    /// List the registry's agents: verified first, with where each resolves and updates.
    List {
        /// Fetch the registry now instead of using a cache younger than 6 hours.
        #[arg(long)]
        refresh: bool,
    },
    /// Install agents (an alias such as `claude`, or a registry id), checksum-verified.
    Install {
        #[arg(required = true, value_name = "AGENT")]
        agents: Vec<String>,
    },
    /// Move installed agents to the registry's current version (all of them by default).
    Update {
        #[arg(value_name = "AGENT", conflicts_with = "all")]
        agent: Option<String>,
        /// Update every installed agent (the default when no agent is named).
        #[arg(long)]
        all: bool,
    },
    /// Remove an installed agent (versions a running agent uses stay until it stops).
    Remove {
        #[arg(value_name = "AGENT")]
        agent: String,
    },
}

/// Everything the commands touch, injectable for tests.
pub struct Env<'a> {
    pub agents_dir: PathBuf,
    pub cache: Option<PathBuf>,
    pub http: &'a dyn Http,
    pub tools: &'a dyn install::Tools,
    pub platforms: Vec<&'static str>,
    pub path: Option<std::ffi::OsString>,
    pub url: String,
}

pub fn run(args: &Args) -> Result<ExitCode> {
    let agents_dir =
        acp_agents::agents_dir().context("HOME is not set; koi has no agents folder")?;
    let env = Env {
        agents_dir,
        cache: source::cache_path(),
        http: &source::Curl,
        tools: &install::RealTools,
        platforms: registry::current_platforms(),
        path: std::env::var_os("PATH"),
        url: REGISTRY_URL.to_string(),
    };
    let mut out = std::io::stdout();
    match &args.command {
        Command::List { refresh } => list(&env, *refresh, &mut out),
        Command::Install { agents } => install_all(&env, agents, &mut out),
        Command::Update { agent, all: _ } => update(&env, agent.as_deref(), &mut out),
        Command::Remove { agent } => remove(&env, agent, &mut out),
    }
}

fn known(name: &str) -> Result<Known> {
    acp_agents::lookup(name).with_context(|| {
        format!(
            "`{name}` is not an agent name: use claude, codex, cursor, opencode, antigravity, or \
             an id from `koi agents list`"
        )
    })
}

fn load(env: &Env, freshness: Freshness, out: &mut dyn std::io::Write) -> Result<Registry> {
    let (reg, origin) = source::load(env.http, &env.url, env.cache.as_deref(), freshness)?;
    match origin {
        Origin::Network => {}
        Origin::Cache(age, None) => writeln!(
            out,
            "· registry: cached {} ago (`koi agents list --refresh` fetches it now)",
            human(age)
        )?,
        Origin::Cache(age, Some(why)) => writeln!(
            out,
            "⚠ registry: offline ({why}); using the copy cached {} ago",
            human(age)
        )?,
    }
    Ok(reg)
}

fn human(d: std::time::Duration) -> String {
    let s = d.as_secs();
    match s {
        0..=119 => format!("{s}s"),
        120..=7199 => format!("{}m", s / 60),
        7200..=172_799 => format!("{}h", s / 3600),
        _ => format!("{}d", s / 86_400),
    }
}

/// `koi agents list`.
pub fn list(env: &Env, refresh: bool, out: &mut dyn std::io::Write) -> Result<ExitCode> {
    let freshness = if refresh {
        Freshness::Fresh
    } else {
        Freshness::Cached
    };
    let reg = load(env, freshness, out)?;
    writeln!(out, "Verified agents (koi tests these):")?;
    for alias in ALIASES {
        let entry = reg.get(alias.registry_id);
        let version = entry.map_or("—", |a| a.version.as_str());
        let status = status(env, &reg, alias.alias);
        writeln!(
            out,
            "  {:<12} {:<16} {:<11} {status}",
            alias.alias, alias.registry_id, version
        )?;
    }
    let others: Vec<_> = reg
        .agents
        .iter()
        .filter(|a| !ALIASES.iter().any(|al| al.registry_id == a.id))
        .collect();
    if !others.is_empty() {
        writeln!(
            out,
            "\nUnverified agents (in the registry, not tested by koi; install by id):"
        )?;
        for a in others {
            let kinds = dist_kinds(a);
            let status = status(env, &reg, &a.id);
            writeln!(
                out,
                "  {:<22} {:<11} {:<10} {status}",
                a.id, a.version, kinds
            )?;
        }
    }
    writeln!(
        out,
        "\nInstall with `koi agents install <name>`. Agents live in {}.",
        env.agents_dir.display()
    )?;
    Ok(ExitCode::SUCCESS)
}

fn dist_kinds(a: &registry::RegistryAgent) -> String {
    let mut k = Vec::new();
    if !a.distribution.binary.is_empty() {
        k.push("binary");
    }
    if a.distribution.npx.is_some() {
        k.push("npx");
    }
    if a.distribution.uvx.is_some() {
        k.push("uvx");
    }
    k.join("+")
}

/// Where `name` resolves today, plus update and checksum notes.
fn status(env: &Env, reg: &Registry, name: &str) -> String {
    match acp_agents::resolve(name, env.path.as_deref(), Some(&env.agents_dir)) {
        Ok(r) => match &r.source {
            Source::Path => format!("on PATH: {} (wins)", r.program.display()),
            Source::Registry(rec) => match acp_agents::update_available(reg, rec) {
                Some(v) => format!(
                    "installed {} · update available: {v} → koi agents update {}",
                    rec.version,
                    r.known.short()
                ),
                None => format!("installed {}", rec.version),
            },
        },
        Err(acp_agents::NotInstalled::Broken(..)) => "broken install → reinstall".into(),
        Err(_) => {
            let checksum_note = reg
                .get(acp_agents::lookup(name).map_or(name, |k| match k.alias {
                    Some(a) => a.registry_id,
                    None => name,
                }))
                .and_then(|a| {
                    let target = env
                        .platforms
                        .iter()
                        .find_map(|p| a.distribution.binary.get(*p));
                    match target {
                        Some(t)
                            if t.sha256.is_none()
                                && source::github_release_asset(&t.archive).is_none()
                                && a.distribution.npx.is_none() =>
                        {
                            Some(" (no checksum published: koi will refuse to install it)")
                        }
                        None if a.distribution.npx.is_none() && a.distribution.uvx.is_some() => {
                            Some(" (uvx only: not installable by koi yet)")
                        }
                        None if a.distribution.npx.is_none() => {
                            Some(" (no build for this platform)")
                        }
                        _ => None,
                    }
                })
                .unwrap_or("");
            format!("not installed{checksum_note}")
        }
    }
}

/// `koi agents install <names…>`.
pub fn install_all(env: &Env, names: &[String], out: &mut dyn std::io::Write) -> Result<ExitCode> {
    let wanted: Vec<Known> = names.iter().map(|n| known(n)).collect::<Result<_>>()?;
    let reg = load(env, Freshness::Fresh, out)?;
    let mut failed = false;
    for k in wanted {
        if let Err(e) = install_one(env, &reg, &k, out) {
            writeln!(out, "✗ {}: {e:#}", k.requested)?;
            failed = true;
        }
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn install_one(env: &Env, reg: &Registry, k: &Known, out: &mut dyn std::io::Write) -> Result<()> {
    if let Ok(Some(rec)) = acp_agents::read_record(&env.agents_dir, &k.id) {
        if reg.get(&k.id).is_some_and(|a| a.version == rec.version) {
            writeln!(
                out,
                "✓ {} {} is already installed ({})",
                rec.id,
                rec.version,
                rec.command.display()
            )?;
            return Ok(());
        }
    }
    let plan = install::plan(k, reg, &env.platforms, env.http)?;
    writeln!(out, "▸ installing {}", plan.describe().join("\n"))?;
    let rec = install::execute(&plan, &env.agents_dir, env.http, env.tools)?;
    let check = rec
        .checksum
        .as_ref()
        .map(|c| format!("{} verified", c.algorithm))
        .unwrap_or_default();
    writeln!(
        out,
        "✓ {} {} installed ({check}) → {}",
        rec.id,
        rec.version,
        rec.command.display()
    )?;
    report_cleanup(env, &rec.id, Some(&rec.dir), out)?;
    if let Ok(r) = acp_agents::resolve(&k.requested, env.path.as_deref(), Some(&env.agents_dir)) {
        if r.source == Source::Path {
            writeln!(
                out,
                "· note: {} on PATH still wins over this install for `{}`",
                r.program.display(),
                k.short()
            )?;
        }
    }
    Ok(())
}

fn report_cleanup(
    env: &Env,
    id: &str,
    keep: Option<&str>,
    out: &mut dyn std::io::Write,
) -> Result<()> {
    for c in install::cleanup(&env.agents_dir, id, keep)? {
        match c {
            install::Cleaned::Removed(v) => writeln!(out, "· removed old version {id}/{v}")?,
            install::Cleaned::KeptInUse(v) => writeln!(
                out,
                "· kept {id}/{v}: a running agent uses it (a later install or update removes it)"
            )?,
        }
    }
    Ok(())
}

/// `koi agents update [<name>|--all]`.
pub fn update(env: &Env, name: Option<&str>, out: &mut dyn std::io::Write) -> Result<ExitCode> {
    let targets: Vec<String> = match name {
        Some(n) => {
            let k = known(n)?;
            if acp_agents::read_record(&env.agents_dir, &k.id)
                .ok()
                .flatten()
                .is_none()
            {
                bail!(
                    "`{n}` is not installed by koi; run `{}`",
                    acp_agents::install_command(n)
                );
            }
            vec![k.id]
        }
        None => acp_agents::installed(&env.agents_dir)
            .into_iter()
            .map(|r| r.id)
            .collect(),
    };
    if targets.is_empty() {
        writeln!(out, "· no agents installed by koi (see `koi agents list`)")?;
        return Ok(ExitCode::SUCCESS);
    }
    let reg = load(env, Freshness::Fresh, out)?;
    let mut failed = false;
    for id in targets {
        let Ok(Some(rec)) = acp_agents::read_record(&env.agents_dir, &id) else {
            continue;
        };
        match acp_agents::update_available(&reg, &rec) {
            None => writeln!(out, "✓ {id} {} is current", rec.version)?,
            Some(v) => {
                writeln!(out, "▸ {id} {} → {v}", rec.version)?;
                let k = known(&id)?;
                if let Err(e) = install_one(env, &reg, &k, out) {
                    writeln!(out, "✗ {id}: {e:#} ({} stays installed)", rec.version)?;
                    failed = true;
                }
            }
        }
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// `koi agents remove <name>`.
pub fn remove(env: &Env, name: &str, out: &mut dyn std::io::Write) -> Result<ExitCode> {
    let k = known(name)?;
    match install::remove(&env.agents_dir, &k.id)? {
        None => writeln!(out, "· `{name}` is not installed by koi")?,
        Some((rec, cleaned)) => {
            let version = rec.map(|r| format!(" {}", r.version)).unwrap_or_default();
            writeln!(out, "✓ removed {}{version}", k.id)?;
            for c in cleaned {
                if let install::Cleaned::KeptInUse(v) = c {
                    writeln!(
                        out,
                        "· kept {}/{v}: a running agent uses it; run `koi agents remove {name}` again later",
                        k.id
                    )?;
                }
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// The agents koi reports on: every verified alias, then the other installed ones.
pub fn reported_names(agents_dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = ALIASES.iter().map(|a| a.alias.to_string()).collect();
    for r in acp_agents::installed(agents_dir) {
        if !ALIASES.iter().any(|a| a.registry_id == r.id) {
            names.push(r.id);
        }
    }
    names
}

/// One line per verified alias and installed agent for `koi doctor`: where it resolves, its
/// version, verified or not, and updates from the cached registry (no network).
pub fn doctor_lines(agents_dir: &Path, path: Option<&std::ffi::OsStr>) -> Vec<(bool, String)> {
    let reg = acp_agents::cached_registry();
    let mut lines = Vec::new();
    for name in reported_names(agents_dir) {
        let line = match acp_agents::resolve(&name, path, Some(agents_dir)) {
            Ok(r) => {
                let trust = if r.known.verified() {
                    "verified"
                } else {
                    "unverified"
                };
                match &r.source {
                    Source::Path => (
                        true,
                        format!("{name}: {} (PATH, {trust})", r.program.display()),
                    ),
                    Source::Registry(rec) => {
                        let update = reg
                            .as_ref()
                            .and_then(|g| acp_agents::update_available(g, rec))
                            .map(|v| {
                                format!(
                                    " · update available: {v} → koi agents update {}",
                                    r.known.short()
                                )
                            })
                            .unwrap_or_default();
                        (
                            update.is_empty(),
                            format!(
                                "{name}: {} {} (registry install, {trust}, {}){update}",
                                rec.id,
                                rec.version,
                                acp_agents::date(rec.installed_at)
                            ),
                        )
                    }
                }
            }
            Err(acp_agents::NotInstalled::Broken(_, why)) => (
                false,
                format!("{name}: broken install ({why}) → koi agents install {name}"),
            ),
            Err(_) => (
                true,
                format!("{name}: not installed (`koi agents install {name}`)"),
            ),
        };
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::source::tests::FakeHttp;
    use super::*;

    const FIXTURE: &[u8] = include_bytes!("../../../koi-shared/tests/fixtures/registry.json");

    fn env<'a>(tmp: &Path, http: &'a FakeHttp, tools: &'a dyn install::Tools) -> Env<'a> {
        Env {
            agents_dir: tmp.join("agents"),
            cache: Some(tmp.join("cache/acp-registry.json")),
            http,
            tools,
            platforms: vec!["darwin-aarch64"],
            path: Some(tmp.join("bin").into_os_string()),
            url: "https://registry.test/registry.json".into(),
        }
    }

    struct NoTools;
    impl install::Tools for NoTools {
        fn npm_install(&self, _: &Path, _: &str) -> Result<()> {
            bail!("no npm in tests")
        }
    }

    #[test]
    fn list_labels_verified_and_unverified_and_install_hints() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::with(&[("https://registry.test/registry.json", FIXTURE.to_vec())]);
        let e = env(tmp.path(), &http, &NoTools);
        let mut out = Vec::new();
        let _ = list(&e, false, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        let verified = text.find("Verified agents").unwrap();
        let unverified = text.find("Unverified agents").unwrap();
        assert!(verified < unverified, "{text}");
        for alias in ["claude", "codex", "cursor", "opencode", "antigravity"] {
            let at = text.find(&format!("  {alias} ")).unwrap();
            assert!(at < unverified, "{alias} is listed as verified\n{text}");
        }
        assert!(text[unverified..].contains("goose"), "{text}");
        assert!(text[unverified..].contains("fast-agent"), "{text}");
        assert!(
            text.contains("no checksum published: koi will refuse to install it"),
            "cursor's missing checksum is said up front\n{text}"
        );
        assert!(text.contains("uvx only"), "{text}");
    }

    #[test]
    fn install_refuses_an_unknown_name_before_any_request() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::default();
        let e = env(tmp.path(), &http, &NoTools);
        assert!(install_all(&e, &["$(id)".into()], &mut Vec::new()).is_err());
        assert!(http.requests().is_empty());
    }

    #[test]
    fn doctor_lines_show_resolution_without_the_network() {
        let tmp = tempfile::tempdir().unwrap();
        let lines = doctor_lines(&tmp.path().join("agents"), None);
        let text: Vec<String> = lines.iter().map(|(_, l)| l.clone()).collect();
        assert!(text[0].contains("claude: not installed (`koi agents install claude`)"));
        assert_eq!(lines.len(), 5);
    }
}
