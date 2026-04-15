//! Iterate a tar stream and answer list/stat/cat/search queries.
//!
//! A tar archive is a sequence of 512-byte headers, each followed by the
//! file's data rounded up to the next 512 boundary. The `tar` crate hands us
//! an iterator of `Entry`s over the stream — but because the stream is not
//! seekable once it's been wrapped in a gzip decoder, we can only walk
//! forward once. Every operation here is "scan until we find what we want".

use std::io::{self, Read, Write};

use crate::glob;
use crate::reader::ArchiveReader;

/// Metadata for one entry in an archive. Not every tar entry has every field
/// populated — in particular `link_name` is only present for symlinks and
/// hard links — so we keep them optional.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryInfo {
    pub path: String,
    pub size: u64,
    pub mode: u32,
    pub mtime: u64,
    pub kind: EntryKind,
    pub uid: u64,
    pub gid: u64,
    pub link_name: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
    Hardlink,
    Other,
}

impl EntryKind {
    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::File => "file",
            EntryKind::Dir => "dir",
            EntryKind::Symlink => "symlink",
            EntryKind::Hardlink => "hardlink",
            EntryKind::Other => "other",
        }
    }
}

/// Convenience: build an `EntryInfo` from a `tar::Entry`.
fn info_from<R: Read>(entry: &tar::Entry<'_, R>) -> io::Result<EntryInfo> {
    let header = entry.header();
    let kind = match header.entry_type() {
        tar::EntryType::Regular | tar::EntryType::Continuous => EntryKind::File,
        tar::EntryType::Directory => EntryKind::Dir,
        tar::EntryType::Symlink => EntryKind::Symlink,
        tar::EntryType::Link => EntryKind::Hardlink,
        _ => EntryKind::Other,
    };

    let path = entry
        .path()?
        .to_string_lossy()
        .into_owned();

    let link_name = header
        .link_name()
        .ok()
        .flatten()
        .map(|p| p.to_string_lossy().into_owned());

    Ok(EntryInfo {
        path,
        size: header.size().unwrap_or(0),
        mode: header.mode().unwrap_or(0),
        mtime: header.mtime().unwrap_or(0),
        kind,
        uid: header.uid().unwrap_or(0),
        gid: header.gid().unwrap_or(0),
        link_name,
    })
}

/// Walk every entry and collect metadata. Optionally filter by glob pattern.
pub fn list(reader: ArchiveReader, filter: Option<&str>) -> io::Result<Vec<EntryInfo>> {
    let mut archive = tar::Archive::new(reader);
    let mut out = Vec::new();
    for entry in archive.entries()? {
        let entry = entry?;
        let info = info_from(&entry)?;
        if let Some(pat) = filter {
            if !glob::matches(pat, &info.path) {
                continue;
            }
        }
        out.push(info);
    }
    Ok(out)
}

/// Alias for `list` with a mandatory filter — semantically different for CLI.
pub fn search(reader: ArchiveReader, pattern: &str) -> io::Result<Vec<EntryInfo>> {
    list(reader, Some(pattern))
}

/// Return metadata for a single entry. `None` if not found.
pub fn stat(reader: ArchiveReader, target: &str) -> io::Result<Option<EntryInfo>> {
    let mut archive = tar::Archive::new(reader);
    for entry in archive.entries()? {
        let entry = entry?;
        let info = info_from(&entry)?;
        if path_matches(&info.path, target) {
            return Ok(Some(info));
        }
    }
    Ok(None)
}

/// Stream a single entry's contents to `out`, capped at `max_bytes`. Returns
/// `Ok(None)` if the entry was not found, `Ok(Some(bytes_written))` on success.
pub fn cat<W: Write>(
    reader: ArchiveReader,
    target: &str,
    max_bytes: u64,
    out: &mut W,
) -> io::Result<Option<u64>> {
    let mut archive = tar::Archive::new(reader);
    for entry in archive.entries()? {
        let mut entry = entry?;
        let path = entry.path()?.to_string_lossy().into_owned();
        if !path_matches(&path, target) {
            continue;
        }
        // Don't cat directories.
        if entry.header().entry_type() == tar::EntryType::Directory {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{} is a directory", path),
            ));
        }

        let mut buf = [0u8; 8192];
        let mut written: u64 = 0;
        loop {
            if written >= max_bytes {
                break;
            }
            let want = ((max_bytes - written).min(buf.len() as u64)) as usize;
            let n = entry.read(&mut buf[..want])?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            written += n as u64;
        }
        return Ok(Some(written));
    }
    Ok(None)
}

/// Compare a stored tar path against a user-supplied target. Tar archives
/// frequently store `./foo.txt` when created with `tar -cf archive.tar -C src .`
/// — so we normalize both sides by stripping a leading `./`.
fn path_matches(stored: &str, target: &str) -> bool {
    let s = strip_leading_dot(stored);
    let t = strip_leading_dot(target);
    s == t
}

fn strip_leading_dot(p: &str) -> &str {
    p.strip_prefix("./").unwrap_or(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_normalization() {
        assert!(path_matches("./foo.txt", "foo.txt"));
        assert!(path_matches("foo.txt", "./foo.txt"));
        assert!(path_matches("./a/b", "./a/b"));
        assert!(!path_matches("foo.txt", "bar.txt"));
    }

    #[test]
    fn entry_kind_as_str() {
        assert_eq!(EntryKind::File.as_str(), "file");
        assert_eq!(EntryKind::Dir.as_str(), "dir");
        assert_eq!(EntryKind::Symlink.as_str(), "symlink");
    }
}
