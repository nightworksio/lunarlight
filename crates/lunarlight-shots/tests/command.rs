//! The command itself, run as a program: its arguments, its PATH and its
//! exit code are the process's own, which no test of the library reaches.
//! The browser it finds is a script that ends at once, so nothing is
//! connected to.

#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::{Command, Output};

use lunarlight_testkit::Scratch;

/// The command run with `arguments`, with `bin` as its PATH and its
/// temporary files under `temp`, and the rest of this process's
/// environment, which holds more than a PATH.
fn ran(arguments: &[&str], bin: &Path, temp: &Path) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_lunarlight-shots"))
        .args(arguments)
        .env("PATH", bin)
        .env("TMPDIR", temp)
        .output()
}

#[test]
fn the_command_reads_its_arguments_and_its_path_and_exits_with_its_code() {
    let scratch = Scratch::new("shots-command").unwrap();
    let (bin, temp) = (scratch.path().join("bin"), scratch.path().join("temp"));
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::create_dir_all(&temp).unwrap();
    let chrome = bin.join("google-chrome");
    std::fs::write(&chrome, "#!/bin/sh\nexit 3\n").unwrap();
    std::fs::set_permissions(&chrome, std::fs::Permissions::from_mode(0o700)).unwrap();

    let unasked = ran(&[], &bin, &temp).unwrap();
    assert_eq!(unasked.status.code(), Some(2));
    let said = String::from_utf8(unasked.stderr).unwrap();
    assert!(
        said.starts_with("lunarlight-shots: --out names no directory\n\nusage: "),
        "{said}"
    );

    let out = scratch.path().join("out");
    let ended = ran(
        &["--out", out.to_str().unwrap(), "https://a.example/"],
        &bin,
        &temp,
    )
    .unwrap();
    assert_eq!(ended.status.code(), Some(2));
    assert_eq!(String::from_utf8(ended.stdout).unwrap(), "");
    assert_eq!(
        String::from_utf8(ended.stderr).unwrap(),
        "lunarlight-shots: the browser ended before it listened\n"
    );
    assert!(out.is_dir());
}
