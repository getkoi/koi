//! Coding agents and the koi skills installed for them.
//!
//! `koi setup` detects agents and copies the junji skill (and the optional yokai helper and baku
//! skills) into their
//! user skill folders; `koi doctor` reports what each agent can see; yokai only points at
//! `koi setup` when the method skill is missing. Execution never needs an installed skill:
//! yokai reads repository files.

use std::path::{Path, PathBuf};

/// A skill koi installs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skill {
    pub name: &'static str,
    /// The `npx skills` command, the alternative to `koi setup` when Node is available.
    pub install: &'static str,
    /// The Claude Code plugin from this repository's marketplace (`.claude-plugin/marketplace.json`).
    pub claude_plugin: &'static str,
    /// Optional skills are offered and reported, never required.
    pub optional: bool,
}

/// Adds the getkoi marketplace to Claude Code; run once before `/plugin install`.
pub const CLAUDE_MARKETPLACE: &str = "/plugin marketplace add getkoi/koi";

/// Every skill ships from the getkoi/koi repository under `skills/` and in the release's
/// `koi-skills.tar.gz`.
pub const JUNJI: Skill = Skill {
    name: "junji",
    install: "npx skills add getkoi/koi --skill junji",
    claude_plugin: "/plugin install junji@getkoi",
    optional: false,
};

pub const YOKAI_HELPER: Skill = Skill {
    name: "yokai",
    install: "npx skills add getkoi/koi --skill yokai",
    claude_plugin: "/plugin install yokai@getkoi",
    optional: true,
};

/// The ideation skill: topics, threads and runs under `.baku/` (framework ADR-0022).
pub const BAKU: Skill = Skill {
    name: "baku",
    install: "npx skills add getkoi/koi --skill baku",
    claude_plugin: "/plugin install baku@getkoi",
    optional: true,
};

pub const ALL: [Skill; 3] = [JUNJI, YOKAI_HELPER, BAKU];

impl Skill {
    /// Install hint for `agent`: `koi setup`, then the `npx skills` command, plus the plugin
    /// route in Claude Code.
    pub fn install_hint(&self, agent: &str) -> String {
        let plugin = if agent == "claude" {
            format!(
                " (or in Claude Code: {CLAUDE_MARKETPLACE}, then {})",
                self.claude_plugin
            )
        } else {
            String::new()
        };
        format!("koi setup, or {}{plugin}", self.install)
    }

    /// The name reports show: the yokai skill is a helper of the driver of the same name.
    pub fn title(&self) -> String {
        if *self == YOKAI_HELPER {
            format!("{} helper", self.name)
        } else {
            self.name.to_string()
        }
    }
}

/// Home directories agents read skills from.
#[derive(Debug, Clone)]
pub struct Homes {
    pub home: PathBuf,
    /// `$CLAUDE_CONFIG_DIR`, else `~/.claude`.
    pub claude: PathBuf,
    /// `$CODEX_HOME`, else `~/.codex`.
    pub codex: PathBuf,
}

impl Homes {
    /// Default layout under `home`, ignoring the environment.
    pub fn at(home: &Path) -> Self {
        Self {
            home: home.to_path_buf(),
            claude: home.join(".claude"),
            codex: home.join(".codex"),
        }
    }

    /// `$HOME` plus agent-specific overrides; None without `$HOME`.
    pub fn from_env() -> Option<Self> {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let var = |name: &str| {
            std::env::var_os(name)
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
        };
        let mut homes = Self::at(&home);
        if let Some(dir) = var("CLAUDE_CONFIG_DIR") {
            homes.claude = dir;
        }
        if let Some(dir) = var("CODEX_HOME") {
            homes.codex = dir;
        }
        Some(homes)
    }
}

/// A coding agent koi knows how to install skills for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Agent {
    /// Short id used by flags and yokai settings (`claude`, `codex`, …).
    pub id: &'static str,
    /// Human name.
    pub name: &'static str,
    /// Executables whose presence on PATH means the agent is installed.
    pub programs: &'static [&'static str],
}

pub const AGENTS: [Agent; 5] = [
    Agent {
        id: "claude",
        name: "Claude Code",
        programs: &["claude"],
    },
    Agent {
        id: "codex",
        name: "Codex",
        programs: &["codex"],
    },
    Agent {
        id: "cursor",
        name: "Cursor",
        programs: &["cursor-agent", "cursor"],
    },
    Agent {
        id: "opencode",
        name: "OpenCode",
        programs: &["opencode"],
    },
    Agent {
        id: "gemini",
        name: "Gemini CLI",
        programs: &["gemini"],
    },
];

