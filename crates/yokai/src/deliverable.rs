//! Deliverable view state — proving-run tree + lazy git/highlight loads (ADR-0019).

use crate::domain::RunRecord;
use crate::highlight::{self, plain_diff, HighlightPalette};
use crate::vcs::{self, CommitInfo, FileChange};
use ratatui::text::Line;
use std::path::PathBuf;
use tokio::sync::mpsc::UnboundedSender;

/// Which pane has keyboard focus.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DeliverableFocus {
    #[default]
    Tree,
    Patch,
}

/// Async results from background git/highlight tasks.
pub enum DeliverableMsg {
    Commits {
        gen: u64,
        result: Result<Vec<CommitInfo>, String>,
    },
    Files {
        gen: u64,
        result: Result<(Vec<FileChange>, bool), String>,
    },
    Patch {
        gen: u64,
        path: String,
        raw: String,
        lines: Vec<Line<'static>>,
    },
}

#[derive(Clone, Debug)]
pub enum LoadState<T> {
    Idle,
    Loading,
    Ready(T),
    Err(String),
}

/// One row in the flattened left-tree cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeRow {
    Run(usize),
    Commit(usize),
    File(usize),
}

/// UI state for the Deliverable body (ADR-0019).
pub struct DeliverableState {
    pub focus: DeliverableFocus,
    /// Proving-run index currently expanded.
    pub expand_run: usize,
    pub cursor: usize,
    pub tree_scroll: u16,
    pub patch_scroll: u16,
    /// Horizontal offset into the patch pane (long lines).
    pub patch_scroll_x: u16,
    pub gen: u64,
    pub commits: LoadState<Vec<CommitInfo>>,
    pub files: LoadState<Vec<FileChange>>,
    pub files_truncated: bool,
    pub selected_commit: Option<usize>,
    pub selected_file: Option<usize>,
    pub patch: LoadState<Vec<Line<'static>>>,
    /// `(path, raw_diff)` for theme restyle without re-fetching git.
    pub patch_raw: Option<(String, String)>,
    pub tx: Option<UnboundedSender<DeliverableMsg>>,
}

impl Default for DeliverableState {
    fn default() -> Self {
        Self {
            focus: DeliverableFocus::Tree,
            expand_run: 0,
            cursor: 0,
            tree_scroll: 0,
            patch_scroll: 0,
            patch_scroll_x: 0,
            gen: 0,
            commits: LoadState::Idle,
            files: LoadState::Idle,
            files_truncated: false,
            selected_commit: None,
            selected_file: None,
            patch: LoadState::Idle,
            patch_raw: None,
            tx: None,
        }
    }
}

impl DeliverableState {
    pub fn with_tx(tx: UnboundedSender<DeliverableMsg>) -> Self {
        Self {
            tx: Some(tx),
            ..Self::default()
        }
    }

    /// Ledger rows that proved HEAD moved.
    pub fn proving_runs(ledger: &[RunRecord]) -> Vec<RunRecord> {
        ledger
            .iter()
            .filter(|r| r.commit_made && r.head_after.is_some())
            .cloned()
            .collect()
    }

    /// Flatten visible rows for the expanded run.
    pub fn rows(&self, proving_len: usize) -> Vec<TreeRow> {
        let mut rows = Vec::new();
        if proving_len == 0 {
            return rows;
        }
        let expand = self.expand_run.min(proving_len.saturating_sub(1));
        for i in 0..proving_len {
            rows.push(TreeRow::Run(i));
            if i != expand {
                continue;
            }
            if let LoadState::Ready(commits) = &self.commits {
                for c in 0..commits.len() {
                    rows.push(TreeRow::Commit(c));
                    if self.selected_commit == Some(c) {
                        if let LoadState::Ready(files) = &self.files {
                            for f in 0..files.len() {
                                rows.push(TreeRow::File(f));
                            }
                        }
                    }
                }
            }
        }
        rows
    }

    pub fn clamp_cursor(&mut self, proving_len: usize) {
        let n = self.rows(proving_len).len();
        if n == 0 {
            self.cursor = 0;
        } else {
            self.cursor = self.cursor.min(n - 1);
        }
    }

    pub fn current_row(&self, proving_len: usize) -> Option<TreeRow> {
        let rows = self.rows(proving_len);
        rows.get(self.cursor).copied()
    }

