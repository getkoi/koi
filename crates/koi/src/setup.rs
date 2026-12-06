//! `koi setup`: pick coding agents and skills, install them at this koi's version, and
//! optionally install yokai from the same release. `--yes` and flags make it non-interactive.

mod wizard;

use crate::{skills, yokai, VERSION};
use anyhow::{bail, Context, Result};
use koi_shared::agents::{self, Agent, Homes};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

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
#[derive(Debug, Clone, PartialEq, Eq)]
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

    if args.source == Some(Source::Npx) && !npx {
        bail!("npx is not on PATH; install Node or use the release archive (--source archive)");
    }

    let interactive = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    if !args.yes {
        if !interactive {
            bail!("`koi setup` needs a terminal to ask questions; rerun with --yes (and --agent …) to accept the defaults");
        }
        // The wizard asks, installs and reports in its own screen (framework ADR-0016).
        return wizard::run(&wizard::Context {
            preselected: &args.agents,
            detected: &detected,
            helper: !args.no_helper_skill,
            yokai: !args.no_yokai,
            source: args.source,
            npx,
            installed_yokai: installed_yokai.as_ref(),
            homes: &homes,
            location: &location,
        });
    }

    let chosen = if args.agents.is_empty() {
        detected.clone()
    } else {
        chosen_agents(&args.agents)
    };
    if chosen.is_empty() {
        bail!("{}", no_agent_detected(&homes));
    }
    let plan = Plan {
        agents: chosen,
        helper: !args.no_helper_skill,
        source: args.source.unwrap_or(Source::Archive),
        yokai: !args.no_yokai && !yokai_current,
    };
    let mut runner = Runner::new(&plan, false);
    for step in steps(&plan, &homes, &location) {
        if let Some(line) = step.announce() {
            println!("{line}");
        }
        runner.run(&step)?;
        if let Some(line) = step.done(&homes) {
            println!("{line}");
        }
    }
    if !plan.yokai {
        if let Some((path, version)) = &installed_yokai {
            println!("✓ yokai {version} at {}", tilde(path, &homes));
        }
    }

    println!(
        "\nNext: open your coding agent in a project and run /junji begin (Codex: $junji begin).\n\
         Check everything with `koi doctor`; update later with `koi update`."
    );
    Ok(ExitCode::SUCCESS)
}

/// One thing setup does, in the order it does them.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    /// Fetch, verify and unpack the skills archive.
    Fetch { location: String },
    /// Copy one skill into one folder, which `agents` read.
    Skill {
        skill: agents::Skill,
        dir: PathBuf,
        agents: Vec<&'static str>,
    },
    /// Install the skills with `npx skills add`.
    Npx,
    /// Download and run the yokai installer.
    Yokai,
}

/// The steps of `plan`. Agents that read the same folder share one copy per skill.
fn steps(plan: &Plan, homes: &Homes, location: &str) -> Vec<Step> {
    let mut steps = Vec::new();
    match plan.source {
        Source::Archive => {
            steps.push(Step::Fetch {
                location: location.to_string(),
            });
            let mut dirs: Vec<(PathBuf, Vec<&'static str>)> = Vec::new();
            for agent in &plan.agents {
                let dir = agent.install_dir(homes);
                match dirs.iter_mut().find(|(d, _)| *d == dir) {
                    Some((_, names)) => names.push(agent.name),
                    None => dirs.push((dir, vec![agent.name])),
                }
            }
            for (dir, names) in dirs {
                for skill in selected_skills(plan.helper) {
                    steps.push(Step::Skill {
                        skill,
                        dir: dir.clone(),
                        agents: names.clone(),
                    });
                }
            }
        }
        Source::Npx => steps.push(Step::Npx),
    }
    if plan.yokai {
        steps.push(Step::Yokai);
    }
    steps
}

impl Step {
    /// A short name for the wizard's list.
    fn label(&self) -> String {
        match self {
            Step::Fetch { .. } => "Fetch and verify the skills".into(),
            Step::Skill { skill, .. } if skill.optional => {
                format!("Install the {} helper skill", skill.name)
            }
            Step::Skill { skill, .. } => format!("Install the {} skill", skill.name),
            Step::Npx => "Install skills with npx".into(),
            Step::Yokai => format!("Install yokai {VERSION}"),
        }
    }

    /// Where it reads from or writes to, for the wizard's list.
    fn detail(&self, homes: &Homes) -> String {
        match self {
            Step::Fetch { location } => match location.rsplit_once('/') {
                Some((_, file)) => file.to_string(),
                None => location.clone(),
            },
            Step::Skill { dir, agents, .. } => {
                format!("{}  ({})", tilde(dir, homes), agents.join(", "))
            }
            Step::Npx => SKILLS_CLI.into(),
            Step::Yokai => yokai::INSTALLER.into(),
        }
    }

    /// The line `--yes` prints before the step runs.
    fn announce(&self) -> Option<String> {
        match self {
            Step::Fetch { location } => Some(format!("▸ skills from {location}")),
            Step::Yokai => Some(format!(
                "▸ installing yokai {VERSION} from {}",
                yokai::installer_url()
            )),
            Step::Skill { .. } | Step::Npx => None,
        }
    }

    /// The line `--yes` prints once the step is done.
    fn done(&self, homes: &Homes) -> Option<String> {
        match self {
            Step::Skill { skill, dir, agents } => Some(format!(
                "✓ {} {VERSION} → {}  ({})",
                skill.name,
                tilde(&dir.join(skill.name), homes),
                agents.join(", ")
            )),
            _ => None,
        }
    }
}

/// Runs the steps of one plan, keeping the unpacked archive between them.
struct Runner {
    plan: Plan,
    unpacked: Option<skills::Unpacked>,
    /// Capture the output of the programs it runs instead of letting them write to the
    /// terminal (the wizard owns the screen).
    quiet: bool,
}

impl Runner {
    fn new(plan: &Plan, quiet: bool) -> Self {
        Self {
            plan: plan.clone(),
            unpacked: None,
            quiet,
        }
    }

    fn run(&mut self, step: &Step) -> Result<()> {
        match step {
            Step::Fetch { location } => self.unpacked = Some(skills::unpack(location)?),
            Step::Skill { skill, dir, .. } => {
                let unpacked = self
                    .unpacked
                    .as_ref()
                    .context("the skills archive was not unpacked")?;
                skills::install(&unpacked.path(skill), dir, skill.name)?;
            }
            Step::Npx => run_npx(&self.plan, self.quiet)?,
            Step::Yokai => yokai::install(self.quiet)?,
        }
        Ok(())
    }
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

fn run_npx(plan: &Plan, quiet: bool) -> Result<()> {
    let mut cmd = Command::new("npx");
    cmd.args(["--yes", SKILLS_CLI, "add", "getkoi/koi"]);
    for skill in selected_skills(plan.helper) {
        cmd.args(["--skill", skill.name]);
    }
    cmd.args(["--global", "--yes"]);
    for agent in &plan.agents {
        cmd.args(["--agent", npx_agent(agent.id)]);
    }
    if quiet {
        let out = cmd.stdin(Stdio::null()).output()?;
        if !out.status.success() {
            bail!(
                "npx skills add failed ({}); rerun `koi setup --source archive`\n{}",
                out.status,
                last_lines(&out.stderr, 12)
            );
        }
        return Ok(());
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

/// The last `n` non-empty lines of a program's output, for an error message.
pub fn last_lines(output: &[u8], n: usize) -> String {
    let text = String::from_utf8_lossy(output);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join("\n")
}
