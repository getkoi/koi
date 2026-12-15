//! `koi doctor`: versions, PATH, skills per agent, the board, and yokai's own project checks.
//!
//! Project readiness (agents, auth, gate, sandbox) stays yokai's: inside a junji project koi runs
//! `yokai doctor` and shows its report instead of re-implementing it.

use crate::panel::{self, Mark, Printer, Row, Section};
use crate::setup::tilde;
use crate::ui::{bad, bold, mute, ok, span, warn};
use crate::VERSION;
use anyhow::Result;
use koi_shared::agents::{self, Homes};
use ratatui::text::Line;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// What the checks found: rows in sections, and the commands that fix what is wrong.
#[derive(Default)]
struct Report {
    sections: Vec<Section>,
    /// Each command once, with every reason to run it.
    fixes: Vec<(String, String)>,
}

impl Report {
    fn fix(&mut self, command: impl Into<String>, why: impl Into<String>) {
        let (command, why) = (command.into(), why.into());
        match self.fixes.iter_mut().find(|(c, _)| *c == command) {
            Some((_, whys)) if whys.split(" · ").any(|w| w == why) => {}
            Some((_, whys)) => *whys = format!("{whys} · {why}"),
            None => self.fixes.push((command, why)),
        }
    }

    fn count(&self, wanted: &[Mark]) -> usize {
        self.sections
            .iter()
            .flat_map(|s| &s.rows)
            .filter(|r| wanted.contains(&r.mark))
            .count()
    }
}

/// The yokai found on this machine: where, and the version it reports.
struct Yokai {
    path: PathBuf,
    version: Option<String>,
}

fn gather(
    repo: &Path,
    homes: &Homes,
    path_var: Option<&std::ffi::OsStr>,
    exe: Option<&Path>,
    yokai: Option<&Yokai>,
) -> Report {
    let mut report = Report::default();

    // Binaries and PATH.
    let mut rows = vec![Row::new(
        Mark::Good,
        "koi",
        VERSION,
        "this binary",
        exe.map_or("?".into(), |p| tilde(p, homes)),
    )];
    rows.extend(path_row(&mut report, "koi", exe, path_var, homes));
    match yokai {
        Some(Yokai { path, version }) => {
            let place = tilde(path, homes);
            rows.push(match version.as_deref() {
                Some(v) if v == VERSION => Row::new(Mark::Good, "yokai", v, "matches koi", place),
                Some(v) => {
                    report.fix("koi update", "yokai differs from koi");
                    Row::new(Mark::Behind, "yokai", v, "differs from koi", place)
                }
                None => {
                    report.fix("koi setup", "yokai reports no version");
                    Row::new(Mark::Warn, "yokai", "—", "reports no version", place)
                }
            });
            let canonical = path.canonicalize().ok();
            rows.extend(path_row(
                &mut report,
                "yokai",
                canonical.as_deref(),
                path_var,
                homes,
            ));
        }
        None => rows.push(Row::new(
            Mark::Absent,
            "yokai",
            "—",
            "not installed",
            "optional driver · koi setup installs it",
        )),
    }
    report.sections.push(Section {
        title: "Binaries",
        hint: "",
        rows,
    });

    let rows = skill_rows(&mut report, repo, homes, path_var);
    report.sections.push(Section {
        title: "Skills",
        hint: "one row per installed copy",
        rows,
    });

    // ACP agents: where each resolves (PATH or `koi agents install`), verified or not, and
    // updates from the cached registry only (doctor never goes online for this).
    let rows = match koi_shared::acp_agents::agents_dir() {
        Some(dir) => {
            let mut rows = Vec::new();
            for (row, fix) in crate::agents::doctor_rows(&dir, path_var, homes) {
                if let Some((command, why)) = fix {
                    report.fix(command, why);
                }
                rows.push(row);
            }
            rows
        }
        None => vec![Row::new(
            Mark::Warn,
            "agents",
            "—",
            "no agents folder",
            "HOME is not set",
        )],
    };
    report.sections.push(Section {
        title: "ACP agents",
        hint: "",
        rows,
    });

    // The junji project in this directory, if any.
    let mut rows = Vec::new();
    let board = repo.join(koi_board::DEFAULT_BOARD);
    if board.is_file() {
        rows.push(match koi_board::status(&board) {
            Ok(s) => {
                let action = s["nextAction"].as_str().unwrap_or_default();
                Row::new(
                    Mark::Good,
                    "board",
                    format!("{}/{} phases", s["completed"], s["total"]),
                    s["phase"]["title"]
                        .as_str()
                        .unwrap_or("every phase is done"),
                    if action.is_empty() {
                        String::new()
                    } else {
                        format!("next: {action}")
                    },
                )
            }
            Err(e) => Row::new(
                Mark::Bad,
                "board",
                "—",
                "does not load",
                format!("{e:#}").replace('\n', " "),
            ),
        });
    }
    if yokai.is_some() && !repo.join(".koi/run").is_dir() {
        rows.push(Row::new(
            Mark::Absent,
            "yokai doctor",
            "—",
            "no .koi/run here",
            "run it inside a junji project",
        ));
    }
    if !rows.is_empty() {
        report.sections.push(Section {
            title: "This repository",
            hint: "",
            rows,
        });
    }
    report
}