    /// After ledger refresh: keep expand_run in range; prefer latest on first populate.
    pub fn on_proving_changed(
        &mut self,
        proving: &[RunRecord],
        repo: PathBuf,
        pal: HighlightPalette,
    ) {
        if proving.is_empty() {
            self.expand_run = 0;
            self.commits = LoadState::Idle;
            self.files = LoadState::Idle;
            self.patch = LoadState::Idle;
            self.patch_raw = None;
            self.selected_commit = None;
            self.selected_file = None;
            self.cursor = 0;
            return;
        }
        if self.expand_run >= proving.len() {
            self.expand_run = proving.len() - 1;
            self.request_commits(&proving[self.expand_run], repo, pal);
        }
    }

    /// Select a proving run and load its commits.
    pub fn select_run(
        &mut self,
        idx: usize,
        proving: &[RunRecord],
        repo: PathBuf,
        pal: HighlightPalette,
    ) {
        if proving.is_empty() {
            return;
        }
        let idx = idx.min(proving.len() - 1);
        if self.expand_run == idx && !matches!(self.commits, LoadState::Idle | LoadState::Err(_)) {
            // Already expanded — still ensure commits loaded.
            if matches!(self.commits, LoadState::Ready(_)) {
                return;
            }
        }
        self.expand_run = idx;
        self.selected_commit = None;
        self.selected_file = None;
        self.files = LoadState::Idle;
        self.files_truncated = false;
        self.patch = LoadState::Idle;
        self.patch_raw = None;
        self.patch_scroll = 0;
        self.patch_scroll_x = 0;
        self.request_commits(&proving[idx], repo, pal);
    }

    pub fn select_commit(
        &mut self,
        idx: usize,
        proving: &[RunRecord],
        repo: PathBuf,
        pal: HighlightPalette,
    ) {
        let LoadState::Ready(commits) = &self.commits else {
            return;
        };
        if commits.is_empty() {
            return;
        }
        let idx = idx.min(commits.len() - 1);
        let sha = commits[idx].sha.clone();
        self.selected_commit = Some(idx);
        self.selected_file = None;
        self.patch = LoadState::Idle;
        self.patch_raw = None;
        self.patch_scroll = 0;
        self.patch_scroll_x = 0;
        self.request_files(sha, repo, pal);
        let _ = proving;
    }

    pub fn select_file(&mut self, idx: usize, repo: PathBuf, pal: HighlightPalette) {
        let LoadState::Ready(files) = &self.files else {
            return;
        };
        if files.is_empty() {
            return;
        }
        let idx = idx.min(files.len() - 1);
        let path = files[idx].path.clone();
        let LoadState::Ready(commits) = &self.commits else {
            return;
        };
        let Some(ci) = self.selected_commit else {
            return;
        };
        let Some(commit) = commits.get(ci) else {
            return;
        };
        let sha = commit.sha.clone();
        self.selected_file = Some(idx);
        self.patch_scroll = 0;
        self.patch_scroll_x = 0;
        self.request_patch(sha, path, repo, pal);
    }

    fn bump_gen(&mut self) -> u64 {
        self.gen = self.gen.wrapping_add(1);
        self.gen
    }

    fn request_commits(&mut self, run: &RunRecord, repo: PathBuf, _pal: HighlightPalette) {
        let Some(tx) = self.tx.clone() else {
            return;
        };
        let after = match &run.head_after {
            Some(a) => a.clone(),
            None => return,
        };
        let before = run.head_before.clone();
        let gen = self.bump_gen();
        self.commits = LoadState::Loading;
        self.files = LoadState::Idle;
        self.patch = LoadState::Idle;
        tokio::spawn(async move {
            let result = vcs::commits_in_range(&repo, before.as_deref(), &after)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(DeliverableMsg::Commits { gen, result });
        });
    }

    fn request_files(&mut self, sha: String, repo: PathBuf, _pal: HighlightPalette) {
        let Some(tx) = self.tx.clone() else {
            return;
        };
        let gen = self.bump_gen();
        self.files = LoadState::Loading;
        self.files_truncated = false;
        tokio::spawn(async move {
            let result = vcs::changed_files(&repo, None, &sha)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(DeliverableMsg::Files { gen, result });
        });
    }

    fn request_patch(&mut self, sha: String, path: String, repo: PathBuf, pal: HighlightPalette) {
        let Some(tx) = self.tx.clone() else {
            return;
        };
        let gen = self.bump_gen();
        self.patch = LoadState::Loading;
        let path_for_hl = path.clone();
        tokio::spawn(async move {
            let fetched = vcs::file_patch(&repo, None, &sha, &path).await;
            let (raw, lines) = match fetched {
                Ok((raw, _, binary)) if binary => {
                    let lines = highlight::highlight_diff(&path_for_hl, &raw, &pal);
                    (raw, lines)
                }
                Ok((raw, _, _)) => {
                    let path_c = path_for_hl.clone();
                    let raw_c = raw.clone();
                    let pal_c = pal;
                    let lines = tokio::task::spawn_blocking(move || {
                        highlight::highlight_diff(&path_c, &raw_c, &pal_c)
                    })
                    .await
                    .unwrap_or_else(|_| plain_diff(&raw, &pal));
                    (raw, lines)
                }
                Err(e) => {
                    let msg = format!("patch error: {e}");
                    let lines = vec![Line::from(msg.clone())];
                    (msg, lines)
                }
            };
            let _ = tx.send(DeliverableMsg::Patch {
                gen,
                path,
                raw,
                lines,
            });
        });
    }

