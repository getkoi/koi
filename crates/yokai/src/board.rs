//! Board contract shared with standalone Junji.
pub use koi_board::board::*;
#[cfg(test)]
use std::path::Path;

/// Test fixtures represent method writes, never runtime fallback from a summary.
#[cfg(test)]
pub(crate) fn test_write<P: AsRef<Path>, C: AsRef<[u8]>>(p: P, content: C) -> std::io::Result<()> {
    let p = p.as_ref();
    if p.file_name().is_some_and(|n| n == "BACKLOG.md") {
        let wf = p
            .parent()
            .ok_or_else(|| std::io::Error::other("no working folder"))?;
        let text = std::str::from_utf8(content.as_ref()).map_err(std::io::Error::other)?;
        let mut b = from_markdown(text).map_err(std::io::Error::other)?;
        if let Ok(old) = read(&path(wf)) {
            b.revision = old.revision + 1;
            b.project_id = old.project_id;
            let id = old
                .active_effort
                .unwrap_or_else(|| b.active_effort.clone().unwrap());
            b.active_effort = Some(id.clone());
            b.efforts[0].id = id.clone();
            for card in &mut b.efforts[0].cards {
                card.id = format!("{id}-{}", card.phase_id);
            }
        }
        atomic_write(
            &path(wf),
            &serde_json::to_vec_pretty(&b).map_err(std::io::Error::other)?,
        )
        .map_err(std::io::Error::other)?;
        render(&b, wf).map_err(std::io::Error::other)
    } else {
        std::fs::write(p, content)
    }
}
