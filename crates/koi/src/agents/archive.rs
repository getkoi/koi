//! Safe extraction of a registry agent's archive (ADR-0073).
//!
//! The archive is remote input, already checksum-verified, but still never trusted to stay in
//! its folder: every entry must be a plain file or directory with a relative path that has no
//! `..`, no root, no drive and no NUL. Symlinks, hard links, devices and FIFOs are refused, not
//! skipped (a half-extracted agent is worse than a clear error). Files are created new
//! (`create_new`), so nothing already on disk is followed or overwritten, and their mode keeps
//! only the owner/group/other read and execute bits (no setuid, setgid or sticky). Entry count
//! and total size are capped against archive bombs. Nothing inside the archive is ever run.

use anyhow::{bail, ensure, Context, Result};
use std::fs;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// Most entries extracted from one archive.
pub const MAX_ENTRIES: usize = 100_000;
/// Most bytes written out of one archive.
pub const MAX_EXTRACTED_BYTES: u64 = 4 * 1024 * 1024 * 1024;

/// What the archive URL says it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Zip,
    TarGz,
    TarBz2,
    /// A single executable, saved under the declared command's file name.
    Raw,
}

/// The format from the URL's path (query and fragment ignored). Installer formats are refused:
/// koi never runs an installer.
pub fn format_of(url: &str) -> Result<Format> {
    let path = url
        .split(['?', '#'])
        .next()
        .unwrap_or(url)
        .to_ascii_lowercase();
    let name = path.rsplit('/').next().unwrap_or("");
    for ext in [
        ".dmg",
        ".pkg",
        ".deb",
        ".rpm",
        ".msi",
        ".appimage",
        ".snap",
        ".flatpak",
    ] {
        if name.ends_with(ext) {
            bail!("{url} is an installer ({ext}); koi only extracts archives and never runs installers");
        }
    }
    Ok(if name.ends_with(".zip") {
        Format::Zip
    } else if name.ends_with(".tar.gz") || name.ends_with(".tgz") {
        Format::TarGz
    } else if name.ends_with(".tar.bz2") || name.ends_with(".tbz2") {
        Format::TarBz2
    } else {
        Format::Raw
    })
}

/// A safe relative path for an archive entry, or why not.
pub fn safe_relative(raw: &Path) -> Result<PathBuf> {
    let text = raw.to_string_lossy();
    ensure!(!text.contains('\0'), "an entry name contains NUL");
    ensure!(
        !text.starts_with('/') && !text.starts_with('\\') && !text.contains(':'),
        "entry {text:?} is an absolute path"
    );
    let mut out = PathBuf::new();
    for part in raw.components() {
        match part {
            Component::Normal(p) => {
                ensure!(
                    !p.to_string_lossy().contains('\\'),
                    "entry {text:?} uses a backslash path"
                );
                out.push(p);
            }
            Component::CurDir => {}
            Component::ParentDir => bail!("entry {text:?} leaves the install folder (..)"),
            Component::RootDir | Component::Prefix(_) => {
                bail!("entry {text:?} is an absolute path")
            }
        }
    }
    Ok(out)
}

/// Owner/group/other read and execute bits, plus owner write; nothing else.
fn clean_mode(mode: u32, dir: bool) -> u32 {
    let base = if dir { 0o755 } else { mode & 0o755 | 0o600 };
    base & 0o777
}

struct Budget {
    entries: usize,
    bytes: u64,
}

impl Budget {
    fn entry(&mut self) -> Result<()> {
        self.entries += 1;
        ensure!(
            self.entries <= MAX_ENTRIES,
            "the archive has more than {MAX_ENTRIES} entries"
        );
        Ok(())
    }
}

fn make_dir(root: &Path, rel: &Path) -> Result<()> {
    let path = root.join(rel);
    fs::create_dir_all(&path).with_context(|| format!("creating {}", path.display()))?;
    // A directory that resolves outside the root (a symlink planted earlier) is refused.
    let canon = path.canonicalize()?;
    ensure!(
        canon.starts_with(root.canonicalize()?),
        "entry {} resolves outside the install folder",
        rel.display()
    );
    Ok(())
}

fn write_file(
    root: &Path,
    rel: &Path,
    mode: u32,
    reader: &mut dyn Read,
    budget: &mut Budget,
) -> Result<()> {
    ensure!(rel.components().count() > 0, "an entry has an empty name");
    if let Some(parent) = rel.parent() {
        make_dir(root, parent)?;
    }
    let path = root.join(rel);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .with_context(|| format!("creating {} (duplicate or unsafe entry?)", rel.display()))?;
    let remaining = MAX_EXTRACTED_BYTES.saturating_sub(budget.bytes);
    let copied = std::io::copy(&mut reader.take(remaining + 1), &mut file)?;
    budget.bytes += copied;
    ensure!(
        budget.bytes <= MAX_EXTRACTED_BYTES,
        "the archive expands past {MAX_EXTRACTED_BYTES} bytes"
    );
    file.flush()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(clean_mode(mode, false)))?;
    }
    #[cfg(not(unix))]
    let _ = mode;
    Ok(())
}