    /// Apply a background load result; ignore stale generations.
    pub fn apply_msg(
        &mut self,
        msg: DeliverableMsg,
        proving: &[RunRecord],
        repo: PathBuf,
        pal: HighlightPalette,
    ) -> bool {
        match msg {
            DeliverableMsg::Commits { gen, result } => {
                if gen != self.gen {
                    return false;
                }
                match result {
                    Ok(commits) => {
                        self.commits = LoadState::Ready(commits);
                        // Default to latest commit in the range.
                        if let LoadState::Ready(c) = &self.commits {
                            if !c.is_empty() {
                                let last = c.len() - 1;
                                self.select_commit(last, proving, repo, pal);
                            }
                        }
                    }
                    Err(e) => self.commits = LoadState::Err(e),
                }
                true
            }
            DeliverableMsg::Files { gen, result } => {
                if gen != self.gen {
                    return false;
                }
                match result {
                    Ok((files, truncated)) => {
                        self.files_truncated = truncated;
                        self.files = LoadState::Ready(files);
                    }
                    Err(e) => self.files = LoadState::Err(e),
                }
                true
            }
            DeliverableMsg::Patch {
                gen,
                path,
                raw,
                lines,
            } => {
                if gen != self.gen {
                    return false;
                }
                self.patch_raw = Some((path, raw));
                self.patch = LoadState::Ready(lines);
                true
            }
        }
    }

    /// Restyle cached patch after a theme switch (off draw path).
    pub fn restyle_patch(&mut self, pal: HighlightPalette) {
        let Some((path, raw)) = self.patch_raw.clone() else {
            return;
        };
        let Some(tx) = self.tx.clone() else {
            return;
        };
        let gen = self.bump_gen();
        self.patch = LoadState::Loading;
        tokio::spawn(async move {
            let path_c = path.clone();
            let raw_c = raw.clone();
            let lines = tokio::task::spawn_blocking(move || {
                highlight::highlight_diff(&path_c, &raw_c, &pal)
            })
            .await
            .unwrap_or_else(|_| plain_diff(&raw, &pal));
            let _ = tx.send(DeliverableMsg::Patch {
                gen,
                path,
                raw,
                lines,
            });
        });
    }

    pub fn move_cursor(&mut self, delta: i32, proving_len: usize) {
        let n = self.rows(proving_len).len() as i32;
        if n == 0 {
            return;
        }
        let next = (self.cursor as i32 + delta).clamp(0, n - 1) as usize;
        self.cursor = next;
    }

    /// Scroll the patch by `delta` lines, clamped to content vs viewport height.
    pub fn scroll_patch(&mut self, delta: i32, viewport_h: u16) {
        let n = match &self.patch {
            LoadState::Ready(lines) => lines.len() as i32,
            _ => 0,
        };
        let max = n.saturating_sub(i32::from(viewport_h).max(1)).max(0);
        let next = (self.patch_scroll as i32 + delta).clamp(0, max) as u16;
        self.patch_scroll = next;
    }

    /// Scroll the patch horizontally by `delta` columns, clamped to content vs viewport width.
    pub fn scroll_patch_x(&mut self, delta: i32, viewport_w: u16) {
        let max_w = match &self.patch {
            LoadState::Ready(lines) => highlight::max_line_width(lines) as i32,
            _ => 0,
        };
        let max = max_w
            .saturating_sub(i32::from(viewport_w).max(1))
            .max(0);
        let next = (self.patch_scroll_x as i32 + delta).clamp(0, max) as u16;
        self.patch_scroll_x = next;
    }

    pub fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            DeliverableFocus::Tree => DeliverableFocus::Patch,
            DeliverableFocus::Patch => DeliverableFocus::Tree,
        };
    }
}

/// Short SHA for display.
pub fn short_sha(sha: &str) -> &str {
    let end = sha
        .char_indices()
        .nth(7)
        .map(|(i, _)| i)
        .unwrap_or(sha.len());
    &sha[..end]
}
