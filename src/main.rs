//! tar-inspect — list/stat/cat/search entries inside tar and tar.gz archives.
//!
//! Layout:
//!   main.rs      → CLI dispatch and exit-code translation
//!   cli.rs       → clap definitions
//!   reader.rs    → open path/stdin, sniff gzip magic, return boxed Read
//!   inspector.rs → walk the tar iterator for list/stat/cat/search
//!   formatter.rs → text and JSON rendering
//!   glob.rs      → tiny glob matcher (* and ?)

mod cli;
mod formatter;
mod glob;
mod inspector;
mod reader;

use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

use clap::Parser;

use crate::cli::{Cli, Command, Format};

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(c) => c,
        Err(e) => {
            let _ = e.print();
            return match e.kind() {
                clap::error::ErrorKind::DisplayHelp
                | clap::error::ErrorKind::DisplayVersion => ExitCode::from(0),
                _ => ExitCode::from(2),
            };
        }
    };

    match run(cli) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("tar-inspect: {}", e);
            ExitCode::from(1)
        }
    }
}

fn run(cli: Cli) -> io::Result<ExitCode> {
    let stdout = io::stdout().lock();
    let mut out = BufWriter::new(stdout);

    match cli.command {
        Command::List { archive, filter, format } => {
            let r = reader::open(&archive)?;
            let entries = inspector::list(r, filter.as_deref())?;
            write_list(&mut out, &entries, format)?;
        }
        Command::Search { archive, pattern, format } => {
            let r = reader::open(&archive)?;
            let entries = inspector::search(r, &pattern)?;
            write_list(&mut out, &entries, format)?;
        }
        Command::Stat { archive, path, format } => {
            let r = reader::open(&archive)?;
            match inspector::stat(r, &path)? {
                Some(info) => {
                    let s = match format {
                        Format::Text => formatter::stat_text(&info),
                        Format::Json => formatter::stat_json(&info),
                    };
                    out.write_all(s.as_bytes())?;
                }
                None => {
                    out.flush()?;
                    eprintln!("tar-inspect: entry not found: {}", path);
                    return Ok(ExitCode::from(1));
                }
            }
        }
        Command::Cat { archive, path, max_size } => {
            let r = reader::open(&archive)?;
            match inspector::cat(r, &path, max_size, &mut out)? {
                Some(_) => {}
                None => {
                    out.flush()?;
                    eprintln!("tar-inspect: entry not found: {}", path);
                    return Ok(ExitCode::from(1));
                }
            }
        }
    }

    out.flush()?;
    Ok(ExitCode::from(0))
}

fn write_list<W: Write>(
    out: &mut W,
    entries: &[inspector::EntryInfo],
    format: Format,
) -> io::Result<()> {
    let s = match format {
        Format::Text => formatter::list_text(entries),
        Format::Json => formatter::list_json(entries),
    };
    out.write_all(s.as_bytes())
}
