//! Detect whether the junji method skill and the yokai helper skill are installed for an
//! agent, so `yokai doctor` (and the first bare `yokai`) can print the install command.
//! Yokai never installs skills itself: execution reads repository files and needs neither.

use std::path::{Path, PathBuf};

/// A skill yokai can point users at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skill {
    pub name: &'static str,
    /// The `npx skills` command; works for every agent with a skill layout.
    pub install: &'static str,
    /// The Claude Code plugin from this repository's marketplace (`.claude-plugin/marketplace.json`).
    pub claude_plugin: &'static str,
    /// Optional skills are reported, never required.
    pub optional: bool,
}

/// Adds the getkoi marketplace to Claude Code; run once before `/plugin install`.
pub const CLAUDE_MARKETPLACE: &str = "/plugin marketplace add getkoi/koi";

/// Both skills ship from the getkoi/koi repository under `skills/`.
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

impl Skill {
    /// Install hint for `agent`: the `npx skills` command, plus the plugin route in Claude Code.
    pub fn install_hint(&self, agent: &str) -> String {
        if agent == "claude" {
            format!(
                "{} (or in Claude Code: {CLAUDE_MARKETPLACE}, then {})",
                self.install, self.claude_plugin
            )
        } else {
            self.install.to_string()
        }
    }
}

pub const ALL: [Skill; 2] = [JUNJI, YOKAI_HELPER];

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

/// Skills missing for an agent yokai has a skill layout for. Unknown agents report nothing.
pub fn missing(agent: &str, repo: &Path, homes: &Homes) -> Vec<Skill> {
    if skill_dirs(agent, repo, homes).is_empty() {
        return Vec::new();
    }
    ALL.into_iter()
        .filter(|s| find(s, agent, repo, homes).is_none())
        .collect()
}

/// One-time hint for the first interactive bare `yokai`: install commands for missing
/// skills. Returns the lines to print and records that the hint was shown under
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
        for s in missing(agent, repo, homes) {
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
        std::fs::write(dir.join(name).join("SKILL.md"), "---\nname: x\n---\n").unwrap();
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
    }

    #[test]
    fn claude_ignores_universal_agents_dir_but_codex_reads_it() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        install(&home.path().join(".agents/skills"), "junji");
        assert!(missing("claude", repo.path(), &Homes::at(home.path())).contains(&JUNJI));
        assert!(!missing("codex", repo.path(), &Homes::at(home.path())).contains(&JUNJI));
        assert!(!missing("cursor", repo.path(), &Homes::at(home.path())).contains(&JUNJI));
    }

    #[test]
    fn first_run_hint_prints_install_commands_once() {
        let home = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let agents = vec!["claude".to_string()];
        let lines = first_run_hint(&agents, home.path(), &Homes::at(home.path()), data.path());
        assert_eq!(lines.len(), 2);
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
        assert!(missing("gemini", home.path(), &Homes::at(home.path())).is_empty());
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
            "npx skills add getkoi/koi --skill junji"
        );
        assert_eq!(
            YOKAI_HELPER.install_hint("claude"),
            "npx skills add getkoi/koi --skill yokai (or in Claude Code: \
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
}
