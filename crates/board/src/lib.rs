//! Shared board storage and optional external visibility. Independent of Yokai.
pub mod board;
pub mod cli;
pub mod domain;
pub mod legacy;
pub mod operations;
pub mod proposal;
pub mod visibility;

use std::path::{Path, PathBuf};
pub fn project_home_of(working_folder: &Path) -> PathBuf {
    match working_folder.file_name().and_then(|s| s.to_str()) {
        Some("run") => working_folder
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| working_folder.to_path_buf()),
        _ => working_folder.to_path_buf(),
    }
}
