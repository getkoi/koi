//! Bare `koi`, for a person at a terminal (framework ADR-0017): what is installed, what is
//! behind, and the one thing to do next. It reads what `koi doctor` reads, never goes online
//! and never changes anything; `koi doctor` stays the full check with an exit code.

use crate::doctor;
use crate::setup::tilde;
use crate::ui::{self, accent, bad, bold, ink, mute, ok, span, warn};
use crate::VERSION;
use anyhow::{Context, Result};
use koi_shared::acp_agents::{self, NotInstalled, Source};
use koi_shared::agents::Homes;
use ratatui::crossterm::cursor::MoveTo;
use ratatui::crossterm::execute;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, Widget};
use ratatui::{TerminalOptions, Viewport};
use std::ffi::OsStr;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    /// Installed and current.
    Good,
    /// Works, but something newer or matching exists.
    Behind,
    /// Not there, and that is allowed.
    Absent,
    /// Broken, or required and not there.
    Bad,
}

#[derive(Debug, PartialEq, Eq)]
struct Row {
    mark: Mark,
    name: String,
    version: String,
    place: String,
    note: String,
}

#[derive(Debug, PartialEq, Eq)]
struct Section {
    title: &'static str,
    rows: Vec<Row>,
}

/// What to do next: a command, and why. The lowest `rank` found wins.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Next {
    rank: u8,
    command: String,
    why: String,
}

#[derive(Debug)]
struct Status {
    /// A newer koi release, from the daily cache.
    newer: Option<String>,
    sections: Vec<Section>,
    next: Next,
}

/// What `gather` cannot read from `homes` and `repo`: the yokai found and the cached release.
struct Found {
    yokai: Option<(String, Option<String>)>,
    newer: Option<String>,
}

fn suggest(next: &mut Next, rank: u8, command: impl Into<String>, why: impl Into<String>) {
    if rank < next.rank {
        *next = Next {
            rank,
            command: command.into(),
            why: why.into(),
        };
    }
}

