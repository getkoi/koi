//! `koi setup`: pick coding agents and skills, install them at this koi's version, and
//! optionally install yokai from the same release. `--yes` and flags make it non-interactive.

use crate::{skills, yokai, VERSION};
use anyhow::{bail, Result};
use inquire::{Confirm, MultiSelect, Select};
use koi_shared::agents::{self, Agent, Homes};
use std::io::IsTerminal;
use std::path::Path;
use std::process::{Command, ExitCode};

#[derive(clap::Args, Debug)]
pub struct Args {
    /// Accept the defaults without prompting: detected agents, junji plus the yokai helper skill,
    /// skills from the release archive, and yokai.
    #[arg(short, long)]
    yes: bool,
    /// Agent to install skills for (repeatable): claude, codex, cursor, opencode, gemini.
    #[arg(long = "agent", value_name = "AGENT", value_parser = parse_agent)]
    agents: Vec<String>,
    /// Skip the optional yokai helper skill (junji is always installed).
    #[arg(long)]
    no_helper_skill: bool,
    /// Do not install the yokai driver.
    #[arg(long)]
    no_yokai: bool,
    /// Where skills come from: the release archive (default) or `npx skills add`.
    #[arg(long, value_enum)]
    source: Option<Source>,
    /// Skills archive to copy from, a path or URL [default: this release's koi-skills.tar.gz].
    #[arg(long, value_name = "PATH|URL")]
    skills_archive: Option<String>,
    /// Only re-copy koi-installed skills whose version differs from this koi (`koi update` runs it).
    #[arg(long, conflicts_with_all = ["yes", "agents", "no_helper_skill", "no_yokai", "source"])]
    sync: bool,
}

#[derive(clap::ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Copy from koi-skills.tar.gz of this koi's release.
    Archive,
    /// Run `npx skills add getkoi/koi` (needs Node; follows the repository's default branch).
    Npx,
}

fn parse_agent(id: &str) -> Result<String, String> {
    match agents::agent(id) {
        Some(agent) => Ok(agent.id.to_string()),
        None => Err(format!(
            "unknown agent `{id}` (known: {})",
            agents::AGENTS.map(|a| a.id).join(", ")
        )),
    }
}

/// What setup will do.
#[derive(Debug)]
struct Plan {
    agents: Vec<Agent>,
    helper: bool,
    source: Source,
    yokai: bool,
}

pub fn run(args: &Args) -> Result<ExitCode> {
    let homes = crate::homes()?;
    let location = skills::archive_location(args.skills_archive.as_deref());
    if args.sync {
        if skills::installed_copies(&homes).is_empty() {
            println!("{}", nothing_to_sync(&homes));
            return Ok(ExitCode::SUCCESS);
        }
        let refreshed = skills::sync(&homes, &location)?;
        if refreshed.is_empty() {
            println!("✓ installed koi skills already match koi {VERSION}");
        }
        for path in refreshed {
            println!("✓ refreshed {} to {VERSION}", tilde(&path, &homes));
        }
        return Ok(ExitCode::SUCCESS);
    }
    let path_var = std::env::var_os("PATH");
    let detected: Vec<Agent> = agents::AGENTS
        .into_iter()
        .filter(|a| a.detected(&homes, path_var.as_deref()))
        .collect();
    let npx = agents::which("npx", path_var.as_deref()).is_some();
    let installed_yokai = yokai::find().and_then(|p| yokai::version(&p).map(|v| (p, v)));
    let yokai_current = installed_yokai.as_ref().is_some_and(|(_, v)| v == VERSION);

    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let plan = if args.yes {
        let chosen = if args.agents.is_empty() {
            detected.clone()
        } else {
            chosen_agents(&args.agents)
        };
        if chosen.is_empty() {
            bail!("{}", no_agent_detected(&homes));
        }
        Plan {
            agents: chosen,
            helper: !args.no_helper_skill,
            source: args.source.unwrap_or(Source::Archive),
            yokai: !args.no_yokai && !yokai_current,
        }
    } else if !interactive {
        bail!("`koi setup` needs a terminal to ask questions; rerun with --yes (and --agent …) to accept the defaults");
    } else {
        if crate::no_color() {
            inquire::set_global_render_config(inquire::ui::RenderConfig::empty());
        }
        println!("koi {VERSION} setup\n");
        match ask(args, &detected, npx, &installed_yokai, &homes)? {
            Some(plan) => plan,
            None => {
                println!("No changes made.");
                return Ok(ExitCode::SUCCESS);
            }
        }
    };
    if plan.source == Source::Npx && !npx {
        bail!("npx is not on PATH; install Node or use the release archive (--source archive)");
    }

    match plan.source {
        Source::Archive => {
            println!("▸ skills from {location}");
            let unpacked = skills::unpack(&location)?;
            let mut done = Vec::new();
            for agent in &plan.agents {
                let dir = agent.install_dir(&homes);
                for skill in selected_skills(plan.helper) {
                    let dest = dir.join(skill.name);
                    if !done.contains(&dest) {
                        skills::install(&unpacked.path(&skill), &dir, skill.name)?;
                        println!(
                            "✓ {} {VERSION} → {}  ({})",
                            skill.name,
                            tilde(&dest, &homes),
                            agent.name
                        );
                        done.push(dest);
                    }
                }
            }
        }
        Source::Npx => run_npx(&plan)?,
    }

    if plan.yokai {
        println!(
            "▸ installing yokai {VERSION} from {}",
            yokai::installer_url()
        );
        yokai::install()?;
    } else if let Some((path, version)) = &installed_yokai {
        println!("✓ yokai {version} at {}", tilde(path, &homes));
    }

    println!(
        "\nNext: open your coding agent in a project and run /junji begin (Codex: $junji begin).\n\
         Check everything with `koi doctor`; update later with `koi update`."
    );
    Ok(ExitCode::SUCCESS)
}

