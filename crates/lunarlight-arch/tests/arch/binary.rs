//! The binary the build steps ask: `just wasm` for the core crates, and the
//! vectors step for the engines.

use std::process::{Command, Output};

fn asked(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lunarlight-arch"))
        .args(arguments)
        .output()
        .expect("the binary runs")
}

fn lines(bytes: &[u8]) -> Vec<&str> {
    std::str::from_utf8(bytes)
        .expect("the binary writes text")
        .lines()
        .collect()
}

#[test]
fn it_lists_the_core_crates_one_to_a_line() {
    let output = asked(&["core"]);
    assert!(output.status.success());
    let expected: Vec<&str> = lunarlight_arch::table::core_crates().collect();
    assert_eq!(lines(&output.stdout), expected);
    assert_eq!(output.stderr, b"");
}

#[test]
fn it_lists_the_engines_one_to_a_line() {
    let output = asked(&["engines"]);
    assert!(output.status.success());
    assert_eq!(
        lines(&output.stdout),
        [
            "lunarlight-redact",
            "lunarlight-webhook",
            "lunarlight-statement"
        ]
    );
}

#[test]
fn it_says_how_it_is_used_when_asked_anything_else() {
    for arguments in [&[][..], &["layers"][..]] {
        let output = asked(arguments);
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(output.stdout, b"");
        assert_eq!(
            lines(&output.stderr),
            ["usage: lunarlight-arch <core|engines>"]
        );
    }
}
