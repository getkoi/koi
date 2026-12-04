//! `koi doctor`: versions, PATH, skills per agent, the board, and yokai's own project checks.
//!
//! Project readiness (agents, auth, gate, sandbox) stays yokai's: inside a junji project koi runs
//! `yokai doctor` and shows its report instead of re-implementing it.

use crate::setup::tilde;
use crate::VERSION;
use anyhow::Result;
use koi_shared::agents::{self, Homes};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Ok,
    Info,
    Warn,
    Fail,
}

struct Report {
    worst: Level,
}

impl Report {
    fn line(&mut self, level: Level, label: &str, detail: impl AsRef<str>) {
        let mark = match level {
            Level::Ok => "✓",
            Level::Info => "·",
            Level::Warn => "⚠",
            Level::Fail => "✗",
        };
        println!("{mark} {label}: {}", detail.as_ref());
        self.worst = self.worst.max(level);
    }
}

pub fn run() -> Result<ExitCode> {
    let homes = crate::homes()?;
    let repo = std::env::current_dir()?;
    let path_var = std::env::var_os("PATH");
    let mut report = Report { worst: Level::Ok };

    // Binaries and PATH.
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok());
    report.line(
        Level::Ok,
        "koi",
        format!(
            "{VERSION} ({})",
            exe.as_deref().map_or("?".into(), |p| tilde(p, &homes))
        ),
    );
    path_check(
        &mut report,
        "koi",
        exe.as_deref(),
        path_var.as_deref(),
        &homes,
    );
    let yokai = crate::yokai::find();
    match yokai.as_ref().map(|p| (p, crate::yokai::version(p))) {
        Some((path, Some(v))) if v == VERSION => {
            report.line(
                Level::Ok,
                "yokai",
                format!("{v} ({}), matches koi", tilde(path, &homes)),
            );
        }
        Some((path, Some(v))) => report.line(
            Level::Warn,
            "yokai",
            format!(
                "{v} ({}) differs from koi {VERSION} — run `koi update`",
                tilde(path, &homes)
            ),
        ),
        Some((path, None)) => report.line(
            Level::Warn,
            "yokai",
            format!(
                "{} does not report a version — reinstall with `koi setup`",
                path.display()
            ),
        ),
        None => report.line(
            Level::Info,
            "yokai",
            "not installed (optional driver) — `koi setup` installs it",
        ),
    }
    if let Some(path) = &yokai {
        let canonical = path.canonicalize().ok();
        path_check(
            &mut report,
            "yokai",
            canonical.as_deref(),
            path_var.as_deref(),
            &homes,
        );
    }

    for (level, label, detail) in skill_lines(&repo, &homes, path_var.as_deref()) {
        report.line(level, &label, detail);
    }

    // ACP agents: where each resolves (PATH or `koi agents install`), verified or not, and
    // updates from the cached registry only (doctor never goes online for this).
    match koi_shared::acp_agents::agents_dir() {
        Some(dir) => {
            for (ok, detail) in crate::agents::doctor_lines(&dir, path_var.as_deref()) {
                report.line(if ok { Level::Info } else { Level::Warn }, "agent", detail);
            }
        }
        None => report.line(Level::Warn, "agent", "HOME is not set; no agents folder"),
    }

    // The board in this directory, if any.
    let board = repo.join(koi_board::DEFAULT_BOARD);
    if board.is_file() {
        match koi_board::status(&board) {
            Ok(s) => report.line(
                Level::Ok,
                "board",
                format!(
                    "{}/{} phases done; next action {}",
                    s["completed"], s["total"], s["nextAction"]
                ),
            ),
            Err(e) => report.line(Level::Fail, "board", format!("{e:#}")),
        }
    }

    // yokai's own checks, inside a junji project.
    if let Some(yokai) = &yokai {
        if repo.join(".koi/run").is_dir() {
            println!("\nyokai doctor:");
            let status = Command::new(yokai).arg("doctor").status();
            match status {
                Ok(s) if s.success() => {}
                Ok(_) => report.worst = report.worst.max(Level::Fail),
                Err(e) => report.line(Level::Fail, "yokai doctor", e.to_string()),
            }
        } else {
            report.line(
                Level::Info,
                "yokai doctor",
                "no .koi/run here — run `koi doctor` in a junji project for yokai's project checks",
            );
        }
    }

    if report.worst == Level::Fail {
        println!("\nnot ready — fix the ✗ lines above");
        return Ok(ExitCode::FAILURE);
    }
    Ok(ExitCode::SUCCESS)
}