/// Extract `archive` (of `format`) into the empty directory `root`. For [`Format::Raw`] the file
/// is saved as `raw_name` and made executable.
pub fn extract(archive: &Path, format: Format, root: &Path, raw_name: &str) -> Result<()> {
    fs::create_dir_all(root)?;
    let mut budget = Budget {
        entries: 0,
        bytes: 0,
    };
    let file = fs::File::open(archive).with_context(|| format!("opening {}", archive.display()))?;
    match format {
        Format::Raw => {
            let rel = safe_relative(Path::new(raw_name))?;
            ensure!(
                rel.components().count() == 1,
                "a raw binary's command must be a file name, got {raw_name:?}"
            );
            budget.entry()?;
            write_file(
                root,
                &rel,
                0o755,
                &mut std::io::BufReader::new(file),
                &mut budget,
            )
        }
        Format::TarGz => untar(
            tar::Archive::new(flate2::read::GzDecoder::new(file)),
            root,
            &mut budget,
        ),
        Format::TarBz2 => untar(
            tar::Archive::new(bzip2::read::BzDecoder::new(file)),
            root,
            &mut budget,
        ),
        Format::Zip => unzip(file, root, &mut budget),
    }
}

fn untar<R: Read>(mut ar: tar::Archive<R>, root: &Path, budget: &mut Budget) -> Result<()> {
    for entry in ar.entries().context("reading the archive")? {
        let mut entry = entry.context("reading an archive entry")?;
        budget.entry()?;
        let raw = entry
            .path()
            .context("an entry has an unreadable name")?
            .into_owned();
        let rel = safe_relative(&raw)?;
        let kind = entry.header().entry_type();
        let mode = entry.header().mode().unwrap_or(0o644);
        if kind.is_dir() {
            if rel.components().count() > 0 {
                make_dir(root, &rel)?;
            }
        } else if kind.is_file() || kind == tar::EntryType::Continuous {
            write_file(root, &rel, mode, &mut entry, budget)?;
        } else if matches!(
            kind,
            tar::EntryType::XGlobalHeader | tar::EntryType::XHeader | tar::EntryType::GNULongName
        ) {
            // Metadata records the tar crate already applies to the next entry.
        } else {
            bail!(
                "entry {} is a {} (only files and folders are installed; symlinks and links are refused)",
                raw.display(),
                kind_name(kind)
            );
        }
    }
    Ok(())
}

fn kind_name(kind: tar::EntryType) -> &'static str {
    match kind {
        tar::EntryType::Symlink => "symlink",
        tar::EntryType::Link => "hard link",
        tar::EntryType::Char => "character device",
        tar::EntryType::Block => "block device",
        tar::EntryType::Fifo => "FIFO",
        _ => "special entry",
    }
}