/// The agent with this id, if koi knows it.
pub fn agent(id: &str) -> Option<Agent> {
    AGENTS.into_iter().find(|a| a.id == id)
}

impl Agent {
    /// The agent's own configuration directory; its existence counts as installed.
    pub fn config_dir(&self, homes: &Homes) -> PathBuf {
        let home = &homes.home;
        match self.id {
            "claude" => homes.claude.clone(),
            "codex" => homes.codex.clone(),
            "cursor" => home.join(".cursor"),
            "opencode" => home.join(".config/opencode"),
            _ => home.join(".gemini"),
        }
    }

    /// The user-level folder `koi setup` copies skills into.
    pub fn install_dir(&self, homes: &Homes) -> PathBuf {
        let home = &homes.home;
        match self.id {
            "claude" => homes.claude.join("skills"),
            // Codex reads the universal location `npx skills add` also uses.
            "codex" => home.join(".agents/skills"),
            "cursor" => home.join(".cursor/skills"),
            "opencode" => home.join(".config/opencode/skills"),
            _ => home.join(".gemini/skills"),
        }
    }

    /// Whether the agent looks installed: its config directory exists or a program is on PATH.
    pub fn detected(&self, homes: &Homes, path: Option<&std::ffi::OsStr>) -> bool {
        self.config_dir(homes).is_dir() || self.programs.iter().any(|p| which(p, path).is_some())
    }
}

/// First `program` on the given PATH value.
pub fn which(program: &str, path: Option<&std::ffi::OsStr>) -> Option<PathBuf> {
    std::env::split_paths(path?)
        .map(|dir| dir.join(program))
        .find(|candidate| is_executable(candidate))
}