fn gather(homes: &Homes, repo: &Path, path_var: Option<&OsStr>, found: Found) -> Status {
    let mut next = Next {
        rank: u8::MAX,
        command: "/junji begin".into(),
        why: "in your agent's chat, inside a project".into(),
    };
    if let Some(version) = &found.newer {
        suggest(&mut next, 1, "koi update", format!("koi {version} is out"));
    }

    // Skills: each copy once, with the agents that read it.
    let skills = doctor::skills(repo, homes, path_var);
    let skill_name = |skill: &koi_shared::agents::Skill| {
        if skill.optional {
            format!("{} helper", skill.name)
        } else {
            skill.name.to_string()
        }
    };
    let mut rows = Vec::new();
    if !skills.junji_somewhere {
        suggest(
            &mut next,
            0,
            "koi setup",
            "the junji skill is not installed for any agent",
        );
        rows.push(Row {
            mark: Mark::Bad,
            name: "junji".into(),
            version: "—".into(),
            place: "no agent has it".into(),
            note: "koi setup".into(),
        });
    }
    // One row per skill and version: copies in several folders at one version read as one.
    let mut groups: Vec<(koi_shared::agents::Skill, Option<String>, Vec<&str>)> = Vec::new();
    for copy in &skills.copies {
        match groups
            .iter_mut()
            .find(|(skill, version, _)| *skill == copy.skill && *version == copy.version)
        {
            Some((_, _, agents)) => agents.extend(&copy.agents),
            None => groups.push((copy.skill, copy.version.clone(), copy.agents.clone())),
        }
    }
    for (skill, version, agents) in groups {
        let agents = agents.join(", ");
        let (mark, place, note) = match version.as_deref() {
            Some(v) if v == VERSION => (Mark::Good, "current", agents),
            Some(_) => {
                suggest(
                    &mut next,
                    3,
                    "koi setup --sync",
                    "a skill is behind this koi",
                );
                (
                    Mark::Behind,
                    "behind koi",
                    format!("{agents} → koi setup --sync"),
                )
            }
            None => (Mark::Behind, "no version", agents),
        };
        rows.push(Row {
            mark,
            name: skill_name(&skill),
            version: version.unwrap_or_else(|| "—".into()),
            place: place.into(),
            note,
        });
    }
    for (skill, agent) in &skills.lacking {
        let command = format!("koi setup --agent {}", agent.id);
        let mark = if skill.optional {
            Mark::Absent
        } else {
            if skills.junji_somewhere {
                suggest(
                    &mut next,
                    4,
                    command.clone(),
                    format!("{} has no junji skill", agent.name),
                );
            }
            Mark::Behind
        };
        rows.push(Row {
            mark,
            name: skill_name(skill),
            version: "—".into(),
            place: if skill.optional {
                "optional, not installed".into()
            } else {
                "not installed".into()
            },
            note: if skill.optional {
                agent.name.into()
            } else {
                format!("{} → {command}", agent.name)
            },
        });
    }
    let mut sections = vec![Section {
        title: "Skills",
        rows,
    }];

    // The driver.
    let row = match found.yokai {
        Some((place, Some(version))) if version == VERSION => Row {
            mark: Mark::Good,
            name: "yokai".into(),
            version,
            place,
            note: "current".into(),
        },
        Some((place, Some(version))) => {
            suggest(&mut next, 2, "koi update", "yokai differs from koi");
            Row {
                mark: Mark::Behind,
                name: "yokai".into(),
                version,
                place,
                note: "differs from koi → koi update".into(),
            }
        }
        Some((place, None)) => Row {
            mark: Mark::Bad,
            name: "yokai".into(),
            version: "—".into(),
            place,
            note: "reports no version → koi setup".into(),
        },
        None => Row {
            mark: Mark::Absent,
            name: "yokai".into(),
            version: "—".into(),
            place: "not installed".into(),
            note: "optional → koi setup".into(),
        },
    };
    sections.push(Section {
        title: "Driver",
        rows: vec![row],
    });

    // ACP agents that resolve, from PATH or a `koi agents install`; never the network.
    if let Some(dir) = acp_agents::agents_dir() {
        let registry = acp_agents::cached_registry();
        let mut rows = Vec::new();
        for name in crate::agents::reported_names(&dir) {
            match acp_agents::resolve(&name, path_var, Some(&dir)) {
                Ok(resolved) => match &resolved.source {
                    Source::Path => rows.push(Row {
                        mark: Mark::Good,
                        name,
                        version: "—".into(),
                        place: "PATH".into(),
                        note: tilde(&resolved.program, homes),
                    }),
                    Source::Registry(record) => {
                        let update = registry
                            .as_ref()
                            .and_then(|r| acp_agents::update_available(r, record));
                        let short = resolved.known.short().to_string();
                        if update.is_some() {
                            suggest(
                                &mut next,
                                6,
                                format!("koi agents update {short}"),
                                format!("{short} has a newer version"),
                            );
                        }
                        rows.push(Row {
                            mark: if update.is_some() {
                                Mark::Behind
                            } else {
                                Mark::Good
                            },
                            name,
                            version: record.version.clone(),
                            place: "koi agents".into(),
                            note: match update {
                                Some(v) => format!("{v} available → koi agents update {short}"),
                                None => "current".into(),
                            },
                        });
                    }
                },
                Err(NotInstalled::Broken(_, why)) => {
                    suggest(
                        &mut next,
                        5,
                        format!("koi agents install {name}"),
                        format!("the {name} install is broken"),
                    );
                    rows.push(Row {
                        mark: Mark::Bad,
                        note: format!("{why} → koi agents install {name}"),
                        name,
                        version: "—".into(),
                        place: "broken install".into(),
                    });
                }
                Err(_) => {}
            }
        }
        if rows.is_empty() {
            rows.push(Row {
                mark: Mark::Absent,
                name: "none".into(),
                version: "—".into(),
                place: "not on PATH".into(),
                note: "koi agents list".into(),
            });
        }
        sections.push(Section {
            title: "ACP agents",
            rows,
        });
    }

    // The junji project in this directory, if there is one.
    let board = repo.join(koi_board::DEFAULT_BOARD);
    let row = if board.is_file() {
        Some(match koi_board::status(&board) {
            Ok(status) => {
                let action = status["nextAction"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string();
                if !action.is_empty() {
                    suggest(&mut next, 7, action.clone(), "in your agent's chat");
                }
                Row {
                    mark: Mark::Good,
                    name: ".koi/".into(),
                    version: format!("{}/{} phases", status["completed"], status["total"]),
                    place: status["phase"]["title"]
                        .as_str()
                        .unwrap_or("every phase is done")
                        .into(),
                    note: if action.is_empty() {
                        String::new()
                    } else {
                        format!("next: {action}")
                    },
                }
            }
            Err(e) => Row {
                mark: Mark::Bad,
                name: ".koi/".into(),
                version: "—".into(),
                place: "the board does not load".into(),
                note: format!("{e:#}").lines().next().unwrap_or_default().into(),
            },
        })
    } else if repo.join(".koi/run").is_dir() {
        Some(Row {
            mark: Mark::Absent,
            name: ".koi/".into(),
            version: "—".into(),
            place: "no JSON board".into(),
            note: "koi doctor".into(),
        })
    } else {
        None
    };
    if let Some(row) = row {
        sections.push(Section {
            title: "This repository",
            rows: vec![row],
        });
    }

    Status {
        newer: found.newer,
        sections,
        next,
    }
}

/// `text` in exactly `width` columns: padded, or cut with an ellipsis.
fn fit(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return format!("{text:<width$}");
    }
    let cut: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{cut}…")
}

