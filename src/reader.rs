//! Archive reader with automatic compression detection.
//!
//! We peek at the first two bytes of the file: `1f 8b` means gzip, anything
//! else we treat as plain tar. This is the same trick that `file(1)` uses and
//! it matches reality — tar.gz is by far the dominant compressed form, and
//! plain tar has no magic number of its own (it's just concatenated 512-byte
//! headers), so there is nothing else to confuse `1f 8b` with.

use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

use flate2::read::GzDecoder;

/// A boxed reader that yields the decompressed tar byte stream, regardless
/// of whether the source was plain tar or gzip-compressed.
pub type ArchiveReader = Box<dyn Read>;

/// What compression did we detect?
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Compression {
    None,
    Gzip,
}

/// Peek at a byte slice and decide which compression (if any) it declares.
/// Exposed as a pure function so tests can feed it literal bytes.
pub fn detect_from_magic(head: &[u8]) -> Compression {
    if head.len() >= 2 && head[0] == 0x1f && head[1] == 0x8b {
        Compression::Gzip
    } else {
        Compression::None
    }
}

/// Open a path and return a reader that yields the *uncompressed* tar stream.
/// If `path` is `-`, read from stdin — but stdin is not seekable, so we first
/// buffer just enough bytes to detect the magic, then prepend them back via
/// `Chain`. Files get a much simpler path: peek, seek back, decompress.
pub fn open(path: &str) -> io::Result<ArchiveReader> {
    if path == "-" {
        return open_stdin();
    }

    let mut f = File::open(Path::new(path))?;
    let mut magic = [0u8; 2];
    let n = read_fill(&mut f, &mut magic)?;
    let detected = detect_from_magic(&magic[..n]);

    // Re-open: simpler than seeking, and File::open is cheap on a cached inode.
    let f2 = File::open(Path::new(path))?;
    wrap(Box::new(BufReader::new(f2)), detected)
}

fn open_stdin() -> io::Result<ArchiveReader> {
    // stdin is not seekable, so we read the first two bytes into a scratch
    // buffer and chain them back in front of the rest of the stream.
    let mut stdin = io::stdin();
    let mut magic = [0u8; 2];
    let n = read_fill(&mut stdin, &mut magic)?;
    let detected = detect_from_magic(&magic[..n]);
    let head = std::io::Cursor::new(magic[..n].to_vec());
    let chained: Box<dyn Read> = Box::new(head.chain(stdin));
    wrap(chained, detected)
}

fn wrap(inner: Box<dyn Read>, c: Compression) -> io::Result<ArchiveReader> {
    match c {
        Compression::None => Ok(inner),
        Compression::Gzip => Ok(Box::new(GzDecoder::new(inner))),
    }
}

/// Read up to `buf.len()` bytes, ignoring short reads (e.g. a 0-byte file).
fn read_fill<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<usize> {
    let mut read = 0;
    while read < buf.len() {
        match r.read(&mut buf[read..])? {
            0 => break,
            n => read += n,
        }
    }
    Ok(read)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_gzip_magic() {
        assert_eq!(detect_from_magic(&[0x1f, 0x8b, 0x08, 0x00]), Compression::Gzip);
    }

    #[test]
    fn detects_plain() {
        // A tar file begins with a filename in ASCII — there is no magic.
        assert_eq!(detect_from_magic(b"hello.txt\0"), Compression::None);
    }

    #[test]
    fn detects_empty() {
        assert_eq!(detect_from_magic(&[]), Compression::None);
        assert_eq!(detect_from_magic(&[0x1f]), Compression::None);
    }

    #[test]
    fn rejects_lookalikes() {
        // bzip2 is "BZh"
        assert_eq!(detect_from_magic(b"BZh"), Compression::None);
        // xz is FD 37 7A 58 5A 00
        assert_eq!(detect_from_magic(&[0xfd, 0x37]), Compression::None);
    }
}
