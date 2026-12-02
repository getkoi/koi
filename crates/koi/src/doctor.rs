//! `koi doctor`: versions, PATH, skills per agent, the board, and yokai's own project checks.
//!
//! Project readiness (agents, auth, gate, sandbox) stays yokai's: inside a junji project koi runs
//! `yokai doctor` and shows its report instead of re-implementing it.

use crate::setup::tilde;
use crate::VERSION;
use anyhow::Result;
use koi_shared::agents::{self, Homes};
use std::path::Path;
use std::process::{Command, ExitCode};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

    // Skills per agent.
    let mut junji_somewhere = false;
    for agent in agents::AGENTS {
        let detected = agent.detected(&homes, path_var.as_deref());
        let mut lines = Vec::new();
        for skill in agents::ALL {
            match agents::find(&skill, agent.id, &repo, &homes) {
                Some(path) => {
                    if !skill.optional {
                        junji_somewhere = true;
                    }
                    let version = agents::skill_version(&path);
                    let (level, note) = match version.as_deref() {
                        Some(v) if v == VERSION => (Level::Ok, v.to_string()),
                        Some(v) => (
                            Level::Warn,
                            format!(
                                "{v}, koi is {VERSION} — run `koi setup --sync` or `koi update`"
                            ),
                        ),
                        None => (Level::Warn, "no version".into()),
                    };
                    lines.push((
                        level,
                        skill.name,
                        format!("{note} ({})", tilde(&path, &homes)),
                    ));
                }
                None if detected && skill.optional => lines.push((
                    Level::Info,
                    skill.name,
                    "optional helper not installed — `koi setup`".into(),
                )),
                None if detected => lines.push((
                    Level::Warn,
                    skill.name,
                    format!("not installed — {}", skill.install_hint(agent.id)),
                )),
                None => {}
            }
        }
        // Undetected agents often share `~/.agents/skills`; list only agents that are installed.
        if !detected {
            continue;
        }
        for (level, name, detail) in lines {
            report.line(level, &format!("{name} skill ({})", agent.name), detail);
        }
    }
    if !junji_somewhere {
        report.line(
            Level::Fail,
            "junji skill",
            "not installed for any agent — run `koi setup`",
        );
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