/// The skill lines: each installed copy once, naming every agent that reads it, then the detected
/// agents that see no copy, then a failure when junji is installed for no agent at all.
///
/// Several agents read the same folder (`~/.agents/skills` is shared by Codex, Cursor, OpenCode
/// and Gemini CLI), so a copy is listed for every agent that would find it first along its own
/// search order, detected or not: `koi setup --agent codex` creates no `~/.codex`, yet Codex
/// reads that copy. A "missing" line is only worth showing for an agent that looks installed.
fn skill_lines(
    repo: &Path,
    homes: &Homes,
    path_var: Option<&std::ffi::OsStr>,
) -> Vec<(Level, String, String)> {
    let mut lines = Vec::new();
    let mut junji_somewhere = false;
    for skill in agents::ALL {
        let mut copies: Vec<(PathBuf, Vec<&str>)> = Vec::new();
        let mut lacking = Vec::new();
        for agent in agents::AGENTS {
            match agents::find(&skill, agent.id, repo, homes) {
                Some(path) => match copies.iter_mut().find(|(p, _)| *p == path) {
                    Some((_, names)) => names.push(agent.name),
                    None => copies.push((path, vec![agent.name])),
                },
                None if agent.detected(homes, path_var) => lacking.push(agent),
                None => {}
            }
        }
        if !skill.optional && !copies.is_empty() {
            junji_somewhere = true;
        }
        for (path, names) in copies {
            let (level, note) = match agents::skill_version(&path).as_deref() {
                Some(v) if v == VERSION => (Level::Ok, v.to_string()),
                Some(v) => (
                    Level::Warn,
                    format!("{v}, koi is {VERSION} — run `koi setup --sync` or `koi update`"),
                ),
                None => (Level::Warn, "no version".into()),
            };
            lines.push((
                level,
                format!("{} skill ({})", skill.name, names.join(", ")),
                format!("{note} ({})", tilde(&path, homes)),
            ));
        }
        for agent in lacking {
            let (level, detail) = if skill.optional {
                (
                    Level::Info,
                    format!(
                        "optional helper not installed — `koi setup --agent {}`",
                        agent.id
                    ),
                )
            } else {
                (
                    Level::Warn,
                    format!("not installed — {}", skill.install_hint(agent.id)),
                )
            };
            lines.push((
                level,
                format!("{} skill ({})", skill.name, agent.name),
                detail,
            ));
        }
    }
    if !junji_somewhere {
        lines.push((
            Level::Fail,
            "junji skill".into(),
            "not installed for any agent — run `koi setup`".into(),
        ));
    }
    lines
}

/// Warn when `name` on PATH is not `exe`, or `exe`'s folder is missing from PATH.
fn path_check(
    report: &mut Report,
    name: &str,
    exe: Option<&Path>,
    path_var: Option<&std::ffi::OsStr>,
    homes: &Homes,
) {
    let Some(exe) = exe else { return };
    let on_path: Vec<_> = agents::which_all(name, path_var)
        .into_iter()
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    let dir = exe.parent().map(|d| tilde(d, homes)).unwrap_or_default();
    match on_path.first() {
        None => report.line(
            Level::Warn,
            &format!("PATH ({name})"),
            format!(
                "{dir} is not on PATH — add `export PATH=\"{dir}:$PATH\"` to your shell profile"
            ),
        ),
        Some(first) if first != exe => report.line(
            Level::Warn,
            &format!("PATH ({name})"),
            format!(
                "`{name}` resolves to {} before {} — remove the older copy or reorder PATH",
                tilde(first, homes),
                tilde(exe, homes)
            ),
        ),
        Some(_) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(dir: &Path, name: &str) {
        std::fs::create_dir_all(dir.join(name)).unwrap();
        std::fs::write(
            dir.join(name).join("SKILL.md"),
            format!("---\nmetadata:\n  version: \"{VERSION}\"\n---\n"),
        )
        .unwrap();
    }

    fn labels(lines: &[(Level, String, String)]) -> Vec<(Level, &str)> {
        lines
            .iter()
            .map(|(l, label, _)| (*l, label.as_str()))
            .collect()
    }

    #[test]
    fn shared_folders_are_reported_once_with_every_agent_that_reads_them() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let homes = Homes::at(home.path());
        // `koi setup --agent claude --agent codex` creates ~/.claude but never ~/.codex.
        for skill in ["junji", "yokai"] {
            install(&home.path().join(".claude/skills"), skill);
            install(&home.path().join(".agents/skills"), skill);
        }
        let lines = skill_lines(repo.path(), &homes, None);
        assert_eq!(
            labels(&lines),
            vec![
                (Level::Ok, "junji skill (Claude Code, OpenCode)"),
                (Level::Ok, "junji skill (Codex, Cursor, Gemini CLI)"),
                (Level::Ok, "yokai skill (Claude Code, OpenCode)"),
                (Level::Ok, "yokai skill (Codex, Cursor, Gemini CLI)"),
            ]
        );
        assert!(
            lines[1].2.ends_with("(~/.agents/skills/junji)"),
            "{lines:?}"
        );
    }

    #[test]
    fn detected_agents_without_a_copy_are_named() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let homes = Homes::at(home.path());
        std::fs::create_dir_all(home.path().join(".claude")).unwrap();
        install(&home.path().join(".agents/skills"), "junji");
        let lines = skill_lines(repo.path(), &homes, None);
        assert_eq!(
            labels(&lines),
            vec![
                (
                    Level::Ok,
                    "junji skill (Codex, Cursor, OpenCode, Gemini CLI)"
                ),
                (Level::Warn, "junji skill (Claude Code)"),
                (Level::Info, "yokai skill (Claude Code)"),
            ]
        );
        assert!(
            lines[1].2.contains("not installed — koi setup"),
            "{lines:?}"
        );
    }

    #[test]
    fn no_junji_anywhere_fails() {
        let home = tempfile::tempdir().unwrap();
        let lines = skill_lines(home.path(), &Homes::at(home.path()), None);
        assert_eq!(labels(&lines), vec![(Level::Fail, "junji skill")]);
    }
}
