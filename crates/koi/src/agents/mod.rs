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

use crate::panel::{self, said, Mark, Printer, Row, Section};
use crate::setup::tilde;
use crate::ui::{mute, span, warn};
use anyhow::{bail, Context, Result};
use koi_shared::acp_agents::{self, Known, Source, ALIASES};
use koi_shared::agents::Homes;
use koi_shared::registry::{self, Registry, REGISTRY_URL};
use ratatui::text::Line;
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
    /// The user's home, to show paths under `~`.
    pub homes: Option<Homes>,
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
        homes: Homes::from_env(),
    };
    let mut stdout = std::io::stdout();
    let mut out = Printer::stdout(&mut stdout);
    let code = match &args.command {
        Command::List { refresh } => list(&env, *refresh, &mut out),
        Command::Install { agents } => install_all(&env, agents, &mut out),
        Command::Update { agent, all: _ } => update(&env, agent.as_deref(), &mut out),
        Command::Remove { agent } => remove(&env, agent, &mut out),
    }?;
    out.line(Line::default())?;
    Ok(code)
}

fn known(name: &str) -> Result<Known> {
    acp_agents::lookup(name).with_context(|| {
        format!(
            "`{name}` is not an agent name: use claude, codex, cursor, opencode, antigravity, or \
             an id from `koi agents list`"
        )
    })
}

/// A path as the reports show it: under `~` when it is in the user's home.
fn shown(env: &Env, path: &Path) -> String {
    match &env.homes {
        Some(homes) => tilde(path, homes),
        None => path.display().to_string(),
    }
}

/// Loads the registry under a spinner and says so when it is a cached copy.
fn load(env: &Env, freshness: Freshness, out: &mut Printer) -> Result<Registry> {
    let (reg, origin) = out.spin("reading the ACP registry", || {
        source::load(env.http, &env.url, env.cache.as_deref(), freshness)
    })?;
    match origin {
        Origin::Network => {}
        Origin::Cache(age, None) => out.lines(vec![
            Line::default(),
            Line::from(span(
                format!(
                    "  registry cached {} ago · koi agents list --refresh fetches it now",
                    human(age)
                ),
                mute(),
            )),
        ])?,
        Origin::Cache(age, Some(why)) => out.lines(vec![
            Line::default(),
            Line::from(span(
                format!(
                    "  ⚠ registry offline ({why}); using the copy cached {} ago",
                    human(age)
                ),
                warn(),
            )),
        ])?,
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
pub fn list(env: &Env, refresh: bool, out: &mut Printer) -> Result<ExitCode> {
    out.header("agents")?;
    let freshness = if refresh {
        Freshness::Fresh
    } else {
        Freshness::Cached
    };
    let reg = load(env, freshness, out)?;
    let mut updates = 0;
    let mut row = |name: &str, version: &str, kinds: Option<String>| {
        let (mark, place, note) = state(env, &reg, name);
        updates += usize::from(mark == Mark::Behind);
        let note = match kinds {
            Some(kinds) if note.is_empty() => kinds,
            Some(kinds) => format!("{kinds} · {note}"),
            None => note,
        };
        Row::new(mark, name, version, place, note)
    };
    let mut sections = vec![Section {
        title: "Verified",
        hint: "koi tests these",
        rows: ALIASES
            .iter()
            .map(|alias| {
                let version = reg
                    .get(alias.registry_id)
                    .map_or("—", |a| a.version.as_str());
                row(alias.alias, version, None)
            })
            .collect(),
    }];
    let others: Vec<Row> = reg
        .agents
        .iter()
        .filter(|a| !ALIASES.iter().any(|al| al.registry_id == a.id))
        .map(|a| row(&a.id, &a.version, Some(dist_kinds(a))))
        .collect();
    if !others.is_empty() {
        sections.push(Section {
            title: "Unverified",
            hint: "in the registry, not tested by koi · install by id",
            rows: others,
        });
    }
    out.lines(panel::section_lines(&sections, out.width()))?;

    let mut steps = Vec::new();
    if updates > 0 {
        steps.push((
            "koi agents update".to_string(),
            format!(
                "{updates} installed agent{} a newer version",
                if updates == 1 { " has" } else { "s have" }
            ),
        ));
    }
    steps.push((
        "koi agents install <name>".to_string(),
        format!("checksum-verified, into {}", shown(env, &env.agents_dir)),
    ));
    out.line(Line::default())?;
    out.lines(panel::next_lines("Next", &steps))?;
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

/// Where `name` resolves today: the mark, the state in a few words, and a note about an update
/// or about why koi cannot install it.
fn state(env: &Env, reg: &Registry, name: &str) -> (Mark, String, String) {
    match acp_agents::resolve(name, env.path.as_deref(), Some(&env.agents_dir)) {
        Ok(r) => match &r.source {
            Source::Path => (Mark::Good, "on PATH, wins".into(), shown(env, &r.program)),
            Source::Registry(rec) => match acp_agents::update_available(reg, rec) {
                Some(_) => (
                    Mark::Behind,
                    format!("installed {}", rec.version),
                    format!("update available · koi agents update {}", r.known.short()),
                ),
                None => (Mark::Good, "installed".into(), "current".into()),
            },
        },
        Err(acp_agents::NotInstalled::Broken(..)) => (
            Mark::Bad,
            "broken install".into(),
            acp_agents::install_command(name),
        ),
        Err(_) => {
            let caveat = reg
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
                            Some("no checksum published: koi will refuse to install it")
                        }
                        None if a.distribution.npx.is_none() && a.distribution.uvx.is_some() => {
                            Some("uvx only: not installable by koi yet")
                        }
                        None if a.distribution.npx.is_none() => Some("no build for this platform"),
                        _ => None,
                    }
                })
                .unwrap_or("");
            (Mark::Absent, "not installed".into(), caveat.into())
        }
    }
}

