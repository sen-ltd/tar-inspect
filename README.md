# tar-inspect

A tar archive inspector that doesn't make you remember `tar -tzf` vs `tar -Oxzf`.

```sh
tar-inspect list      archive.tar.gz
tar-inspect list      archive.tar.gz --filter '*.rs'
tar-inspect stat      archive.tar.gz ./Cargo.toml
tar-inspect cat       archive.tar.gz ./Cargo.toml
tar-inspect search    archive.tar.gz 'src/*.rs'
```

Supports plain tar and gzip-compressed tar. Compression is auto-detected from
the magic bytes of the input — you don't have to tell it which one you have.

## Features

- `list` — walk every entry, print mode / size / path
- `stat` — metadata for a single entry (size, mode, uid/gid, mtime, link target)
- `cat`  — stream a single file's contents to stdout, capped at `--max-size` (default 1 MiB)
- `search` / `list --filter` — glob matching with `*` and `?`
- `--format text | json` for scripting
- Reads from `-` for stdin (useful for `xzcat foo.tar.xz | tar-inspect list -`)
- Three runtime deps: `clap`, `tar`, `flate2`

## Install

```sh
cargo install --path .
```

Or via Docker (no toolchain required):

```sh
docker build -t tar-inspect .
docker run --rm -v "$PWD:/work" tar-inspect list /work/archive.tar.gz
```

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Entry not found, unreadable archive, I/O error |
| 2 | Bad arguments (clap) |

## Example session

```sh
$ tar-inspect list sample.tar.gz
-rw-r--r--  11B ./hello.txt
drwxr-xr-x   0B ./sub/
-rw-r--r--   7B ./sub/nested.txt

$ tar-inspect cat sample.tar.gz ./hello.txt
hello world

$ tar-inspect stat sample.tar.gz ./hello.txt --format json
{"path":"./hello.txt","type":"file","size":11,"mode":420,"mtime":1700000000,"uid":0,"gid":0,"link_name":null}

$ tar-inspect search sample.tar.gz '*.txt'
-rw-r--r-- 11B ./hello.txt
-rw-r--r--  7B ./sub/nested.txt
```

## What's not here

- **No bz2 or xz.** Both need C libraries (`libbzip2`, `liblzma`) which would
  double the dependency surface and break the 3-crate budget. Workaround is
  fine: `xzcat foo.tar.xz | tar-inspect list -`.
- **No in-place modification.** This is a read-only tool on purpose.
- **No recursive extraction.** Use real `tar` for that; `tar-inspect` is for
  "what's inside this thing?".

## Build

```sh
cargo build --release
cargo test
```

Test suite: 15+ integration tests that build tar/tar.gz archives in a tempdir
at test time and run the real binary against them — no binary fixtures in git.

## License

MIT — see `LICENSE`.

<!-- sen-publish:links -->
## Links

- 📝 記事: https://sen.ltd/portfolio/articles/tar-inspect/
- 📝 dev.to: https://dev.to/sendotltd/writing-a-tar-inspector-in-rust-with-three-dependencies-b44
<!-- /sen-publish:links -->
