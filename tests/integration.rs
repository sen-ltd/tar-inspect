//! End-to-end CLI tests.
//!
//! We build tar archives in a tempdir at test-time using the `tar` crate,
//! then invoke the built binary against them via `assert_cmd`. No binary
//! fixtures are checked into the repo.

use std::io::Write;
use std::path::PathBuf;

use assert_cmd::Command;
use flate2::write::GzEncoder;
use flate2::Compression;
use predicates::prelude::*;

fn bin() -> Command {
    Command::cargo_bin("tar-inspect").unwrap()
}

fn tmpdir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tar-inspect-test-{}-{}",
        std::process::id(),
        rand_suffix()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn rand_suffix() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .subsec_nanos() as u64
}

/// Build an in-memory tar archive from (path, contents) pairs and write it
/// to the given path. Also emits a `.gz` sibling for gzip tests.
fn make_archive(entries: &[(&str, &[u8])]) -> (PathBuf, PathBuf) {
    let dir = tmpdir();
    let tar_path = dir.join("sample.tar");
    let gz_path = dir.join("sample.tar.gz");

    // Build the plain tar bytes once, write them to both files.
    let mut buf: Vec<u8> = Vec::new();
    {
        let mut builder = tar::Builder::new(&mut buf);
        for (path, contents) in entries {
            let mut header = tar::Header::new_gnu();
            header.set_size(contents.len() as u64);
            header.set_mode(0o644);
            header.set_mtime(1_700_000_000);
            header.set_cksum();
            builder
                .append_data(&mut header, path, *contents)
                .unwrap();
        }
        builder.finish().unwrap();
    }

    std::fs::write(&tar_path, &buf).unwrap();

    let f = std::fs::File::create(&gz_path).unwrap();
    let mut enc = GzEncoder::new(f, Compression::default());
    enc.write_all(&buf).unwrap();
    enc.finish().unwrap();

    (tar_path, gz_path)
}

#[test]
fn help_shows_subcommands() {
    bin()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("list"))
        .stdout(predicate::str::contains("cat"))
        .stdout(predicate::str::contains("stat"));
}

#[test]
fn list_plain_tar() {
    let (tar, _) = make_archive(&[
        ("hello.txt", b"hello world"),
        ("sub/nested.txt", b"nested content"),
    ]);
    bin()
        .arg("list")
        .arg(&tar)
        .assert()
        .success()
        .stdout(predicate::str::contains("hello.txt"))
        .stdout(predicate::str::contains("sub/nested.txt"));
}

#[test]
fn list_gzip_auto_detects() {
    let (_, gz) = make_archive(&[("readme.md", b"# Hi")]);
    bin()
        .arg("list")
        .arg(&gz)
        .assert()
        .success()
        .stdout(predicate::str::contains("readme.md"));
}

#[test]
fn list_with_filter() {
    let (tar, _) = make_archive(&[
        ("a.rs", b"fn a() {}"),
        ("b.rs", b"fn b() {}"),
        ("README.md", b"# Hi"),
    ]);
    bin()
        .arg("list")
        .arg(&tar)
        .arg("--filter")
        .arg("*.rs")
        .assert()
        .success()
        .stdout(predicate::str::contains("a.rs"))
        .stdout(predicate::str::contains("b.rs"))
        .stdout(predicate::str::contains("README.md").not());
}

#[test]
fn list_json_format() {
    let (tar, _) = make_archive(&[("x.txt", b"hello")]);
    bin()
        .arg("list")
        .arg(&tar)
        .arg("--format")
        .arg("json")
        .assert()
        .success()
        .stdout(predicate::str::contains("\"path\":\"x.txt\""))
        .stdout(predicate::str::contains("\"size\":5"));
}

#[test]
fn cat_returns_contents() {
    let (tar, _) = make_archive(&[("greet.txt", b"hello world")]);
    bin()
        .arg("cat")
        .arg(&tar)
        .arg("greet.txt")
        .assert()
        .success()
        .stdout("hello world");
}

#[test]
fn cat_through_gzip() {
    let (_, gz) = make_archive(&[("greet.txt", b"compressed!")]);
    bin()
        .arg("cat")
        .arg(&gz)
        .arg("greet.txt")
        .assert()
        .success()
        .stdout("compressed!");
}

#[test]
fn cat_max_size_truncates() {
    let big = vec![b'A'; 1024];
    let (tar, _) = make_archive(&[("big.bin", &big)]);
    bin()
        .arg("cat")
        .arg(&tar)
        .arg("big.bin")
        .arg("--max-size")
        .arg("16")
        .assert()
        .success()
        .stdout("AAAAAAAAAAAAAAAA");
}

#[test]
fn cat_not_found_exits_1() {
    let (tar, _) = make_archive(&[("a.txt", b"a")]);
    bin()
        .arg("cat")
        .arg(&tar)
        .arg("missing.txt")
        .assert()
        .failure()
        .code(1)
        .stderr(predicate::str::contains("entry not found"));
}

#[test]
fn stat_text_shape() {
    let (tar, _) = make_archive(&[("f.txt", b"hello")]);
    bin()
        .arg("stat")
        .arg(&tar)
        .arg("f.txt")
        .assert()
        .success()
        .stdout(predicate::str::contains("path:   f.txt"))
        .stdout(predicate::str::contains("size:   5"))
        .stdout(predicate::str::contains("type:   file"));
}

#[test]
fn stat_json_shape() {
    let (tar, _) = make_archive(&[("f.txt", b"hello")]);
    bin()
        .arg("stat")
        .arg(&tar)
        .arg("f.txt")
        .arg("--format")
        .arg("json")
        .assert()
        .success()
        .stdout(predicate::str::contains("\"size\":5"))
        .stdout(predicate::str::contains("\"path\":\"f.txt\""));
}

#[test]
fn stat_not_found_exits_1() {
    let (tar, _) = make_archive(&[("a.txt", b"a")]);
    bin()
        .arg("stat")
        .arg(&tar)
        .arg("nope")
        .assert()
        .failure()
        .code(1);
}

#[test]
fn search_glob_pattern() {
    let (tar, _) = make_archive(&[
        ("src/main.rs", b"fn main(){}"),
        ("src/lib.rs", b""),
        ("target/debug/bin", b"ELF"),
    ]);
    bin()
        .arg("search")
        .arg(&tar)
        .arg("*.rs")
        .assert()
        .success()
        .stdout(predicate::str::contains("main.rs"))
        .stdout(predicate::str::contains("lib.rs"))
        .stdout(predicate::str::contains("target/debug/bin").not());
}

#[test]
fn list_leading_dot_path_resolves() {
    // Archives created with `tar -C dir .` store entries as `./foo` — our
    // stat/cat lookups should normalize both sides.
    let (tar, _) = make_archive(&[("./hello.txt", b"hi")]);
    bin()
        .arg("cat")
        .arg(&tar)
        .arg("hello.txt")
        .assert()
        .success()
        .stdout("hi");
}

#[test]
fn bad_archive_fails() {
    let dir = tmpdir();
    let bogus = dir.join("bogus.tar");
    std::fs::write(&bogus, b"this is not a tar file at all, just text").unwrap();
    bin()
        .arg("cat")
        .arg(&bogus)
        .arg("something")
        .assert()
        .failure();
}

#[test]
fn bad_args_exits_2() {
    bin().arg("list").assert().failure().code(2);
}