/// The widest the place column gets, and where a row's place starts: after the mark (6
/// columns), the name (14) and the version (16).
const PLACE_MAX: usize = 26;
const NOTE_INDENT: usize = 36;
/// Where a note that went under its row starts: under the version.
const WRAP_INDENT: usize = 20;

fn lines(status: &Status, width: u16) -> Vec<Line<'static>> {
    let mut top = vec![span("  koi", bold()), span(format!("  {VERSION}"), mute())];
    if let Some(newer) = &status.newer {
        top.push(span(format!("    ↑ {newer} is out"), warn()));
        top.push(span("  → koi update", mute()));
    }
    let mut lines = vec![
        Line::default(),
        ui::header(width, Duration::ZERO, "status"),
        Line::default(),
        Line::from(top),
    ];
    for section in &status.sections {
        lines.push(Line::default());
        lines.push(Line::from(span(format!("  {}", section.title), mute())));
        // Columns line up within a section. A note that does not fit beside its row goes on
        // a line of its own under it, so nothing is cut at the right edge.
        let place_width = section
            .rows
            .iter()
            .map(|r| r.place.chars().count())
            .max()
            .unwrap_or(0)
            .min(PLACE_MAX)
            + 2;
        let note_at = NOTE_INDENT + place_width;
        for row in &section.rows {
            let (mark, style) = match row.mark {
                Mark::Good => ("✓", ok()),
                Mark::Behind => ("↑", warn()),
                Mark::Absent => ("·", mute()),
                Mark::Bad => ("✗", bad()),
            };
            let quiet = matches!(row.mark, Mark::Good | Mark::Absent);
            let note_style = if quiet { mute() } else { style };
            let beside = note_at + row.note.chars().count() <= width as usize;
            let mut spans = vec![
                span(format!("    {mark} "), style),
                span(
                    fit(&row.name, 14),
                    if row.mark == Mark::Absent {
                        mute()
                    } else {
                        ink()
                    },
                ),
                span(fit(&row.version, 16), ink()),
                span(fit(&row.place, place_width), mute()),
            ];
            if beside {
                spans.push(span(row.note.clone(), note_style));
            }
            lines.push(Line::from(spans));
            if !beside {
                lines.push(Line::from(vec![
                    span(" ".repeat(WRAP_INDENT), ink()),
                    span(row.note.clone(), note_style),
                ]));
            }
        }
    }
    lines.extend([
        Line::default(),
        Line::from(vec![
            span("  Next  ", mute()),
            span(status.next.command.clone(), accent()),
            span(format!("   {}", status.next.why), mute()),
        ]),
        Line::from(span(
            "        koi doctor checks in depth · koi --help lists the commands",
            mute(),
        )),
        Line::default(),
    ]);
    lines
}

