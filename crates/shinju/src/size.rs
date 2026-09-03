//! Directory byte size (no symlink follow).

use std::fs;
use std::path::Path;

/// Sum file lengths under `path`. Symlinks contribute their own length, not the target.
pub fn dir_size(path: &Path) -> u64 {
    walk(path)
}

fn walk(path: &Path) -> u64 {
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(_) => return 0,
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let mut n = 0;
    let Ok(rd) = fs::read_dir(path) else {
        return 0;
    };
    for entry in rd.flatten() {
        n += walk(&entry.path());
    }
    n
}

/// Human size for TUI / text list (`12.4M`).
pub fn format_bytes(n: u64) -> String {
    const K: f64 = 1024.0;
    let f = n as f64;
    if f < K {
        format!("{n}B")
    } else if f < K * K {
        format!("{:.1}K", f / K)
    } else if f < K * K * K {
        format!("{:.1}M", f / (K * K))
    } else {
        format!("{:.1}G", f / (K * K * K))
    }
}