/// `koi agents install <names…>`.
pub fn install_all(env: &Env, names: &[String], out: &mut Printer) -> Result<ExitCode> {
    let wanted: Vec<Known> = names.iter().map(|n| known(n)).collect::<Result<_>>()?;
    out.header("agents install")?;
    let reg = load(env, Freshness::Fresh, out)?;
    let mut failed = false;
    for k in wanted {
        out.line(Line::default())?;
        if let Err(e) = install_one(env, &reg, &k, out) {
            out.line(said(Mark::Bad, k.requested.clone(), format!("{e:#}")))?;
            failed = true;
        }
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn install_one(env: &Env, reg: &Registry, k: &Known, out: &mut Printer) -> Result<()> {
    if let Ok(Some(rec)) = acp_agents::read_record(&env.agents_dir, &k.id) {
        if reg.get(&k.id).is_some_and(|a| a.version == rec.version) {
            out.line(said(
                Mark::Good,
                format!("{} {}", rec.id, rec.version),
                format!("already installed · {}", shown(env, &rec.command)),
            ))?;
            return Ok(());
        }
    }
    let plan = install::plan(k, reg, &env.platforms, env.http)?;
    // What is about to be downloaded, from where, and the checksum it must match.
    let described = plan.describe();
    let mut told = vec![Line::from(vec![
        span("  ▸ ", crate::ui::accent()),
        span(described[0].clone(), crate::ui::bold()),
    ])];
    told.extend(
        described[1..]
            .iter()
            .map(|detail| Line::from(span(format!("  {detail}"), mute()))),
    );
    out.lines(told)?;
    let rec = out.spin(&format!("installing {}", plan.agent.id), || {
        install::execute(&plan, &env.agents_dir, env.http, env.tools)
    })?;
    let check = rec
        .checksum
        .as_ref()
        .map(|c| format!("{} verified · ", c.algorithm))
        .unwrap_or_default();
    out.line(said(
        Mark::Good,
        format!("{} {} installed", rec.id, rec.version),
        format!("{check}{}", shown(env, &rec.command)),
    ))?;
    report_cleanup(env, &rec.id, Some(&rec.dir), out)?;
    if let Ok(r) = acp_agents::resolve(&k.requested, env.path.as_deref(), Some(&env.agents_dir)) {
        if r.source == Source::Path {
            out.line(said(
                Mark::Warn,
                format!("{} on PATH still wins", shown(env, &r.program)),
                format!("over this install for `{}`", k.short()),
            ))?;
        }
    }
    Ok(())
}

fn report_cleanup(env: &Env, id: &str, keep: Option<&str>, out: &mut Printer) -> Result<()> {
    for c in install::cleanup(&env.agents_dir, id, keep)? {
        out.line(match c {
            install::Cleaned::Removed(v) => {
                said(Mark::Absent, format!("removed old version {id}/{v}"), "")
            }
            install::Cleaned::KeptInUse(v) => said(
                Mark::Absent,
                format!("kept {id}/{v}"),
                "a running agent uses it; a later install or update removes it",
            ),
        })?;
    }
    Ok(())
}

/// `koi agents update [<name>|--all]`.
pub fn update(env: &Env, name: Option<&str>, out: &mut Printer) -> Result<ExitCode> {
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
    out.header("agents update")?;
    if targets.is_empty() {
        out.lines(vec![
            Line::default(),
            said(
                Mark::Absent,
                "no agents installed by koi",
                "koi agents list shows what there is",
            ),
        ])?;
        return Ok(ExitCode::SUCCESS);
    }
    let reg = load(env, Freshness::Fresh, out)?;
    out.line(Line::default())?;
    let mut failed = false;
    for id in targets {
        let Ok(Some(rec)) = acp_agents::read_record(&env.agents_dir, &id) else {
            continue;
        };
        match acp_agents::update_available(&reg, &rec) {
            None => out.line(said(Mark::Good, format!("{id} {}", rec.version), "current"))?,
            Some(v) => {
                out.line(said(
                    Mark::Behind,
                    format!("{id} {} → {v}", rec.version),
                    "",
                ))?;
                let k = known(&id)?;
                if let Err(e) = install_one(env, &reg, &k, out) {
                    out.line(said(
                        Mark::Bad,
                        id.clone(),
                        format!("{e:#} ({} stays installed)", rec.version),
                    ))?;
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
pub fn remove(env: &Env, name: &str, out: &mut Printer) -> Result<ExitCode> {
    let k = known(name)?;
    out.header("agents remove")?;
    out.line(Line::default())?;
    match install::remove(&env.agents_dir, &k.id)? {
        None => out.line(said(
            Mark::Absent,
            format!("{name} is not installed by koi"),
            "",
        ))?,
        Some((rec, cleaned)) => {
            let version = rec.map(|r| format!(" {}", r.version)).unwrap_or_default();
            out.line(said(Mark::Good, format!("removed {}{version}", k.id), ""))?;
            for c in cleaned {
                if let install::Cleaned::KeptInUse(v) = c {
                    out.line(said(
                        Mark::Absent,
                        format!("kept {}/{v}", k.id),
                        format!(
                            "a running agent uses it; run koi agents remove {name} again later"
                        ),
                    ))?;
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

/// One row per verified alias and installed agent for `koi doctor`, with the command that
/// fixes it and why: where it resolves, its version, verified or not, and updates from the
/// cached registry (no network).
pub fn doctor_rows(
    agents_dir: &Path,
    path: Option<&std::ffi::OsStr>,
    homes: &Homes,
) -> Vec<(Row, Option<(String, String)>)> {
    let reg = acp_agents::cached_registry();
    let mut rows = Vec::new();
    for name in reported_names(agents_dir) {
        rows.push(match acp_agents::resolve(&name, path, Some(agents_dir)) {
            Ok(r) => {
                let trust = if r.known.verified() {
                    "verified"
                } else {
                    "unverified"
                };
                match &r.source {
                    Source::Path => (
                        Row::new(
                            Mark::Good,
                            name,
                            "—",
                            "on PATH",
                            format!("{trust} · {}", tilde(&r.program, homes)),
                        ),
                        None,
                    ),
                    Source::Registry(rec) => {
                        let installed =
                            format!("{trust} · installed {}", acp_agents::date(rec.installed_at));
                        match reg
                            .as_ref()
                            .and_then(|g| acp_agents::update_available(g, rec))
                        {
                            Some(v) => {
                                let short = r.known.short().to_string();
                                (
                                    Row::new(
                                        Mark::Behind,
                                        name,
                                        rec.version.clone(),
                                        format!("{v} available"),
                                        installed,
                                    ),
                                    Some((
                                        format!("koi agents update {short}"),
                                        format!("{short} has a newer version"),
                                    )),
                                )
                            }
                            None => (
                                Row::new(
                                    Mark::Good,
                                    name,
                                    rec.version.clone(),
                                    "koi agents",
                                    installed,
                                ),
                                None,
                            ),
                        }
                    }
                }
            }
            Err(acp_agents::NotInstalled::Broken(_, why)) => {
                let command = format!("koi agents install {name}");
                let reason = format!("the {name} install is broken");
                (
                    Row::new(Mark::Warn, name, "—", "broken install", why.to_string()),
                    Some((command, reason)),
                )
            }
            Err(_) => {
                let command = format!("koi agents install {name}");
                (
                    Row::new(Mark::Absent, name, "—", "not installed", command),
                    None,
                )
            }
        });
    }
    rows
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
            homes: Some(Homes::at(tmp)),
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
        let _ = list(&e, false, &mut Printer::plain(&mut out)).unwrap();
        let text = String::from_utf8(out).unwrap();
        let verified = text.find("  Verified  koi tests these").unwrap();
        let unverified = text
            .find("  Unverified  in the registry, not tested by koi")
            .unwrap();
        assert!(verified < unverified, "{text}");
        for alias in ["claude", "codex", "cursor", "opencode", "antigravity"] {
            let at = text.find(&format!("    · {alias} ")).unwrap();
            assert!(at < unverified, "{alias} is listed as verified\n{text}");
        }
        assert!(text[unverified..].contains("· goose"), "{text}");
        assert!(text[unverified..].contains("· fast-agent"), "{text}");
        assert!(
            text.contains("no checksum published: koi will refuse to install it"),
            "cursor's missing checksum is said up front\n{text}"
        );
        assert!(text.contains("uvx · uvx only"), "{text}");
        assert!(
            text.contains("  Next  koi agents install <name>   checksum-verified, into ~/agents"),
            "{text}"
        );
        assert!(!text.contains('\x1b'), "plain text away from a terminal");
    }

    #[test]
    fn install_refuses_an_unknown_name_before_any_request() {
        let tmp = tempfile::tempdir().unwrap();
        let http = FakeHttp::default();
        let e = env(tmp.path(), &http, &NoTools);
        let mut out = Vec::new();
        assert!(install_all(&e, &["$(id)".into()], &mut Printer::plain(&mut out)).is_err());
        assert!(out.is_empty(), "nothing is printed for a name koi refuses");
        assert!(http.requests().is_empty());
    }

    #[test]
    fn install_update_and_remove_say_what_they_did() {
        use sha2::{Digest, Sha256};
        let tmp = tempfile::tempdir().unwrap();
        let archive = archive::tests::tar_gz(&[
            ("bin/", tar::EntryType::Directory, b""),
            ("bin/agent", tar::EntryType::Regular, b"#!/bin/sh\n"),
        ]);
        let sha: String = Sha256::digest(&archive)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let url = "https://example.com/goose.tar.gz";
        let registry = serde_json::json!({"version": "1.0.0", "agents": [{
            "id": "goose", "name": "Goose", "version": "1.0.0", "description": "test",
            "distribution": {"binary": {"darwin-aarch64": {
                "archive": url, "cmd": "./bin/agent", "args": ["acp"], "sha256": sha
            }}}
        }]});
        let http = FakeHttp::with(&[
            (
                "https://registry.test/registry.json",
                serde_json::to_vec(&registry).unwrap(),
            ),
            (url, archive),
        ]);
        let e = env(tmp.path(), &http, &NoTools);
        let run = |command: &dyn Fn(&mut Printer) -> Result<ExitCode>| {
            let mut out = Vec::new();
            let code = command(&mut Printer::plain(&mut out)).unwrap();
            assert_eq!(code, ExitCode::SUCCESS);
            String::from_utf8(out).unwrap()
        };

        let text = run(&|out| install_all(&e, &["goose".into()], out));
        assert!(text.contains("agents install\n"), "{text}");
        assert!(
            text.contains("  ▸ Goose 1.0.0 (goose, unverified"),
            "{text}"
        );
        assert!(text.contains(&format!("sha256:   {sha}")), "{text}");
        assert!(
            text.contains(
                "  ✓ goose 1.0.0 installed  sha256 verified · ~/agents/goose/v_1.0.0/bin/agent"
            ),
            "{text}"
        );
        let text = run(&|out| install_all(&e, &["goose".into()], out));
        assert!(
            text.contains("  ✓ goose 1.0.0  already installed · ~/agents"),
            "{text}"
        );
        let text = run(&|out| update(&e, None, out));
        assert!(text.contains("  ✓ goose 1.0.0  current"), "{text}");
        let text = run(&|out| remove(&e, "goose", out));
        assert!(text.contains("  ✓ removed goose 1.0.0"), "{text}");
        let text = run(&|out| remove(&e, "goose", out));
        assert!(text.contains("  · goose is not installed by koi"), "{text}");
    }

    #[test]
    fn doctor_rows_show_resolution_without_the_network() {
        let tmp = tempfile::tempdir().unwrap();
        let rows = doctor_rows(&tmp.path().join("agents"), None, &Homes::at(tmp.path()));
        assert_eq!(rows.len(), 5);
        let (row, fix) = &rows[0];
        assert_eq!(
            (
                row.mark,
                row.name.as_str(),
                row.place.as_str(),
                row.note.as_str()
            ),
            (
                Mark::Absent,
                "claude",
                "not installed",
                "koi agents install claude"
            )
        );
        assert!(fix.is_none(), "an agent that is not installed is no fault");
    }
}
