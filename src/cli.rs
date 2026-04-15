//! CLI surface. Kept separate from `main.rs` so the binary entrypoint is
//! tiny and easy to read.

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser, Debug)]
#[command(
    name = "tar-inspect",
    version,
    about = "Inspect tar and tar.gz archives without extracting them",
    long_about = "Walk a tar or tar.gz archive and list, search, stat, or cat \
                  single files. Reads from a file path or `-` for stdin."
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// List every entry in the archive.
    List {
        /// Path to the archive, or `-` for stdin.
        archive: String,
        /// Only keep entries whose path matches the given glob.
        #[arg(long)]
        filter: Option<String>,
        /// Output format.
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Show metadata for a single entry.
    Stat {
        archive: String,
        path: String,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Print the contents of a single file entry to stdout.
    Cat {
        archive: String,
        path: String,
        /// Maximum bytes to write (default 1 MiB).
        #[arg(long, default_value_t = 1024 * 1024)]
        max_size: u64,
    },
    /// List entries matching a glob pattern. Alias for `list --filter`.
    Search {
        archive: String,
        pattern: String,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
}

#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}
