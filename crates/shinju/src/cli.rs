//! CLI entry for the `shinju` and `sj` binaries.

use crate::home::Home;
use crate::{cache, clean, delete, hook, koi, list, switch, tui, worktree};
use anyhow::Result;
use clap::{Parser, Subcommand};
use std::io::{self, IsTerminal};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser, Debug)]
#[command(
    name = "shinju",
    about = "Cache and worktree manager (also invoked as sj)"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Print caches and worktrees (JSON with --json).
    List {
        #[arg(long)]
        json: bool,
        /// Fetch remotes before listing.
        #[arg(long)]
        fetch: bool,
    },
    /// Clone a bare cache into repos/<name>.git.
    Add {
        /// Git URL, local path, or GitHub `owner/repo`.
        source: String,
        #[arg(long)]
        name: Option<String>,
    },
    /// Fetch a cache and add a worktree at trees/<owner/repo>/<task>/.
    New { repo: String, task: String },
    /// Attach a koi run (.koi/) in a worktree via the koi CLI.
    Koi { repo: String, task: String },
    /// Delete merged, pushed, clean, stale worktrees (after confirm).
    Clean {
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        yes: bool,
    },
    /// Delete one worktree and its local branch (after confirm).
    Delete {
        repo: String,
        task: String,
        #[arg(long)]
        yes: bool,
        /// Allow deleting a dirty worktree.
        #[arg(long)]
        force: bool,
    },
    /// Pick a worktree (most recent first); print its path.
    Switch {
        #[arg(long)]
        json: bool,
    },
    /// Print bash/zsh functions so `sj` / `sj switch` cds (`eval "$(sj hook)"`).
    Hook,
}

/// Parse argv and run. Shared by the `shinju` and `sj` binaries.
pub fn entry() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("✗ {e:#}");
            ExitCode::from(1)
        }
    }
}

fn run() -> Result<ExitCode> {
    let cli = parse_cli();
    if matches!(cli.command, Some(Command::Hook)) {
        print!("{}", hook::script());
        return Ok(ExitCode::SUCCESS);
    }
    let home = Home::resolve()?;
    home.ensure()?;
    match cli.command {
        None => {
            if want_browse_tui() {
                match tui::run(&home)? {
                    Some(path) => {
                        println!("{}", path.display());
                        Ok(ExitCode::SUCCESS)
                    }
                    None => Ok(ExitCode::SUCCESS),
                }
            } else {
                let inv = list::collect(&home, false)?;
                inv.write_json(io::stdout())?;
                Ok(ExitCode::SUCCESS)
            }
        }
        Some(Command::List { json, fetch }) => {
            let inv = list::collect(&home, fetch)?;
            if json {
                inv.write_json(io::stdout())?;
            } else {
                inv.write_text(io::stdout())?;
            }
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Add { source, name }) => {
            let dest = cache::add(&home, &source, name.as_deref())?;
            eprintln!("cache {}", dest.display());
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::New { repo, task }) => {
            let dest = worktree::create(&home, &repo, &task)?;
            eprintln!("{}", dest.display());
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Koi { repo, task }) => {
            koi::attach(&home, &repo, &task)?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Clean { dry_run, yes }) => {
            clean::run(&home, dry_run, yes)?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Delete {
            repo,
            task,
            yes,
            force,
        }) => {
            delete::run(&home, &repo, &task, yes, force)?;
            Ok(ExitCode::SUCCESS)
        }
        Some(Command::Switch { json }) => {
            if json {
                switch::write_json(&home, io::stdout())?;
                Ok(ExitCode::SUCCESS)
            } else {
                match switch::pick(&home)? {
                    Some(path) => {
                        println!("{}", path.display());
                        Ok(ExitCode::SUCCESS)
                    }
                    None => Ok(ExitCode::from(1)),
                }
            }
        }
        Some(Command::Hook) => unreachable!("handled above"),
    }
}

fn parse_cli() -> Cli {
    let mut args: Vec<String> = std::env::args().collect();
    if let Some(bin) = args.first_mut() {
        if let Some(stem) = PathBuf::from(&*bin)
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
        {
            *bin = stem;
        }
    }
    Cli::parse_from(args)
}

fn want_browse_tui() -> bool {
    io::stdout().is_terminal() || hook::capture_active()
}
