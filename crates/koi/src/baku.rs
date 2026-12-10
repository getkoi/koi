//! `koi baku`: read the sessions the baku skill keeps in `.baku/`, in the directory the agent
//! was started in (framework ADR-0022).
//!
//! Read-only. The skill writes `INDEX.md`, `ARCHIVE.md`, `MEMORY.md`, `threads/` and `briefs/` in a session
//! folder; this command lists the sessions and prints one session's threads, runs and pending
//! decisions, or one thread or brief. It never writes, so a session works without koi.

use anyhow::{bail, ensure, Context, Result};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

/// Overrides the sessions folder, like `--dir`.
pub const DIR_ENV: &str = "KOI_BAKU_DIR";

#[derive(clap::Args, Debug)]
pub struct Args {
    /// Folder holding the sessions [default: $KOI_BAKU_DIR, else the nearest .baku here or above].
    #[arg(long, global = true, value_name = "DIR")]
    dir: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(clap::Subcommand, Debug)]
enum Command {
    /// List the sessions, newest first (the default).
    List {
        /// Print one JSON array instead of text.
        #[arg(long)]
        json: bool,
    },
    /// Show one session's threads, runs and pending decisions.
    Show {
        /// Session id or a unique prefix of it [default: the newest session].
        session: Option<String>,
        /// Also print the archived threads and runs (`ARCHIVE.md`).
        #[arg(long)]
        all: bool,
        /// Print one JSON object instead of text (always with the archive).
        #[arg(long)]
        json: bool,
    },
    /// Print one thread of a session.
    Thread {
        /// Thread id, as the Threads table lists it.
        id: String,
        /// Session id or a unique prefix of it [default: the newest session].
        #[arg(long)]
        session: Option<String>,
    },
    /// Print the harvested brief of one thread.
    Brief {
        /// Thread id, as the Threads table lists it.
        id: String,
        /// Session id or a unique prefix of it [default: the newest session].
        #[arg(long)]
        session: Option<String>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Thread {
    pub id: String,
    pub state: String,
    pub title: String,
    pub stands: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Run {
    pub id: String,
    pub kind: String,
    pub state: String,
    pub thread: String,
    pub repository: String,
    pub branch: String,
    pub result: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Pending {
    pub id: String,
    pub run: String,
    pub thread: String,
    pub decision: String,
}

/// A topic of `MEMORY.md` that has no thread yet, and how many notes carry it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Topic {
    pub id: String,
    pub notes: usize,
}

/// One session folder, as its `INDEX.md` describes it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Session {
    pub id: String,
    pub path: PathBuf,
    /// The working directory the session started in, when the index names it.
    pub directory: Option<String>,
    /// The agent's transcript of the session, when the index names it.
    pub transcript: Option<String>,
    /// Seconds since the epoch when `INDEX.md` last changed.
    pub updated: u64,
    /// The topics of `MEMORY.md` that are not threads, most notes first.
    pub topics: Vec<Topic>,
    pub threads: Vec<Thread>,
    pub runs: Vec<Run>,
    pub pending: Vec<Pending>,
    /// Rows moved to `ARCHIVE.md`: harvested threads and their finished runs.
    pub archived_threads: Vec<Thread>,
    pub archived_runs: Vec<Run>,
}

/// The rows of every table in an index, keyed by the lowercase `##` heading above it. The
/// header row and the `---` row are dropped; cells lose their backticks.
fn tables(text: &str) -> Vec<(String, Vec<Vec<String>>)> {
    let mut found: Vec<(String, Vec<Vec<String>>)> = Vec::new();
    let mut header_seen = false;
    for line in text.lines() {
        let line = line.trim();
        if let Some(heading) = line.strip_prefix("## ") {
            found.push((heading.trim().to_lowercase(), Vec::new()));
            header_seen = false;
            continue;
        }
        let Some((_, rows)) = found.last_mut() else {
            continue;
        };
        let Some(inner) = line.strip_prefix('|') else {
            continue;
        };
        let cells: Vec<String> = inner
            .strip_suffix('|')
            .unwrap_or(inner)
            .split('|')
            .map(|c| c.trim().trim_matches('`').trim().to_string())
            .collect();
        if !header_seen {
            header_seen = true;
            continue;
        }
        let rule = cells
            .iter()
            .all(|c| !c.is_empty() && c.chars().all(|ch| ch == '-' || ch == ':'));
        if !rule && cells.iter().any(|c| !c.is_empty()) {
            rows.push(cells);
        }
    }
    found
}

fn cell(row: &[String], at: usize) -> String {
    row.get(at).cloned().unwrap_or_default()
}

/// The value after `<label>:` in the lines above the first table, up to the end of its line.
fn header(text: &str, label: &str) -> Option<String> {
    text.lines()
        .take_while(|l| !l.starts_with("## "))
        .find_map(|l| l.split_once(label))
        .map(|(_, rest)| rest.trim().to_string())
        .filter(|v| !v.is_empty())
}

/// The thread, run and pending rows of an index or an archive.
fn rows(text: &str) -> (Vec<Thread>, Vec<Run>, Vec<Pending>) {
    let (mut threads, mut runs, mut pending) = (Vec::new(), Vec::new(), Vec::new());
    for (heading, table) in tables(text) {
        match heading.as_str() {
            "threads" => {
                threads = table
                    .iter()
                    .map(|r| Thread {
                        id: cell(r, 0),
                        state: cell(r, 1),
                        title: cell(r, 2),
                        stands: cell(r, 3),
                    })
                    .collect();
            }
            "runs" => {
                runs = table
                    .iter()
                    .map(|r| Run {
                        id: cell(r, 0),
                        kind: cell(r, 1),
                        state: cell(r, 2),
                        thread: cell(r, 3),
                        repository: cell(r, 4),
                        branch: cell(r, 5),
                        result: cell(r, 6),
                    })
                    .collect();
            }
            "pending" => {
                pending = table
                    .iter()
                    .map(|r| Pending {
                        id: cell(r, 0),
                        run: cell(r, 1),
                        thread: cell(r, 2),
                        decision: cell(r, 3),
                    })
                    .collect();
            }
            _ => {}
        }
    }
    (threads, runs, pending)
}

/// The topic of one `MEMORY.md` line: its first `#slug` word. `#session` is no topic, and a
/// line that is not a note (`- …`) has none.
fn topic(line: &str) -> Option<&str> {
    line.trim()
        .strip_prefix("- ")?
        .split_whitespace()
        .find_map(|word| word.strip_prefix('#'))
        .filter(|id| {
            *id != "session"
                && !id.is_empty()
                && id
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
}

/// Count the notes of each topic in the text of a `MEMORY.md`, leaving out the topics in
/// `threads`: their notes continue in the thread's own file.
pub fn topics(memory: &str, threads: &[&str]) -> Vec<Topic> {
    let mut found: Vec<Topic> = Vec::new();
    for id in memory.lines().filter_map(topic) {
        if threads.contains(&id) {
            continue;
        }
        match found.iter_mut().find(|t| t.id == id) {
            Some(t) => t.notes += 1,
            None => found.push(Topic {
                id: id.to_string(),
                notes: 1,
            }),
        }
    }
    found.sort_by(|a, b| b.notes.cmp(&a.notes).then_with(|| a.id.cmp(&b.id)));
    found
}

/// Read a session from the text of its `INDEX.md` and, when it has them, of its `ARCHIVE.md`
/// and `MEMORY.md`.
pub fn parse(
    id: &str,
    path: &Path,
    updated: u64,
    text: &str,
    archive: Option<&str>,
    memory: Option<&str>,
) -> Session {
    let (threads, runs, pending) = rows(text);
    let (archived_threads, archived_runs, _) = archive.map(rows).unwrap_or_default();
    let ids: Vec<&str> = threads
        .iter()
        .chain(&archived_threads)
        .map(|t| t.id.as_str())
        .collect();
    let topics = memory.map(|m| topics(m, &ids)).unwrap_or_default();
    Session {
        id: id.to_string(),
        path: path.to_path_buf(),
        directory: header(text, "Directory:"),
        transcript: header(text, "Transcript:"),
        updated,
        topics,
        threads,
        runs,
        pending,
        archived_threads,
        archived_runs,
    }
}

/// Every session under `root`, newest first. A folder without `INDEX.md` is not a session.
pub fn sessions(root: &Path) -> Result<Vec<Session>> {
    let entries = match fs::read_dir(root) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e).with_context(|| format!("reading {}", root.display())),
    };
    let mut found = Vec::new();
    for entry in entries {
        let path = entry?.path();
        let index = path.join("INDEX.md");
        let Ok(text) = fs::read_to_string(&index) else {
            continue;
        };
        let updated = fs::metadata(&index)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let Some(id) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let archive = fs::read_to_string(path.join("ARCHIVE.md")).ok();
        let memory = fs::read_to_string(path.join("MEMORY.md")).ok();
        found.push(parse(
            id,
            &path,
            updated,
            &text,
            archive.as_deref(),
            memory.as_deref(),
        ));
    }
    found.sort_by(|a, b| b.updated.cmp(&a.updated).then_with(|| a.id.cmp(&b.id)));
    Ok(found)
}

/// The session `wanted` names (exactly, or by a unique prefix), else the newest one.
fn pick(mut all: Vec<Session>, wanted: Option<&str>, root: &Path) -> Result<Session> {
    ensure!(
        !all.is_empty(),
        "no baku sessions in {}; run /baku in a coding agent to start one",
        root.display()
    );
    let Some(wanted) = wanted else {
        return Ok(all.remove(0));
    };
    if let Some(at) = all.iter().position(|s| s.id == wanted) {
        return Ok(all.remove(at));
    }
    let matches: Vec<usize> = (0..all.len())
        .filter(|&i| all[i].id.starts_with(wanted))
        .collect();
    match matches.as_slice() {
        [one] => Ok(all.remove(*one)),
        [] => bail!(
            "no baku session starts with `{wanted}` in {}",
            root.display()
        ),
        many => bail!(
            "`{wanted}` matches {} sessions: {}",
            many.len(),
            many.iter()
                .map(|&i| all[i].id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// "just now", "5m ago", "3h ago", "2d ago".
fn age(updated: u64, now: u64) -> String {
    let secs = now.saturating_sub(updated);
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{}m ago", secs / 60),
        3600..=86_399 => format!("{}h ago", secs / 3600),
        _ => format!("{}d ago", secs / 86_400),
    }
}

fn count(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

/// "3 topics · 4 threads (1 ripe) · 2 runs (1 running) · 1 pending".
fn summary(session: &Session) -> String {
    let ripe = session.threads.iter().filter(|t| t.state == "ripe").count();
    let running = session.runs.iter().filter(|r| r.state == "running").count();
    let mut threads = count(session.threads.len(), "thread");
    if ripe > 0 {
        threads.push_str(&format!(" ({ripe} ripe)"));
    }
    let mut parts = Vec::new();
    if !session.topics.is_empty() {
        parts.push(count(session.topics.len(), "topic"));
    }
    parts.push(threads);
    if !session.runs.is_empty() {
        let mut runs = count(session.runs.len(), "run");
        if running > 0 {
            runs.push_str(&format!(" ({running} running)"));
        }
        parts.push(runs);
    }
    if !session.pending.is_empty() {
        parts.push(format!("{} pending", session.pending.len()));
    }
    parts.join(" · ")
}

/// Rows as aligned columns, two spaces in; the last column is left ragged.
fn columns(rows: &[Vec<String>]) -> Vec<String> {
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..width)
        .map(|i| {
            rows.iter()
                .map(|r| r.get(i).map_or(0, |c| c.chars().count()))
                .max()
                .unwrap_or(0)
        })
        .collect();
    rows.iter()
        .map(|row| {
            let mut line = String::from(" ");
            for (i, text) in row.iter().enumerate() {
                line.push(' ');
                line.push_str(text);
                if i + 1 < row.len() {
                    let pad = widths[i] - text.chars().count() + 1;
                    line.push_str(&" ".repeat(pad));
                }
            }
            line.trim_end().to_string()
        })
        .collect()
}

fn dash(text: &str) -> String {
    if text.is_empty() {
        "—".into()
    } else {
        text.to_string()
    }
}

/// The text of `koi baku list`.
pub fn list_text(all: &[Session], root: &Path, now: u64) -> String {
    if all.is_empty() {
        return format!(
            "No baku sessions in {}. Run /baku in a coding agent started in this directory.\n",
            root.display()
        );
    }
    let rows: Vec<Vec<String>> = all
        .iter()
        .map(|s| {
            vec![
                s.id.clone(),
                age(s.updated, now),
                summary(s),
                s.directory.clone().unwrap_or_default(),
            ]
        })
        .collect();
    let mut out = format!("Baku sessions in {}\n\n", root.display());
    for line in columns(&rows) {
        out.push_str(&line);
        out.push('\n');
    }
    out.push_str("\nShow one with: koi baku show <session>\n");
    out
}

fn thread_rows(threads: &[Thread]) -> Vec<Vec<String>> {
    threads
        .iter()
        .map(|t| {
            vec![
                t.state.clone(),
                t.id.clone(),
                t.title.clone(),
                t.stands.clone(),
            ]
        })
        .collect()
}

fn run_rows(runs: &[Run]) -> Vec<Vec<String>> {
    runs.iter()
        .map(|r| {
            vec![
                r.id.clone(),
                r.kind.clone(),
                r.state.clone(),
                dash(&r.thread),
                dash(&r.repository),
                dash(&r.branch),
                r.result.clone(),
            ]
        })
        .collect()
}

/// The text of `koi baku show`; `all` adds the archived threads and runs.
pub fn show_text(session: &Session, now: u64, all: bool) -> String {
    let mut out = format!(
        "Session {}  ·  updated {}\n{}\n",
        session.id,
        age(session.updated, now),
        session.path.display()
    );
    if let Some(dir) = &session.directory {
        out.push_str(&format!("Started in {dir}\n"));
    }
    if let Some(transcript) = &session.transcript {
        out.push_str(&format!("Transcript {transcript}\n"));
    }
    let mut section = |title: &str, rows: Vec<Vec<String>>, empty: &str| {
        out.push_str(&format!("\n{title}\n"));
        if rows.is_empty() {
            out.push_str(&format!("  {empty}\n"));
        }
        for line in columns(&rows) {
            out.push_str(&line);
            out.push('\n');
        }
    };
    section(
        "Topics",
        session
            .topics
            .iter()
            .map(|t| vec![t.id.clone(), count(t.notes, "note")])
            .collect(),
        "none without a thread",
    );
    section("Threads", thread_rows(&session.threads), "none yet");
    section("Runs", run_rows(&session.runs), "none");
    section(
        "Pending",
        session
            .pending
            .iter()
            .map(|p| {
                vec![
                    p.id.clone(),
                    dash(&p.run),
                    p.thread.clone(),
                    p.decision.clone(),
                ]
            })
            .collect(),
        "nothing waits for a decision",
    );
    let archived = session.archived_threads.len() + session.archived_runs.len();
    if all && archived > 0 {
        section(
            "Archived threads",
            thread_rows(&session.archived_threads),
            "none",
        );
        section("Archived runs", run_rows(&session.archived_runs), "none");
    } else if archived > 0 {
        out.push_str(&format!(
            "\nArchived: {}, {}. Show them with --all.\n",
            count(session.archived_threads.len(), "thread"),
            count(session.archived_runs.len(), "run")
        ));
    }
    out
}

/// The file of a thread (`threads/<id>.md`) or of its brief (`briefs/<id>.md`).
fn document(session: &Session, folder: &str, id: &str) -> Result<String> {
    ensure!(
        !id.is_empty() && !id.contains(['/', '\\']) && id != "." && id != "..",
        "`{id}` is not a thread id"
    );
    let path = session.path.join(folder).join(format!("{id}.md"));
    fs::read_to_string(&path).with_context(|| {
        let known: Vec<&str> = session.threads.iter().map(|t| t.id.as_str()).collect();
        format!(
            "{} does not exist; threads of this session: {}",
            path.display(),
            if known.is_empty() {
                "none".to_string()
            } else {
                known.join(", ")
            }
        )
    })
}

fn root(args: &Args) -> Result<PathBuf> {
    if let Some(dir) = &args.dir {
        return Ok(dir.clone());
    }
    if let Some(dir) = std::env::var_os(DIR_ENV).filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(dir));
    }
    let here = std::env::current_dir().context("reading the current directory")?;
    Ok(nearest(&here))
}

/// The `.baku` folder of `here` or of the closest directory above it that has one; the one
/// `here` would hold when none exists yet.
fn nearest(here: &Path) -> PathBuf {
    here.ancestors()
        .map(|dir| dir.join(".baku"))
        .find(|dir| dir.is_dir())
        .unwrap_or_else(|| here.join(".baku"))
}

pub fn run(args: &Args) -> Result<ExitCode> {
    let root = root(args)?;
    let all = sessions(&root)?;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    match args
        .command
        .as_ref()
        .unwrap_or(&Command::List { json: false })
    {
        Command::List { json: true } => println!("{}", serde_json::to_string(&all)?),
        Command::List { json: false } => print!("{}", list_text(&all, &root, now)),
        Command::Show {
            session,
            all: archive,
            json,
        } => {
            let session = pick(all, session.as_deref(), &root)?;
            if *json {
                println!("{}", serde_json::to_string(&session)?);
            } else {
                print!("{}", show_text(&session, now, *archive));
            }
        }
        Command::Thread { id, session } => {
            let session = pick(all, session.as_deref(), &root)?;
            print!("{}", document(&session, "threads", id)?);
        }
        Command::Brief { id, session } => {
            let session = pick(all, session.as_deref(), &root)?;
            print!("{}", document(&session, "briefs", id)?);
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = "\
# Baku session

Started: 2026-12-09 10:00 · Directory: /work/koi
Transcript: /home/.claude/projects/work-koi/abc-123.jsonl

## Threads

| id | state | title | where it stands |
| --- | --- | --- | --- |
| `build-cache` | ripe | Build cache | Keyed by lockfile; storage undecided |
| notices | open | Notices | |

## Runs

| id | kind | state | thread | repository | branch | result |
| --- | --- | --- | --- | --- | --- | --- |
| r1 | investigation | done | notices | — | — | Three call sites, all in `site/` |
| r2 | plan | running | build-cache | /work/koi | baku/build-cache-r2 | |

## Pending

| id | run | thread | decision |
|:---|:---:|---|---|
| p1 | r2 | build-cache | Which spec format? |
";

    const MEMORY: &str = "\
# Memory

- 2026-12-10 #session repo: /work/koi (user)
- 2026-12-10 #offline-mode idea: cache the registry (user)
- 2026-12-10 #notices idea: one line per event (user)
- 2026-12-11 #offline-mode question: how stale may it be? (inferred)
- 2026-12-11 #pricing idea: per seat (user)
- 2026-12-11 #old-idea decision: dropped (user)
not a note #ignored
";

    const ARCHIVE: &str = "\
# Baku session archive

## Threads

| id | state | title | where it stands |
| --- | --- | --- | --- |
| old-idea | harvested | Old idea | Brief written |

## Runs

| id | kind | state | thread | repository | branch | result |
| --- | --- | --- | --- | --- | --- | --- |
| r0 | consolidation | done | — | — | — | Two notes corrected |
";

    fn session() -> Session {
        parse(
            "abc-123",
            Path::new("/work/koi/.baku/abc-123"),
            1_000,
            INDEX,
            Some(ARCHIVE),
            Some(MEMORY),
        )
    }

    #[test]
    fn an_index_is_read_table_by_table() {
        let s = session();
        assert_eq!(s.directory.as_deref(), Some("/work/koi"));
        assert_eq!(
            s.threads[0],
            Thread {
                id: "build-cache".into(),
                state: "ripe".into(),
                title: "Build cache".into(),
                stands: "Keyed by lockfile; storage undecided".into(),
            }
        );
        assert_eq!(s.threads[1].stands, "");
        assert_eq!(s.runs.len(), 2);
        assert_eq!(s.runs[1].branch, "baku/build-cache-r2");
        assert_eq!(s.runs[0].result, "Three call sites, all in `site/");
        assert_eq!(s.pending[0].decision, "Which spec format?");
        assert_eq!(
            s.transcript.as_deref(),
            Some("/home/.claude/projects/work-koi/abc-123.jsonl")
        );
        assert_eq!(s.archived_threads[0].id, "old-idea");
        assert_eq!(s.archived_runs[0].kind, "consolidation");
    }

    #[test]
    fn the_template_is_an_empty_session() {
        let template = include_str!("../../../skills/baku/templates/INDEX.md");
        let archive = include_str!("../../../skills/baku/templates/ARCHIVE.md");
        let s = parse(
            "new",
            Path::new("/x"),
            0,
            template,
            Some(archive),
            Some(include_str!("../../../skills/baku/templates/MEMORY.md")),
        );
        assert!(s.topics.is_empty(), "{:?}", s.topics);
        assert!(s.archived_threads.is_empty() && s.archived_runs.is_empty());
        assert_eq!(
            s.transcript.as_deref(),
            Some("<path of the agent's transcript of this session>")
        );
        assert!(s.threads.is_empty() && s.runs.is_empty() && s.pending.is_empty());
        assert_eq!(s.directory.as_deref(), Some("<working directory>"));
    }

    #[test]
    fn topics_are_the_tags_of_memory_that_have_no_thread() {
        let s = session();
        let got: Vec<(&str, usize)> = s.topics.iter().map(|t| (t.id.as_str(), t.notes)).collect();
        assert_eq!(got, [("offline-mode", 2), ("pricing", 1)]);
        assert!(summary(&s).starts_with("2 topics · "), "{}", summary(&s));
        let text = show_text(&s, 1_000, false);
        assert!(
            text.contains("Topics\n  offline-mode  2 notes\n  pricing       1 note\n"),
            "{text}"
        );
    }

    #[test]
    fn the_sessions_folder_is_the_nearest_one_above() {
        let root = tempfile::tempdir().unwrap();
        let deep = root.path().join("a/b");
        fs::create_dir_all(&deep).unwrap();
        assert_eq!(nearest(&deep), deep.join(".baku"));
        fs::create_dir_all(root.path().join("a/.baku")).unwrap();
        assert_eq!(nearest(&deep), root.path().join("a/.baku"));
    }

    #[test]
    fn show_prints_three_sections_in_columns() {
        let text = show_text(&session(), 1_000 + 7_200, false);
        assert!(
            text.starts_with("Session abc-123  ·  updated 2h ago\n"),
            "{text}"
        );
        assert!(
            text.contains("  ripe  build-cache  Build cache  Keyed by lockfile"),
            "{text}"
        );
        assert!(text.contains("  open  notices      Notices\n"), "{text}");
        assert!(
            text.contains(
                "  r2  plan           running  build-cache  /work/koi  baku/build-cache-r2\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("  p1  r2  build-cache  Which spec format?\n"),
            "{text}"
        );

        assert!(
            text.contains("Archived: 1 thread, 1 run. Show them with --all.\n"),
            "{text}"
        );
        let all = show_text(&session(), 1_000, true);
        assert!(
            all.contains("Archived threads\n  harvested  old-idea  Old idea  Brief written\n"),
            "{all}"
        );
        assert!(
            all.contains("  r0  consolidation  done  —  —  —  Two notes corrected\n"),
            "{all}"
        );

        let empty = show_text(
            &parse("e", Path::new("/x"), 0, "# Baku session\n", None, None),
            0,
            true,
        );
        assert!(empty.contains("Threads\n  none yet\n"), "{empty}");
        assert!(
            empty.contains("Pending\n  nothing waits for a decision\n"),
            "{empty}"
        );
    }

    #[test]
    fn list_counts_what_matters_and_orders_newest_first() {
        let root = tempfile::tempdir().unwrap();
        assert!(sessions(&root.path().join("missing")).unwrap().is_empty());
        for id in ["older", "newer"] {
            fs::create_dir_all(root.path().join(id)).unwrap();
            fs::write(root.path().join(id).join("INDEX.md"), INDEX).unwrap();
        }
        fs::create_dir_all(root.path().join("not-a-session")).unwrap();
        let mut all = sessions(root.path()).unwrap();
        assert_eq!(all.len(), 2);
        all[0].updated = 500;
        all[1].updated = 100;
        let text = list_text(&all, root.path(), 560);
        assert!(
            text.contains("1m ago  2 threads (1 ripe) · 2 runs (1 running) · 1 pending  /work/koi"),
            "{text}"
        );
        assert!(list_text(&[], root.path(), 0).starts_with("No baku sessions in "));
    }

    #[test]
    fn a_session_is_picked_by_id_prefix_or_recency() {
        let root = Path::new("/r");
        let all = || {
            ["abc-1", "abd-2", "xyz-3"]
                .map(|id| parse(id, Path::new("/x"), 0, "", None, None))
                .to_vec()
        };
        assert_eq!(pick(all(), None, root).unwrap().id, "abc-1");
        assert_eq!(pick(all(), Some("xy"), root).unwrap().id, "xyz-3");
        assert_eq!(pick(all(), Some("abd-2"), root).unwrap().id, "abd-2");
        let err = pick(all(), Some("ab"), root).unwrap_err().to_string();
        assert!(err.contains("matches 2 sessions: abc-1, abd-2"), "{err}");
        assert!(pick(all(), Some("q"), root).is_err());
        let err = pick(Vec::new(), None, root).unwrap_err().to_string();
        assert!(err.contains("run /baku"), "{err}");
    }

    #[test]
    fn a_thread_is_read_from_its_file_and_ids_stay_inside_the_session() {
        let root = tempfile::tempdir().unwrap();
        let dir = root.path().join("s1");
        fs::create_dir_all(dir.join("threads")).unwrap();
        fs::write(dir.join("threads/notices.md"), "# Notices\n").unwrap();
        fs::write(root.path().join("secret.md"), "no").unwrap();
        let s = parse("s1", &dir, 0, INDEX, None, None);
        assert_eq!(document(&s, "threads", "notices").unwrap(), "# Notices\n");
        assert!(document(&s, "threads", "../../secret").is_err());
        let err = format!("{:#}", document(&s, "briefs", "notices").unwrap_err());
        assert!(
            err.contains("threads of this session: build-cache, notices"),
            "{err}"
        );
    }
}