/// Why `--yes` found nothing to install for: the folders and programs detection looked for,
/// and how to name an agent instead. koi never installs for an agent nobody asked for.
fn no_agent_detected(homes: &Homes) -> String {
    let folders: Vec<String> = agents::AGENTS
        .iter()
        .map(|a| tilde(&a.config_dir(homes), homes))
        .collect();
    let programs: Vec<&str> = agents::AGENTS
        .iter()
        .flat_map(|a| a.programs.iter().copied())
        .collect();
    format!(
        "no coding agent detected: none of {} exists, and none of {} is on PATH.\n\
         Install your coding agent (or run it once so it creates its folder), or name the agents \
         to install for, for example:\n  \
         koi setup --agent claude\n  \
         koi setup --yes --agent claude --agent codex   # no questions\n\
         Known agents: {}.",
        folders.join(", "),
        programs.join(", "),
        agents::AGENTS.map(|a| a.id).join(", ")
    )
}

/// What `--sync` says when there is no koi-installed skill copy to refresh: either the skills
/// come from somewhere koi does not manage (a symlink, `npx skills`, a Claude Code plugin), or
/// there are none and `koi setup` installs them.
fn nothing_to_sync(homes: &Homes) -> String {
    // User-level folders only: the home doubles as the "project" so no checkout is searched.
    let elsewhere = agents::AGENTS.iter().find_map(|agent| {
        agents::ALL
            .iter()
            .find_map(|skill| agents::find(skill, agent.id, &homes.home, homes))
    });
    match elsewhere {
        Some(path) => format!(
            "· no koi-installed skill copies to re-sync; {} is managed outside koi \
             (a symlink, `npx skills` or a Claude Code plugin) — update it there, \
             or run `koi setup` to install koi's copies",
            tilde(&path, homes)
        ),
        None => "· no koi skills are installed — run `koi setup` to install them".to_string(),
    }
}

fn chosen_agents(ids: &[String]) -> Vec<Agent> {
    let mut chosen: Vec<Agent> = Vec::new();
    for agent in ids.iter().filter_map(|id| agents::agent(id)) {
        if !chosen.contains(&agent) {
            chosen.push(agent);
        }
    }
    chosen
}

fn selected_skills(helper: bool) -> Vec<agents::Skill> {
    agents::ALL
        .into_iter()
        .filter(|s| !s.optional || helper)
        .collect()
}

