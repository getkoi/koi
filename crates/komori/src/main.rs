//! komori — watch unresolved review threads and drive one turn each.

use anyhow::Result;
use clap::Parser;
use komori::checkout::Halted;
use komori::cli::Cli;
use komori::default_worktrees_root;
use komori::dispatch::{default_inherit_path, inherit_koi, overlay_inherit, Inherit};
use komori::host::Gh;
use komori::watch::{overlay, print_event, run_watch};
use std::io::IsTerminal;
use std::path::PathBuf;
use tori::{NativeAcpConnector, PROGRESS_CHANNEL_CAP};

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => Ok(()),
        Err(err) => {
            if let Some(h) = err.downcast_ref::<Halted>() {
                eprintln!("\n⚠ halt — {}", h.reason);
                std::process::exit(2);
            }
            Err(err)
        }
    }
}

async fn run(cli: Cli) -> Result<()> {
    komori::debug::init();
    komori::debug::log(format!(
        "start pr={:?} headless={} guarded={} agent={:?} model={:?} check={:?} poll={:?} max_attempts={:?}",
        cli.pr_number(),
        cli.headless,
        cli.guarded,
        cli.agent,
        cli.model,
        cli.check,
        cli.poll,
        cli.max_attempts
    ));
    let invoking = std::env::current_dir()?;
    let overlay = overlay(&cli, &invoking)?;
    let inherited = if cli.inherit_koi {
        inherit_koi(&default_inherit_path(&invoking))?
    } else {
        Inherit::default()
    };
    let inherit = overlay_inherit(
        inherited,
        cli.agent.clone(),
        cli.model.clone(),
        cli.effort.clone(),
    );
    let gh = Gh {
        program: PathBuf::from("gh"),
    };
    let worktrees_root = default_worktrees_root()?;
    let headless = cli.headless || !std::io::stdout().is_terminal();
    if headless {
        let (tx, mut rx) = tokio::sync::mpsc::channel(PROGRESS_CHANNEL_CAP);
        let printer = tokio::spawn(async move {
            while let Some(ev) = rx.recv().await {
                print_event(&ev);
            }
        });
        let result = run_watch(
            overlay,
            inherit,
            &invoking,
            gh,
            Box::new(NativeAcpConnector),
            &worktrees_root,
            komori::WatchIo {
                events: tx,
                control: None,
                extra_approver: None,
            },
        )
        .await;
        let _ = printer.await;
        result
    } else {
        komori::tui::run(overlay, inherit, invoking, gh, worktrees_root).await
    }
}