pub fn run() -> Result<ExitCode> {
    let homes = crate::homes()?;
    let repo = std::env::current_dir()?;
    let path_var = std::env::var_os("PATH");
    // The panel shows the newer release itself, so the once-a-day stderr notice is spent here;
    // asking for it is also what refreshes the cache in the background.
    if koi_shared::notify::allowed(true) {
        let _ = koi_shared::notify::notice(VERSION);
    }
    let found = Found {
        yokai: crate::yokai::find().map(|p| (tilde(&p, &homes), crate::yokai::version(&p))),
        newer: koi_shared::notify::cached_newer(VERSION),
    };
    let status = gather(&homes, &repo, path_var.as_deref(), found);

    // One row of live region under the panel: the lines go into the scrollback above it, so a
    // panel taller than the window scrolls like any output.
    let mut terminal = ratatui::try_init_with_options(TerminalOptions {
        viewport: Viewport::Inline(1),
    })
    .context("could not open the terminal")?;
    let width = terminal.size().map_or(80, |s| s.width);
    let pause = if ui::reduced_motion() {
        Duration::ZERO
    } else {
        Duration::from_millis(14)
    };
    let mut printed = Ok(());
    for line in lines(&status, width) {
        printed = terminal.insert_before(1, |buf| Paragraph::new(line).render(buf.area, buf));
        if printed.is_err() {
            break;
        }
        std::thread::sleep(pause);
    }
    let mut top = 0;
    let drawn = terminal.draw(|f| top = f.area().y);
    ratatui::restore();
    printed?;
    drawn?;
    execute!(std::io::stdout(), MoveTo(0, top))?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(dir: &Path, name: &str, version: &str) {
        std::fs::create_dir_all(dir.join(name)).unwrap();
        std::fs::write(
            dir.join(name).join("SKILL.md"),
            format!("---\nmetadata:\n  version: \"{version}\"\n---\n"),
        )
        .unwrap();
    }

    fn nothing() -> Found {
        Found {
            yokai: None,
            newer: None,
        }
    }

    fn text(status: &Status) -> String {
        text_at(status, 100)
    }

    fn text_at(status: &Status, width: u16) -> String {
        lines(status, width)
            .iter()
            .map(|l| {
                l.spans
                    .iter()
                    .map(|s| s.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn section<'a>(status: &'a Status, title: &str) -> &'a [Row] {
        &status
            .sections
            .iter()
            .find(|s| s.title == title)
            .unwrap_or_else(|| panic!("no {title} section"))
            .rows
    }

    #[test]
    fn an_empty_machine_is_told_to_run_setup() {
        let home = tempfile::tempdir().unwrap();
        let status = gather(&Homes::at(home.path()), home.path(), None, nothing());
        assert_eq!(status.next.command, "koi setup");
        let skills = section(&status, "Skills");
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].mark, Mark::Bad);
        assert_eq!(section(&status, "Driver")[0].mark, Mark::Absent);
        assert!(status.sections.iter().all(|s| s.title != "This repository"));
        let shown = text(&status);
        assert!(shown.contains("✗ junji"), "{shown}");
        assert!(shown.contains("Next  koi setup"), "{shown}");
    }

    #[test]
    fn a_current_install_points_at_junji_begin() {
        let home = tempfile::tempdir().unwrap();
        for skill in ["junji", "yokai"] {
            install(&home.path().join(".claude/skills"), skill, VERSION);
        }
        let found = Found {
            yokai: Some(("~/.cargo/bin/yokai".into(), Some(VERSION.into()))),
            newer: None,
        };
        let status = gather(&Homes::at(home.path()), home.path(), None, found);
        assert_eq!(status.next.command, "/junji begin");
        let skills = section(&status, "Skills");
        assert_eq!(
            skills
                .iter()
                .map(|r| (r.mark, r.name.as_str(), r.note.as_str()))
                .collect::<Vec<_>>(),
            [
                (Mark::Good, "junji", "Claude Code, OpenCode"),
                (Mark::Good, "yokai helper", "Claude Code, OpenCode"),
            ]
        );
        assert_eq!(section(&status, "Driver")[0].mark, Mark::Good);
        assert!(!text(&status).contains("is out"));
    }

    #[test]
    fn the_most_urgent_thing_wins_the_next_line() {
        let home = tempfile::tempdir().unwrap();
        install(&home.path().join(".claude/skills"), "junji", "0.0.1");
        let homes = Homes::at(home.path());
        // A stale skill alone: re-sync it. Copies at one version share a row; the stale one
        // gets its own.
        install(&home.path().join(".agents/skills"), "junji", VERSION);
        let status = gather(&homes, home.path(), None, nothing());
        assert_eq!(status.next.command, "koi setup --sync");
        let skills = section(&status, "Skills");
        assert_eq!(
            skills
                .iter()
                .take(2)
                .map(|r| (r.mark, r.version.as_str(), r.note.as_str()))
                .collect::<Vec<_>>(),
            [
                (
                    Mark::Behind,
                    "0.0.1",
                    "Claude Code, OpenCode → koi setup --sync"
                ),
                (Mark::Good, VERSION, "Codex, Cursor, Gemini CLI"),
            ]
        );
        // A yokai at another version outranks it, and a newer koi release outranks both.
        let found = Found {
            yokai: Some(("~/bin/yokai".into(), Some("0.0.1".into()))),
            newer: None,
        };
        let status = gather(&homes, home.path(), None, found);
        assert_eq!(
            (status.next.command.as_str(), status.next.why.as_str()),
            ("koi update", "yokai differs from koi")
        );
        let found = Found {
            yokai: Some(("~/bin/yokai".into(), Some("0.0.1".into()))),
            newer: Some("9.9.9".into()),
        };
        let status = gather(&homes, home.path(), None, found);
        assert_eq!(status.next.why, "koi 9.9.9 is out");
        let shown = text(&status);
        assert!(shown.contains("↑ 9.9.9 is out  → koi update"), "{shown}");
        assert!(shown.contains("↑ yokai"), "{shown}");
    }

    #[test]
    fn a_detected_agent_without_junji_is_named() {
        let home = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(home.path().join(".claude")).unwrap();
        install(&home.path().join(".agents/skills"), "junji", VERSION);
        let status = gather(&Homes::at(home.path()), home.path(), None, nothing());
        assert_eq!(status.next.command, "koi setup --agent claude");
        let shown = text(&status);
        assert!(
            shown.contains("Claude Code → koi setup --agent claude"),
            "{shown}"
        );
        assert!(shown.contains("optional, not installed"), "{shown}");
    }

    #[test]
    fn a_board_here_sets_the_next_action() {
        let home = tempfile::tempdir().unwrap();
        install(&home.path().join(".claude/skills"), "junji", VERSION);
        let repo = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(repo.path().join(".koi/run")).unwrap();
        let homes = Homes::at(home.path());

        let status = gather(&homes, repo.path(), None, nothing());
        assert_eq!(
            section(&status, "This repository")[0].place,
            "no JSON board"
        );

        std::fs::write(
            repo.path().join(koi_board::DEFAULT_BOARD),
            r#"{"nextAction": "/junji next", "tasks": [
                {"id": "P1", "title": "Export orders", "status": "done"},
                {"id": "P2", "title": "Add the CSV writer", "status": "todo"}]}"#,
        )
        .unwrap();
        let status = gather(&homes, repo.path(), None, nothing());
        let row = &section(&status, "This repository")[0];
        assert_eq!(
            (row.mark, row.version.as_str(), row.place.as_str()),
            (Mark::Good, "1/2 phases", "Add the CSV writer"),
            "{row:?}"
        );
        assert_eq!(status.next.command, "/junji next");

        std::fs::write(repo.path().join(koi_board::DEFAULT_BOARD), "not json").unwrap();
        let status = gather(&homes, repo.path(), None, nothing());
        assert_eq!(section(&status, "This repository")[0].mark, Mark::Bad);
    }

    #[test]
    fn a_note_that_does_not_fit_goes_under_its_row() {
        let home = tempfile::tempdir().unwrap();
        for dir in [".claude/skills", ".agents/skills", ".cursor/skills"] {
            install(&home.path().join(dir), "junji", VERSION);
            install(&home.path().join(dir), "yokai", VERSION);
        }
        let status = gather(&Homes::at(home.path()), home.path(), None, nothing());
        let agents = "Claude Code, OpenCode, Codex, Gemini CLI, Cursor";
        let wide = text_at(&status, 120);
        assert!(wide.contains(&format!("current  {agents}")), "{wide}");
        let narrow = text_at(&status, 80);
        assert!(
            narrow.contains(&format!("current  \n{}{agents}", " ".repeat(WRAP_INDENT))),
            "{narrow}"
        );
        for line in narrow.lines() {
            assert!(line.chars().count() <= 80, "{line}");
        }
    }

    #[test]
    fn long_cells_are_cut_to_their_column() {
        assert_eq!(fit("junji", 8), "junji   ");
        assert_eq!(fit("Codex, Cursor, Gemini CLI", 10), "Codex, Cu…");
        assert_eq!(fit("été", 3), "été");
    }
}