/// The interactive questions. None when the user declines at the end.
fn ask(
    args: &Args,
    detected: &[Agent],
    npx: bool,
    installed_yokai: &Option<(std::path::PathBuf, String)>,
    homes: &Homes,
) -> Result<Option<Plan>> {
    if detected.is_empty() {
        println!(
            "No coding agent detected (no {} folder, none on PATH).\n\
             Pick the agents you use; koi installs only for the ones you select.\n",
            agents::AGENTS
                .iter()
                .map(|a| tilde(&a.config_dir(homes), homes))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let labels: Vec<String> = agents::AGENTS
        .iter()
        .map(|a| {
            let state = if detected.contains(a) {
                "detected"
            } else {
                "not detected"
            };
            format!(
                "{} ({state}; skills in {})",
                a.name,
                tilde(&a.install_dir(homes), homes)
            )
        })
        .collect();
    let defaults: Vec<usize> = agents::AGENTS
        .iter()
        .enumerate()
        .filter(|(_, a)| {
            if args.agents.is_empty() {
                detected.contains(a)
            } else {
                args.agents.iter().any(|id| id == a.id)
            }
        })
        .map(|(i, _)| i)
        .collect();
    let picked = MultiSelect::new("Install the junji skill for which agents?", labels.clone())
        .with_default(&defaults)
        .with_validator(|chosen: &[inquire::list_option::ListOption<&String>]| {
            Ok(if chosen.is_empty() {
                inquire::validator::Validation::Invalid("pick at least one agent".into())
            } else {
                inquire::validator::Validation::Valid
            })
        })
        .prompt()?;
    let chosen: Vec<Agent> = picked
        .iter()
        .filter_map(|label| labels.iter().position(|l| l == label))
        .map(|i| agents::AGENTS[i])
        .collect();

    let helper = Confirm::new(
        "Also install the optional yokai helper skill? (sensors, tier assessment, sandbox images)",
    )
    .with_default(!args.no_helper_skill)
    .prompt()?;

    let source = match args.source {
        Some(source) => source,
        None if npx => {
            let archive = format!("koi release archive (skills {VERSION}, matches this koi)");
            let options = vec![
                archive.clone(),
                "npx skills add getkoi/koi (Node; follows the repository's default branch)"
                    .to_string(),
            ];
            if Select::new("Install skills from", options).prompt()? == archive {
                Source::Archive
            } else {
                Source::Npx
            }
        }
        None => Source::Archive,
    };

    let yokai = match installed_yokai {
        Some((path, version)) if version == VERSION => {
            println!(
                "yokai {version} is already installed at {}",
                tilde(path, homes)
            );
            false
        }
        _ if args.no_yokai => false,
        other => {
            let what = match other {
                Some((_, version)) => format!("Update yokai {version} to {VERSION}"),
                None => format!("Install yokai {VERSION}"),
            };
            Confirm::new(&format!(
                "{what}? (the driver that runs junji phases unattended)"
            ))
            .with_default(true)
            .prompt()?
        }
    };

    let plan = Plan {
        agents: chosen,
        helper,
        source,
        yokai,
    };
    println!("\nkoi will:");
    for agent in &plan.agents {
        let names: Vec<&str> = selected_skills(plan.helper)
            .iter()
            .map(|s| s.name)
            .collect();
        println!(
            "  • install {} for {} in {}",
            names.join(" + "),
            agent.name,
            tilde(&agent.install_dir(homes), homes)
        );
    }
    if plan.yokai {
        println!(
            "  • install yokai {VERSION} with {}",
            yokai::installer_url()
        );
    }
    if Confirm::new("Proceed?").with_default(true).prompt()? {
        Ok(Some(plan))
    } else {
        Ok(None)
    }
}

/// `npx skills add` agent names.
fn npx_agent(id: &str) -> &str {
    match id {
        "claude" => "claude-code",
        "gemini" => "gemini-cli",
        other => other,
    }
}

/// The `skills` CLI version `koi setup --source npx` runs: pinned, so `npx --yes` never
/// fetches whatever is newest (ADR-0073: no unpinned `npx` anywhere).
pub const SKILLS_CLI: &str = "skills@1.10.1";

fn run_npx(plan: &Plan) -> Result<()> {
    let mut cmd = Command::new("npx");
    cmd.args(["--yes", SKILLS_CLI, "add", "getkoi/koi"]);
    for skill in selected_skills(plan.helper) {
        cmd.args(["--skill", skill.name]);
    }
    cmd.args(["--global", "--yes"]);
    for agent in &plan.agents {
        cmd.args(["--agent", npx_agent(agent.id)]);
    }
    println!("▸ {cmd:?}");
    let status = cmd.status()?;
    if !status.success() {
        bail!("npx skills add failed ({status}); rerun `koi setup --source archive`");
    }
    Ok(())
}

/// `~/…` for paths under the home directory.
pub fn tilde(path: &Path, homes: &Homes) -> String {
    match path.strip_prefix(&homes.home) {
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}