fn unzip(file: fs::File, root: &Path, budget: &mut Budget) -> Result<()> {
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file)).context("reading the zip")?;
    ensure!(
        zip.len() <= MAX_ENTRIES,
        "the archive has more than {MAX_ENTRIES} entries"
    );
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).context("reading a zip entry")?;
        budget.entry()?;
        let raw = PathBuf::from(
            entry
                .name()
                .context("a zip entry has an unreadable name")?
                .as_ref(),
        );
        let rel = safe_relative(&raw)?;
        let mode = entry.unix_mode();
        // S_IFLNK: a symlink stored in a zip.
        if mode.is_some_and(|m| m & 0o170000 == 0o120000) {
            bail!(
                "entry {} is a symlink (only files and folders are installed)",
                raw.display()
            );
        }
        if entry.is_dir() {
            if rel.components().count() > 0 {
                make_dir(root, &rel)?;
            }
        } else if entry.is_file() {
            write_file(root, &rel, mode.unwrap_or(0o644), &mut entry, budget)?;
        } else {
            bail!("entry {} is not a file or a folder", raw.display());
        }
    }
    Ok(())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A tar.gz with the given entries: (path, kind, contents). Paths are written raw into
    /// the header, so hostile names reach the extractor as they would from a real archive.
    pub fn tar_gz(entries: &[(&str, tar::EntryType, &[u8])]) -> Vec<u8> {
        let mut builder = tar::Builder::new(flate2::write::GzEncoder::new(
            Vec::new(),
            flate2::Compression::fast(),
        ));
        for (path, kind, data) in entries {
            let mut h = tar::Header::new_gnu();
            {
                let name = &mut h.as_gnu_mut().unwrap().name;
                name[..path.len()].copy_from_slice(path.as_bytes());
            }
            h.set_entry_type(*kind);
            h.set_size(data.len() as u64);
            h.set_mode(0o755);
            if *kind == tar::EntryType::Symlink || *kind == tar::EntryType::Link {
                h.set_link_name("/etc/passwd").unwrap();
                h.set_size(0);
            }
            h.set_cksum();
            builder.append(&h, &data[..]).unwrap();
        }
        builder.into_inner().unwrap().finish().unwrap()
    }

    pub fn zip_with(entries: &[(&str, Option<u32>, &[u8])]) -> Vec<u8> {
        let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, mode, data) in entries {
            let mut opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            if let Some(m) = mode {
                opts = opts.unix_permissions(*m);
            }
            if mode.is_some_and(|m| m & 0o170000 == 0o120000) {
                w.add_symlink(*name, "/etc/passwd", opts).unwrap();
            } else {
                w.start_file(*name, opts).unwrap();
                w.write_all(data).unwrap();
            }
        }
        w.finish().unwrap().into_inner()
    }

    fn try_tar(entries: &[(&str, tar::EntryType, &[u8])]) -> (tempfile::TempDir, Result<()>) {
        let tmp = tempfile::tempdir().unwrap();
        let ar = tmp.path().join("a.tar.gz");
        fs::write(&ar, tar_gz(entries)).unwrap();
        let root = tmp.path().join("root");
        let r = extract(&ar, Format::TarGz, &root, "");
        (tmp, r)
    }

    #[test]
    fn a_plain_tar_extracts_with_clean_modes() {
        let (tmp, r) = try_tar(&[
            ("bin/", tar::EntryType::Directory, b""),
            ("bin/agent", tar::EntryType::Regular, b"#!/bin/sh\n"),
        ]);
        r.unwrap();
        let agent = tmp.path().join("root/bin/agent");
        assert_eq!(fs::read(&agent).unwrap(), b"#!/bin/sh\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&agent).unwrap().permissions().mode() & 0o7777,
                0o755
            );
        }
    }

    /// Security sensor (`crates/tori/SECURITY.md`, "Only the resolved launch"; ADR-0073):
    /// archive entries never escape the install folder — traversal, absolute paths,
    /// symlinks, hard links and devices are refused.
    #[test]
    fn hostile_tar_entries_are_refused() {
        for (name, kind) in [
            ("../evil", tar::EntryType::Regular),
            ("a/../../evil", tar::EntryType::Regular),
            ("/etc/evil", tar::EntryType::Regular),
            ("link", tar::EntryType::Symlink),
            ("hard", tar::EntryType::Link),
            ("dev", tar::EntryType::Char),
            ("fifo", tar::EntryType::Fifo),
        ] {
            let (tmp, r) = try_tar(&[(name, kind, b"x")]);
            assert!(r.is_err(), "{name} ({kind:?}) must be refused");
            assert!(!tmp.path().join("evil").exists());
        }
    }

    #[test]
    fn hostile_zip_entries_are_refused() {
        for entries in [
            vec![("../evil", None, &b"x"[..])],
            vec![("/abs/evil", None, &b"x"[..])],
            vec![("link", Some(0o120777), &b""[..])],
        ] {
            let tmp = tempfile::tempdir().unwrap();
            let ar = tmp.path().join("a.zip");
            fs::write(&ar, zip_with(&entries)).unwrap();
            let r = extract(&ar, Format::Zip, &tmp.path().join("root"), "");
            assert!(r.is_err(), "{:?} must be refused", entries[0].0);
            assert!(!tmp.path().join("evil").exists());
        }
        let tmp = tempfile::tempdir().unwrap();
        let ar = tmp.path().join("a.zip");
        fs::write(&ar, zip_with(&[("agent", Some(0o100755), b"bin")])).unwrap();
        extract(&ar, Format::Zip, &tmp.path().join("root"), "").unwrap();
        assert_eq!(fs::read(tmp.path().join("root/agent")).unwrap(), b"bin");
    }

    #[test]
    fn duplicate_entries_never_overwrite() {
        let (_tmp, r) = try_tar(&[
            ("agent", tar::EntryType::Regular, b"one"),
            ("agent", tar::EntryType::Regular, b"two"),
        ]);
        assert!(r.is_err());
    }

    #[test]
    fn formats_come_from_the_url_path_and_installers_are_refused() {
        assert_eq!(format_of("https://x/a.zip").unwrap(), Format::Zip);
        assert_eq!(format_of("https://x/a.tar.gz").unwrap(), Format::TarGz);
        assert_eq!(format_of("https://x/a.tgz?x=1").unwrap(), Format::TarGz);
        assert_eq!(format_of("https://x/a.tar.bz2").unwrap(), Format::TarBz2);
        assert_eq!(
            format_of("https://x/download/?file=muse-aarch64-macos").unwrap(),
            Format::Raw
        );
        for bad in [
            "https://x/a.dmg",
            "https://x/a.pkg",
            "https://x/a.deb",
            "https://x/a.msi",
        ] {
            assert!(format_of(bad).is_err(), "{bad}");
        }
    }
}
