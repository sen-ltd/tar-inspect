//! Text and JSON output renderers. We hand-roll JSON so we don't need
//! `serde_json` — there are only three shapes to emit (one entry, a list of
//! entries, an error) and each has four or five known-safe fields.

use std::fmt::Write as _;

use crate::inspector::{EntryInfo, EntryKind};

/// Render a Unix-style mode like `rwxr-xr-x`, prefixed with a type character.
pub fn mode_string(mode: u32, kind: EntryKind) -> String {
    let t = match kind {
        EntryKind::Dir => 'd',
        EntryKind::Symlink => 'l',
        EntryKind::Hardlink => 'h',
        EntryKind::File => '-',
        EntryKind::Other => '?',
    };
    let bits = [
        (0o400, 'r'), (0o200, 'w'), (0o100, 'x'),
        (0o040, 'r'), (0o020, 'w'), (0o010, 'x'),
        (0o004, 'r'), (0o002, 'w'), (0o001, 'x'),
    ];
    let mut s = String::with_capacity(10);
    s.push(t);
    for (mask, ch) in bits {
        s.push(if mode & mask != 0 { ch } else { '-' });
    }
    s
}

/// Human-friendly short size, e.g. `1.2K`, `7.8M`, `42`. Intentionally simple.
pub fn human_size(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "K", "M", "G", "T"];
    if bytes < 1024 {
        return format!("{}{}", bytes, UNITS[0]);
    }
    let mut size = bytes as f64;
    let mut i = 0;
    while size >= 1024.0 && i < UNITS.len() - 1 {
        size /= 1024.0;
        i += 1;
    }
    format!("{:.1}{}", size, UNITS[i])
}

/// Render a list of entries as aligned text columns.
pub fn list_text(entries: &[EntryInfo]) -> String {
    if entries.is_empty() {
        return String::from("(archive is empty)\n");
    }
    let size_width = entries
        .iter()
        .map(|e| human_size(e.size).len())
        .max()
        .unwrap_or(4);

    let mut out = String::new();
    for e in entries {
        let mode = mode_string(e.mode, e.kind);
        let size = human_size(e.size);
        let link = match &e.link_name {
            Some(t) => format!(" -> {}", t),
            None => String::new(),
        };
        let _ = writeln!(
            out,
            "{mode} {size:>size_width$} {path}{link}",
            mode = mode,
            size = size,
            size_width = size_width,
            path = e.path,
            link = link,
        );
    }
    out
}

pub fn list_json(entries: &[EntryInfo]) -> String {
    let items: Vec<String> = entries.iter().map(entry_json).collect();
    format!("[{}]\n", items.join(","))
}

pub fn stat_text(e: &EntryInfo) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "path:   {}", e.path);
    let _ = writeln!(out, "type:   {}", e.kind.as_str());
    let _ = writeln!(out, "size:   {} ({})", e.size, human_size(e.size));
    let _ = writeln!(out, "mode:   {} ({:04o})", mode_string(e.mode, e.kind), e.mode);
    let _ = writeln!(out, "uid:    {}", e.uid);
    let _ = writeln!(out, "gid:    {}", e.gid);
    let _ = writeln!(out, "mtime:  {}", e.mtime);
    if let Some(link) = &e.link_name {
        let _ = writeln!(out, "link:   {}", link);
    }
    out
}

pub fn stat_json(e: &EntryInfo) -> String {
    format!("{}\n", entry_json(e))
}

fn entry_json(e: &EntryInfo) -> String {
    let link = match &e.link_name {
        Some(t) => format!(",\"link_name\":{}", json_string(t)),
        None => String::from(",\"link_name\":null"),
    };
    format!(
        "{{\"path\":{path},\"type\":\"{kind}\",\"size\":{size},\"mode\":{mode},\"mtime\":{mtime},\"uid\":{uid},\"gid\":{gid}{link}}}",
        path = json_string(&e.path),
        kind = e.kind.as_str(),
        size = e.size,
        mode = e.mode,
        mtime = e.mtime,
        uid = e.uid,
        gid = e.gid,
        link = link,
    )
}

/// Escape a string for inclusion in a JSON document. We only need to handle
/// the escape characters required by RFC 8259; everything else passes
/// through verbatim as UTF-8.
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\x08' => out.push_str("\\b"),
            '\x0c' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_string_file_rwxrxrx() {
        assert_eq!(mode_string(0o755, EntryKind::File), "-rwxr-xr-x");
    }

    #[test]
    fn mode_string_dir_rwxrxrx() {
        assert_eq!(mode_string(0o755, EntryKind::Dir), "drwxr-xr-x");
    }

    #[test]
    fn mode_string_no_perms() {
        assert_eq!(mode_string(0, EntryKind::File), "----------");
    }

    #[test]
    fn human_size_bytes() {
        assert_eq!(human_size(0), "0B");
        assert_eq!(human_size(512), "512B");
    }

    #[test]
    fn human_size_kilobytes() {
        assert_eq!(human_size(1024), "1.0K");
        assert_eq!(human_size(1536), "1.5K");
    }

    #[test]
    fn human_size_megabytes() {
        assert_eq!(human_size(10 * 1024 * 1024), "10.0M");
    }

    #[test]
    fn json_string_escapes_quotes() {
        assert_eq!(json_string("a\"b"), "\"a\\\"b\"");
    }

    #[test]
    fn json_string_escapes_control() {
        assert_eq!(json_string("a\nb"), "\"a\\nb\"");
    }

    #[test]
    fn entry_json_shape() {
        let e = EntryInfo {
            path: "x.txt".into(),
            size: 5,
            mode: 0o644,
            mtime: 1700000000,
            kind: EntryKind::File,
            uid: 0,
            gid: 0,
            link_name: None,
        };
        let j = entry_json(&e);
        assert!(j.contains("\"path\":\"x.txt\""));
        assert!(j.contains("\"size\":5"));
        assert!(j.contains("\"type\":\"file\""));
        assert!(j.contains("\"link_name\":null"));
    }
}