/// The last lines: whether the install is ready, then the commands that fix what is not.
fn verdict(report: &Report, yokai_failed: bool) -> Vec<Line<'static>> {
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    let problems = report.count(&[Mark::Bad]) + usize::from(yokai_failed);
    let warnings = report.count(&[Mark::Behind, Mark::Warn]);
    let headline = if problems > 0 {
        let mut text = plural(problems, "problem");
        if warnings > 0 {
            text.push_str(&format!(", {}", plural(warnings, "warning")));
        }
        vec![
            span("  ✗ ", bad()),
            span("Not ready", bold()),
            span(format!("  {text} · fix the ✗ rows above"), mute()),
        ]
    } else if warnings > 0 {
        vec![
            span("  ⚠ ", warn()),
            span("Ready", bold()),
            span(format!("  with {}", plural(warnings, "warning")), mute()),
        ]
    } else {
        vec![
            span("  ✓ ", ok()),
            span("Ready", bold()),
            span("  nothing to fix", mute()),
        ]
    };
    let mut lines = vec![Line::default(), Line::from(headline)];
    if !report.fixes.is_empty() {
        lines.push(Line::default());
        lines.extend(panel::next_lines("Next", &report.fixes));
    }
    lines.push(Line::default());
    lines
}

pub fn run() -> Result<ExitCode> {
    let homes = crate::homes()?;
    let repo = std::env::current_dir()?;
    let path_var = std::env::var_os("PATH");
    let exe = std::env::current_exe()
        .ok()
        .and_then(|p| p.canonicalize().ok());
    let yokai = crate::yokai::find().map(|path| Yokai {
        version: crate::yokai::version(&path),
        path,
    });
    let mut report = gather(
        &repo,
        &homes,
        path_var.as_deref(),
        exe.as_deref(),
        yokai.as_ref(),
    );
    // A tryout's build says so under its own row (framework ADR-0021).
    if let Some(tryout) = koi_shared::tryout::running() {
        report.sections[0]
            .rows
            .insert(1, crate::tryout::row(&tryout));
    }

    let mut stdout = std::io::stdout();
    let mut printer = Printer::stdout(&mut stdout);
    printer.header("doctor")?;
    printer.lines(panel::section_lines(&report.sections, printer.width()))?;

    // yokai's own checks, inside a junji project: its report, as it prints it.
    let mut yokai_failed = false;
    if let Some(yokai) = yokai.as_ref().filter(|_| repo.join(".koi/run").is_dir()) {
        printer.lines(vec![
            Line::default(),
            Line::from(vec![
                span("  Project checks", mute()),
                span("  yokai doctor", mute()),
            ]),
        ])?;
        match Command::new(&yokai.path).arg("doctor").status() {
            Ok(status) => yokai_failed = !status.success(),
            Err(e) => {
                yokai_failed = true;
                printer.line(panel::said(
                    Mark::Bad,
                    "yokai doctor did not run",
                    e.to_string(),
                ))?;
            }
        }
    }

    printer.lines(verdict(&report, yokai_failed))?;
    Ok(if yokai_failed || report.count(&[Mark::Bad]) > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// One installed copy of a skill and the agents that read it.
pub struct SkillCopy {
    pub skill: agents::Skill,
    pub path: PathBuf,
    pub agents: Vec<&'static str>,
    pub version: Option<String>,
}

/// Where the skills are installed, as `koi doctor` and the bare `koi` panel report it.
pub struct Skills {
    pub copies: Vec<SkillCopy>,
    /// Detected agents that see no copy of a skill.
    pub lacking: Vec<(agents::Skill, agents::Agent)>,
    /// Whether any agent has the junji skill.
    pub junji_somewhere: bool,
}

/// Finds each installed copy once, naming every agent that reads it, and the detected agents
/// that see no copy.
///
/// Several agents read the same folder (`~/.agents/skills` is shared by Codex, Cursor, OpenCode
/// and Gemini CLI), so a copy is listed for every agent that would find it first along its own
/// search order, detected or not: `koi setup --agent codex` creates no `~/.codex`, yet Codex
/// reads that copy. A missing copy is only worth reporting for an agent that looks installed.
pub fn skills(repo: &Path, homes: &Homes, path_var: Option<&std::ffi::OsStr>) -> Skills {
    let mut found = Skills {
        copies: Vec::new(),
        lacking: Vec::new(),
        junji_somewhere: false,
    };
    for skill in agents::ALL {
        for agent in agents::AGENTS {
            match agents::find(&skill, agent.id, repo, homes) {
                Some(path) => {
                    found.junji_somewhere |= skill == agents::JUNJI;
                    match found
                        .copies
                        .iter_mut()
                        .find(|c| c.skill == skill && c.path == path)
                    {
                        Some(copy) => copy.agents.push(agent.name),
                        None => found.copies.push(SkillCopy {
                            skill,
                            version: agents::skill_version(&path),
                            path,
                            agents: vec![agent.name],
                        }),
                    }
                }
                None if agent.detected(homes, path_var) => found.lacking.push((skill, agent)),
                None => {}
            }
        }
    }
    found
}

/// A skill as a row names it: the optional one is a helper.
fn skill_name(skill: &agents::Skill) -> String {
    if skill.optional {
        format!("{} helper", skill.name)
    } else {
        skill.name.to_string()
    }
}

/// The skill rows: each installed copy with the agents that read it, then the detected agents
/// that see no copy, then a failure when junji is installed for no agent at all.
fn skill_rows(
    report: &mut Report,
    repo: &Path,
    homes: &Homes,
    path_var: Option<&std::ffi::OsStr>,
) -> Vec<Row> {
    let found = skills(repo, homes, path_var);
    let mut rows = Vec::new();
    if !found.junji_somewhere {
        report.fix(
            "koi setup",
            "the junji skill is not installed for any agent",
        );
        rows.push(Row::new(Mark::Bad, "junji", "—", "no agent has it", ""));
    }
    for skill in agents::ALL {
        for copy in found.copies.iter().filter(|c| c.skill == skill) {
            let (mark, place) = match copy.version.as_deref() {
                Some(v) if v == VERSION => (Mark::Good, "current"),
                Some(_) => {
                    report.fix("koi setup --sync", "a skill is behind this koi");
                    (Mark::Behind, "behind koi")
                }
                None => {
                    report.fix("koi setup --sync", "a skill has no version");
                    (Mark::Warn, "no version")
                }
            };
            rows.push(Row::new(
                mark,
                skill_name(&skill),
                copy.version.as_deref().unwrap_or("—"),
                place,
                format!("{} · {}", copy.agents.join(", "), tilde(&copy.path, homes)),
            ));
        }
        for (_, agent) in found.lacking.iter().filter(|(s, _)| *s == skill) {
            let command = format!("koi setup --agent {}", agent.id);
            rows.push(if skill.optional {
                Row::new(
                    Mark::Absent,
                    skill_name(&skill),
                    "—",
                    "optional, not installed",
                    format!("{} · {command}", agent.name),
                )
            } else {
                if found.junji_somewhere {
                    report.fix(
                        command,
                        format!("{} has no {} skill", agent.name, skill.name),
                    );
                }
                Row::new(
                    Mark::Warn,
                    skill_name(&skill),
                    "—",
                    "not installed",
                    agent.name,
                )
            });
        }
    }
    rows
}

/// A row when `name` on PATH is not `exe`, or `exe`'s folder is missing from PATH.
fn path_row(
    report: &mut Report,
    name: &str,
    exe: Option<&Path>,
    path_var: Option<&std::ffi::OsStr>,
    homes: &Homes,
) -> Option<Row> {
    let exe = exe?;
    // A tryout's binaries are not on PATH: the installed ones there run them (ADR-0021).
    if koi_shared::tryout::running().is_some() {
        return None;
    }
    let on_path: Vec<_> = agents::which_all(name, path_var)
        .into_iter()
        .filter_map(|p| p.canonicalize().ok())
        .collect();
    let dir = exe.parent().map(|d| tilde(d, homes)).unwrap_or_default();
    match on_path.first() {
        None => {
            report.fix(
                format!("export PATH=\"{dir}:$PATH\""),
                "add it to your shell profile",
            );
            Some(Row::new(
                Mark::Warn,
                "PATH",
                "—",
                format!("{name} not on PATH"),
                format!("{dir} is not on PATH"),
            ))
        }
        Some(first) if first != exe => Some(Row::new(
            Mark::Warn,
            "PATH",
            "—",
            format!("{name} is shadowed"),
            format!(
                "`{name}` runs {}, not {} · remove the older copy or reorder PATH",
                tilde(first, homes),
                tilde(exe, homes)
            ),
        )),
        Some(_) => None,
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

    fn cells(rows: &[Row]) -> Vec<(Mark, &str, &str)> {
        rows.iter()
            .map(|r| (r.mark, r.name.as_str(), r.note.as_str()))
            .collect()
    }

    #[test]
    fn shared_folders_are_reported_once_with_every_agent_that_reads_them() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let homes = Homes::at(home.path());
        // `koi setup --agent claude --agent codex` creates ~/.claude but never ~/.codex.
        for skill in ["junji", "koi", "yokai"] {
            install(&home.path().join(".claude/skills"), skill);
            install(&home.path().join(".agents/skills"), skill);
        }
        let mut report = Report::default();
        let rows = skill_rows(&mut report, repo.path(), &homes, None);
        assert_eq!(
            cells(&rows),
            vec![
                (
                    Mark::Good,
                    "junji",
                    "Claude Code, OpenCode · ~/.claude/skills/junji"
                ),
                (
                    Mark::Good,
                    "junji",
                    "Codex, Cursor, Gemini CLI · ~/.agents/skills/junji"
                ),
                (
                    Mark::Good,
                    "koi",
                    "Claude Code, OpenCode · ~/.claude/skills/koi"
                ),
                (
                    Mark::Good,
                    "koi",
                    "Codex, Cursor, Gemini CLI · ~/.agents/skills/koi"
                ),
                (
                    Mark::Good,
                    "yokai helper",
                    "Claude Code, OpenCode · ~/.claude/skills/yokai"
                ),
                (
                    Mark::Good,
                    "yokai helper",
                    "Codex, Cursor, Gemini CLI · ~/.agents/skills/yokai"
                ),
            ]
        );
        assert!(report.fixes.is_empty(), "{:?}", report.fixes);
    }

    #[test]
    fn detected_agents_without_a_copy_are_named() {
        let home = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();
        let homes = Homes::at(home.path());
        std::fs::create_dir_all(home.path().join(".claude")).unwrap();
        install(&home.path().join(".agents/skills"), "junji");
        install(&home.path().join(".agents/skills"), "koi");
        let mut report = Report::default();
        let rows = skill_rows(&mut report, repo.path(), &homes, None);
        assert_eq!(
            cells(&rows),
            vec![
                (
                    Mark::Good,
                    "junji",
                    "Codex, Cursor, OpenCode, Gemini CLI · ~/.agents/skills/junji"
                ),
                (Mark::Warn, "junji", "Claude Code"),
                (
                    Mark::Good,
                    "koi",
                    "Codex, Cursor, OpenCode, Gemini CLI · ~/.agents/skills/koi"
                ),
                (Mark::Warn, "koi", "Claude Code"),
                (
                    Mark::Absent,
                    "yokai helper",
                    "Claude Code · koi setup --agent claude"
                ),
            ]
        );
        assert_eq!(
            report.fixes,
            [(
                "koi setup --agent claude".to_string(),
                "Claude Code has no junji skill · Claude Code has no koi skill".to_string()
            )]
        );
    }

    #[test]
    fn no_junji_anywhere_fails_and_says_what_to_run() {
        let home = tempfile::tempdir().unwrap();
        let report = gather(home.path(), &Homes::at(home.path()), None, None, None);
        let skills = &report.sections[1];
        assert_eq!(cells(&skills.rows), vec![(Mark::Bad, "junji", "")]);
        let shown = panel::text(&verdict(&report, false));
        assert!(shown.contains("✗ Not ready  1 problem"), "{shown}");
        assert!(shown.contains("Next  koi setup"), "{shown}");
    }

    #[test]
    fn a_fix_is_listed_once_with_every_reason() {
        let mut report = Report::default();
        report.fix("koi update", "yokai differs from koi");
        report.fix("koi setup --sync", "a skill is behind this koi");
        report.fix("koi setup --sync", "a skill is behind this koi");
        report.fix("koi setup --sync", "a skill has no version");
        assert_eq!(
            report.fixes,
            [
                ("koi update".into(), "yokai differs from koi".into()),
                (
                    "koi setup --sync".to_string(),
                    "a skill is behind this koi · a skill has no version".to_string()
                ),
            ]
        );
        report.sections.push(Section {
            title: "Binaries",
            hint: "",
            rows: vec![
                Row::new(Mark::Behind, "yokai", "0.0.1", "differs from koi", ""),
                Row::new(Mark::Good, "koi", VERSION, "this binary", ""),
            ],
        });
        let shown = panel::text(&verdict(&report, false));
        assert!(shown.contains("⚠ Ready  with 1 warning\n"), "{shown}");
        let shown = panel::text(&verdict(&report, true));
        assert!(shown.contains("1 problem, 1 warning"), "{shown}");
    }
}