/// Every `program` on the given PATH value, in order (to spot shadowed copies).
pub fn which_all(program: &str, path: Option<&std::ffi::OsStr>) -> Vec<PathBuf> {
    let Some(path) = path else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = Vec::new();
    for candidate in std::env::split_paths(path).map(|dir| dir.join(program)) {
        if is_executable(&candidate) && !found.contains(&candidate) {
            found.push(candidate);
        }
    }
    found
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// Where an agent discovers skills, project dirs first. Unknown agents have none.
pub fn skill_dirs(agent: &str, repo: &Path, homes: &Homes) -> Vec<PathBuf> {
    let home = &homes.home;
    let mut dirs = match agent {
        "claude" => return vec![repo.join(".claude/skills"), homes.claude.join("skills")],
        "cursor" => vec![repo.join(".cursor/skills"), home.join(".cursor/skills")],
        "codex" => vec![homes.codex.join("skills")],
        "opencode" => vec![
            repo.join(".opencode/skills"),
            home.join(".config/opencode/skills"),
            repo.join(".claude/skills"),
            homes.claude.join("skills"),
        ],
        "gemini" => vec![repo.join(".gemini/skills"), home.join(".gemini/skills")],
        _ => return Vec::new(),
    };
    // The universal location `npx skills add` uses for non-Claude agents.
    dirs.extend([repo.join(".agents/skills"), home.join(".agents/skills")]);
    dirs
}

/// Claude Code plugins carry skills under `<plugin>/skills/<name>/SKILL.md`.
fn plugin_roots(agent: &str, homes: &Homes) -> Vec<PathBuf> {
    if agent == "claude" {
        vec![homes.claude.join("plugins")]
    } else {
        Vec::new()
    }
}

/// Path of the installed skill for `agent`, if any.
pub fn find(skill: &Skill, agent: &str, repo: &Path, homes: &Homes) -> Option<PathBuf> {
    for dir in skill_dirs(agent, repo, homes) {
        let candidate = dir.join(skill.name);
        if candidate.join("SKILL.md").is_file() {
            return Some(candidate);
        }
    }
    plugin_roots(agent, homes)
        .into_iter()
        .find_map(|root| find_in_plugins(&root, skill.name, 6))
}

fn find_in_plugins(dir: &Path, name: &str, depth: usize) -> Option<PathBuf> {
    let candidate = dir.join("skills").join(name);
    if candidate.join("SKILL.md").is_file() {
        return Some(candidate);
    }
    if depth == 0 {
        return None;
    }
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .map(|e| e.path())
        .collect();
    entries.sort();
    entries
        .into_iter()
        .find_map(|sub| find_in_plugins(&sub, name, depth - 1))
}

/// Skills missing for an agent with a known skill layout. Unknown agents report nothing.
pub fn missing(agent: &str, repo: &Path, homes: &Homes) -> Vec<Skill> {
    if skill_dirs(agent, repo, homes).is_empty() {
        return Vec::new();
    }
    ALL.into_iter()
        .filter(|s| find(s, agent, repo, homes).is_none())
        .collect()
}

/// The `version` in a skill's `SKILL.md` front matter (`metadata.version`), if any.
pub fn skill_version(skill_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(skill_dir.join("SKILL.md")).ok()?;
    let front = text.strip_prefix("---")?.split("\n---").next()?;
    front.lines().find_map(|line| {
        let value = line.trim().strip_prefix("version:")?;
        let value = value.split(" #").next().unwrap_or(value).trim();
        Some(value.trim_matches(|c| c == '"' || c == '\'').to_string())
    })
}

/// One-time hint for the first interactive bare `yokai`: point at `koi setup` when the method
/// skill is missing. Returns the lines to print and records that the hint was shown under
/// `marker_dir`. Never installs anything.
pub fn first_run_hint(
    agents: &[String],
    repo: &Path,
    homes: &Homes,
    marker_dir: &Path,
) -> Vec<String> {
    let marker = marker_dir.join("skills-hint.shown");
    if marker.exists() {
        return Vec::new();
    }
    let mut missing_skills: Vec<(Skill, &str)> = Vec::new();
    for agent in agents {
        // Yokai's hint is about running a project; baku is not part of that.
        for s in missing(agent, repo, homes)
            .into_iter()
            .filter(|s| *s != BAKU)
        {
            if !missing_skills.iter().any(|(known, _)| *known == s) {
                missing_skills.push((s, agent));
            }
        }
    }
    if missing_skills.is_empty() {
        return Vec::new();
    }
    let _ = std::fs::create_dir_all(marker_dir);
    let _ = std::fs::write(&marker, "");
    missing_skills
        .iter()
        .map(|(s, agent)| {
            let kind = if s.optional {
                "optional helper skill"
            } else {
                "skill"
            };
            format!(
                "yokai: {kind} `{}` not found — install: {}",
                s.name,
                s.install_hint(agent)
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(dir: &Path, name: &str) {
        std::fs::create_dir_all(dir.join(name)).unwrap();
        std::fs::write(
            dir.join(name).join("SKILL.md"),
            "---\nname: x\nmetadata:\n  # marker\n  version: \"1.2.3-alpha.4\"\n---\nbody version: 9\n",
        )
        .unwrap();
    }

    #[test]
    fn claude_finds_user_project_and_plugin_skills() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        assert_eq!(
            missing("claude", repo.path(), &Homes::at(home.path())),
            ALL.to_vec()
        );

        install(&home.path().join(".claude/skills"), "junji");
        install(&repo.path().join(".claude/skills"), "yokai");
        install(&repo.path().join(".claude/skills"), "baku");
        assert!(missing("claude", repo.path(), &Homes::at(home.path())).is_empty());

        let home2 = tempfile::tempdir().unwrap();
        install(
            &home2
                .path()
                .join(".claude/plugins/cache/getkoi/yokai/1.0.0/skills"),
            "yokai",
        );
        assert_eq!(
            missing("claude", repo.path(), &Homes::at(home2.path())),
            vec![JUNJI]
        );
        // The first-run hint is about running a project: it never names baku.
        let marker = tempfile::tempdir().unwrap();
        let empty = tempfile::tempdir().unwrap();
        let hint = first_run_hint(
            &["claude".to_string()],
            empty.path(),
            &Homes::at(home2.path()),
            marker.path(),
        );
        assert_eq!(hint.len(), 1, "{hint:?}");
        assert!(hint[0].contains("`junji`"), "{hint:?}");
    }

    #[test]
    fn claude_ignores_universal_agents_dir_but_others_read_it() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        install(&home.path().join(".agents/skills"), "junji");
        let homes = Homes::at(home.path());
        assert!(missing("claude", repo.path(), &homes).contains(&JUNJI));
        for agent in ["codex", "cursor", "opencode", "gemini"] {
            assert!(
                !missing(agent, repo.path(), &homes).contains(&JUNJI),
                "{agent}"
            );
        }
    }

    #[test]
    fn every_agent_finds_skills_in_its_own_install_dir() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let homes = Homes::at(home.path());
        for agent in AGENTS {
            assert!(!agent.detected(&homes, None), "{}", agent.id);
            install(&agent.install_dir(&homes), "junji");
            let found = find(&JUNJI, agent.id, repo.path(), &homes).unwrap();
            assert_eq!(skill_version(&found).as_deref(), Some("1.2.3-alpha.4"));
        }
        for agent in AGENTS {
            std::fs::create_dir_all(agent.config_dir(&homes)).unwrap();
        }
        assert!(AGENTS.iter().all(|a| a.detected(&homes, None)));
    }

    #[test]
    fn which_finds_executables_only() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("codex"), "#!/bin/sh\n").unwrap();
        let path = std::env::join_paths([dir.path()]).unwrap();
        #[cfg(unix)]
        {
            assert!(which("codex", Some(&path)).is_none());
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                dir.path().join("codex"),
                std::fs::Permissions::from_mode(0o755),
            )
            .unwrap();
        }
        assert_eq!(which("codex", Some(&path)), Some(dir.path().join("codex")));
        assert_eq!(which_all("codex", Some(&path)).len(), 1);
        let home = tempfile::tempdir().unwrap();
        assert!(agent("codex")
            .unwrap()
            .detected(&Homes::at(home.path()), Some(&path)));
    }

    #[test]
    fn first_run_hint_prints_install_commands_once() {
        let home = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let agents = vec!["claude".to_string()];
        let lines = first_run_hint(&agents, home.path(), &Homes::at(home.path()), data.path());
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("install: koi setup"), "{lines:?}");
        assert!(
            lines[0].contains("npx skills add getkoi/koi --skill junji"),
            "{lines:?}"
        );
        assert!(
            lines[0]
                .contains("/plugin marketplace add getkoi/koi, then /plugin install junji@getkoi"),
            "{lines:?}"
        );
        assert!(lines[1].contains("optional helper"), "{lines:?}");
        assert!(
            first_run_hint(&agents, home.path(), &Homes::at(home.path()), data.path()).is_empty()
        );
    }

    #[test]
    fn unknown_agents_report_nothing() {
        let home = tempfile::tempdir().unwrap();
        assert!(missing("aider", home.path(), &Homes::at(home.path())).is_empty());
    }

    #[test]
    fn install_commands_point_at_the_published_sources() {
        assert_eq!(JUNJI.install, "npx skills add getkoi/koi --skill junji");
        assert_eq!(
            YOKAI_HELPER.install,
            "npx skills add getkoi/koi --skill yokai"
        );
        assert_eq!(
            JUNJI.install_hint("codex"),
            "koi setup, or npx skills add getkoi/koi --skill junji"
        );
        assert_eq!(
            YOKAI_HELPER.install_hint("claude"),
            "koi setup, or npx skills add getkoi/koi --skill yokai (or in Claude Code: \
             /plugin marketplace add getkoi/koi, then /plugin install yokai@getkoi)"
        );
    }

    /// The plugin names in the hints must exist in the marketplace this repository publishes.
    #[test]
    fn claude_plugin_hints_match_the_marketplace() {
        let manifest: serde_json::Value =
            serde_json::from_str(include_str!("../../../.claude-plugin/marketplace.json")).unwrap();
        let marketplace = manifest["name"].as_str().unwrap();
        assert_eq!(CLAUDE_MARKETPLACE, "/plugin marketplace add getkoi/koi");
        for skill in ALL {
            let plugin = manifest["plugins"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["name"] == skill.name)
                .unwrap_or_else(|| panic!("no {} plugin in marketplace.json", skill.name));
            assert_eq!(
                skill.claude_plugin,
                format!("/plugin install {}@{marketplace}", skill.name)
            );
            assert_eq!(plugin["skills"][0], format!("./skills/{}", skill.name));
        }
    }

    /// The shipped skills carry the workspace version, so `koi doctor` can compare them.
    #[test]
    fn shipped_skills_carry_the_release_version() {
        let skills = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills");
        for skill in ALL {
            assert_eq!(
                skill_version(&skills.join(skill.name)).as_deref(),
                Some(env!("CARGO_PKG_VERSION")),
                "{}",
                skill.name
            );
        }
    }
}
