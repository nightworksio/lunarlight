//! The binary the build steps ask: `just wasm` for the core crates, and the
//! vectors step for the engines.

use std::path::Path;
use std::process::{Command, Output};

fn asked(arguments: &[&str]) -> Output {
    asked_in(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
        arguments,
    )
}

fn asked_in(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_lunarlight-arch"))
        .args(arguments)
        .current_dir(directory)
        .output()
        .expect("the binary runs")
}

#[test]
fn it_lists_the_core_crates_with_a_js_feature_from_the_manifests() {
    let output = asked(&["js"]);
    assert!(output.status.success());
    let named = lines(&output.stdout);
    assert!(named.contains(&"lunarlight-clock"));
    assert!(named.contains(&"lunarlight-rand"));
    assert!(!named.contains(&"lunarlight-http"));
    assert_eq!(output.stderr, b"");
}

#[test]
fn it_fails_where_there_is_no_workspace_to_read() {
    let output = asked_in(&std::env::temp_dir(), &["js"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    let said = lines(&output.stderr);
    assert!(
        said.first()
            .is_some_and(|line| line.starts_with("lunarlight-arch: cargo metadata did not answer"))
    );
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
fn it_lists_each_host_of_moth_with_the_target_it_runs_on() {
    let output = asked(&["hosts"]);
    assert!(output.status.success());
    assert_eq!(
        lines(&output.stdout),
        [
            "lunarlight-moth-wasi-http wasm32-wasip2",
            "lunarlight-moth-fetch-handler wasm32-unknown-unknown",
            "lunarlight-moth-hyper host",
            "lunarlight-moth-tokio host",
            "lunarlight-moth-fetch wasm32-unknown-unknown",
            "lunarlight-moth-workers wasm32-unknown-unknown",
            "lunarlight-moth-wasi wasm32-wasip2",
            "lunarlight-moth-spin wasm32-wasip2",
            "lunarlight-moth-fastly wasm32-wasip1",
            "lunarlight-moth-lambda host",
            "lunarlight-moth-azure host",
        ]
    );
    assert_eq!(output.stderr, b"");
}

/// CI makes a job of each workspace it names, so one under `standalone/`
/// that the table leaves out is gated by nothing: the list is every
/// directory there that holds a workspace.
#[test]
fn it_lists_every_workspace_under_standalone_by_its_directory() {
    let output = asked(&["standalone"]);
    assert!(output.status.success());
    assert_eq!(output.stderr, b"");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut found: Vec<String> = std::fs::read_dir(root.join("standalone"))
        .expect("standalone/ is read")
        .map(|entry| entry.expect("an entry of standalone/").path())
        .filter(|path| path.join("Cargo.toml").is_file())
        .filter_map(|path| Some(path.file_name()?.to_str()?.to_owned()))
        .collect();
    found.sort_unstable();
    let mut named = lines(&output.stdout);
    named.sort_unstable();
    assert!(named.contains(&"lunarlight-store-fastly-kv"));
    assert_eq!(named, found);
}

#[test]
fn it_lists_the_engines_one_to_a_line() {
    let output = asked(&["engines"]);
    assert!(output.status.success());
    assert_eq!(
        lines(&output.stdout),
        [
            "lunarlight-slack",
            "lunarlight-redact",
            "lunarlight-openid",
            "lunarlight-webhook",
            "lunarlight-statement",
            "lunarlight-messageformat",
            "lunarlight-catalog",
            "lunarlight-facts",
            "lunarlight-markdown",
            "lunarlight-prose",
            "lunarlight-aws",
            "lunarlight-aws-lambda",
            "lunarlight-feed",
            "lunarlight-signature",
            "lunarlight-oauth",
            "lunarlight-codeowners",
            "lunarlight-hls",
            "lunarlight-ci",
            "lunarlight-oci",
            "lunarlight-sigstore",
            "lunarlight-mail",
            "lunarlight-gateway",
            "lunarlight-forge",
            "lunarlight-config",
            "lunarlight-llm",
            "lunarlight-llm-workers",
            "lunarlight-llm-spin",
            "lunarlight-token",
            "lunarlight-webpush",
            "lunarlight-ical",
            "lunarlight-webauthn",
            "lunarlight-session",
            "lunarlight-registry",
            "lunarlight-crawl",
            "lunarlight-jsonld",
            "lunarlight-translate",
            "lunarlight-mcp",
            "lunarlight-browser",
            "lunarlight-spa",
            "lunarlight-client",
            "lunarlight-shortcuts",
            "lunarlight-parts",
            "lunarlight-dom",
            "lunarlight-leptos",
            "lunarlight-promql",
            "lunarlight-contract",
            "lunarlight-activitypub",
            "lunarlight-chat",
        ]
    );
}

/// `vectors-touched.sh` reads the engines from `vectors/ENGINES`, so that
/// `just smoke` holds the vectors rule without building this binary. The
/// file says what the binary does.
#[test]
fn the_engines_vectors_touched_reads_are_the_ones_it_lists() {
    let output = asked(&["engines"]);
    assert!(output.status.success());
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let written = std::fs::read_to_string(root.join("vectors/ENGINES")).expect("vectors/ENGINES");
    assert_eq!(
        written.lines().collect::<Vec<_>>(),
        lines(&output.stdout),
        "vectors/ENGINES is what `cargo run -p lunarlight-arch -- engines` prints, one to a line"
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
            [
                "usage: lunarlight-arch <core|engines|js|hosts|standalone|affected|versions|clippy [--write]|umbrella [--write]|readme <crate directory>|vector-schema <component>>"
            ]
        );
    }
}

#[test]
fn it_writes_the_readme_a_crate_doc_gives() {
    for directory in ["crates/lunarlight-lines", "crates/lunarlight-lines/"] {
        let output = asked(&["readme", directory]);
        assert!(output.status.success());
        assert_eq!(output.stderr, b"");
        let written = lines(&output.stdout);
        assert_eq!(written.first(), Some(&"# lunarlight-lines"));
        assert!(written.contains(&"## Lunarlight"));
        assert!(written.contains(
            &"One of [Lunarlight](../../README.md)'s independent components: take it alone,"
        ));
    }
}

#[test]
fn it_says_why_a_readme_cannot_be_written() {
    let output = asked(&["readme", "crates/no-such-crate"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert!(lines(&output.stderr).first().is_some_and(|line| {
        line.starts_with("lunarlight-arch: crates/no-such-crate/Cargo.toml could not be read: ")
    }));
    let output = asked(&["readme", "."]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        lines(&output.stderr),
        ["lunarlight-arch: ./Cargo.toml names no package"]
    );
    let output = asked(&["readme"]);
    assert_eq!(output.status.code(), Some(2));
}

/// Every crate's own `clippy.toml` is what the command writes, which the
/// rule over the manifests holds too, so asking it to write them again
/// writes none.
#[test]
fn it_finds_every_clippy_toml_as_it_writes_them() {
    let output = asked(&["clippy"]);
    assert_eq!(output.stderr, b"");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"");
    let output = asked(&["clippy", "--write"]);
    assert_eq!(output.stderr, b"");
    assert!(output.status.success());
    assert_eq!(
        lines(&output.stdout),
        ["nothing to write: every crate's own clippy.toml is as written"]
    );
}

#[test]
fn it_says_why_the_clippy_tomls_cannot_be_read() {
    for arguments in [&["clippy"][..], &["clippy", "--write"][..]] {
        let output = asked_in(&std::env::temp_dir(), arguments);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(output.stdout, b"");
        assert!(lines(&output.stderr).first().is_some_and(|line| {
            line.starts_with("lunarlight-arch: cargo metadata did not answer")
        }));
    }
    let output = asked(&["clippy", "--check"]);
    assert_eq!(output.status.code(), Some(2));
}

/// The umbrella's manifest and library are what the command writes, which
/// the rule over the carriers holds too, so asking it to write them again
/// writes neither.
#[test]
fn it_finds_the_umbrella_as_it_writes_it() {
    let output = asked(&["umbrella"]);
    assert_eq!(output.stderr, b"");
    assert!(output.status.success());
    assert_eq!(output.stdout, b"");
    let output = asked(&["umbrella", "--write"]);
    assert_eq!(output.stderr, b"");
    assert!(output.status.success());
    assert_eq!(
        lines(&output.stdout),
        ["nothing to write: every whole carrier's manifest and library are as written"]
    );
}

#[test]
fn it_says_why_the_umbrella_cannot_be_read() {
    for arguments in [&["umbrella"][..], &["umbrella", "--write"][..]] {
        let output = asked_in(&std::env::temp_dir(), arguments);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(output.stdout, b"");
        assert!(lines(&output.stderr).first().is_some_and(|line| {
            line.starts_with("lunarlight-arch: cargo metadata did not answer")
        }));
    }
    let output = asked(&["umbrella", "--check"]);
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn it_writes_the_schema_a_component_s_row_gives() {
    let output = asked(&["vector-schema", "backoff"]);
    assert!(output.status.success());
    assert_eq!(output.stderr, b"");
    let written: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("the schema is JSON");
    assert_eq!(written["properties"]["component"]["const"], "backoff");
    assert_eq!(
        written["allOf"][0]["$ref"],
        serde_json::Value::from("../vector.schema.json")
    );
}

#[test]
fn it_says_why_a_vector_schema_cannot_be_written() {
    let output = asked(&["vector-schema", "payments"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert_eq!(
        lines(&output.stderr),
        ["lunarlight-arch: vectors/README.md has no row for `payments`"]
    );
    let output = asked_in(&std::env::temp_dir(), &["vector-schema", "backoff"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(lines(&output.stderr).first().is_some_and(|line| {
        line.starts_with("lunarlight-arch: vectors/README.md could not be read: ")
    }));
    let output = asked(&["vector-schema"]);
    assert_eq!(output.status.code(), Some(2));
}

fn asked_with(arguments: &[&str], directory: &Path, input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lunarlight-arch"))
        .args(arguments)
        .current_dir(directory)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .expect("the binary runs");
    std::io::Write::write_all(child.stdin.as_mut().expect("its input"), input.as_bytes())
        .expect("the paths are written");
    child.wait_with_output().expect("the binary ends")
}

#[test]
fn it_says_what_a_change_reaches() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = asked_with(
        &["affected"],
        &root,
        "crates/lunarlight-files/src/lib.rs\n\nREADME.md\n",
    );
    assert!(output.status.success());
    let named = lines(&output.stdout);
    assert!(named.contains(&"crate lunarlight-files"));
    assert!(named.contains(&"vectors files"));
    assert!(
        named.contains(&"crate lunarlight-redact"),
        "its tests use the test kit, which uses files"
    );
    assert!(!named.contains(&"ts redact"));
    assert!(!named.contains(&"vectors redact"));
    let output = asked_with(&["affected"], &root, "Cargo.lock\n");
    assert_eq!(lines(&output.stdout), ["everything"]);
}

#[test]
fn it_fails_to_say_what_a_change_reaches_outside_a_workspace() {
    let output = asked_with(&["affected"], &std::env::temp_dir(), "Cargo.lock\n");
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
}

#[test]
fn it_lists_every_version_written_by_hand_with_its_file_and_line() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let output = asked(&["versions"]);
    assert!(output.status.success());
    assert_eq!(output.stderr, b"");
    let listed: Vec<String> = lunarlight_arch::versions::stated(&root)
        .expect("the tree is read")
        .iter()
        .map(|place| format!("{}\t{}\t{}", place.file, place.line, place.version))
        .collect();
    assert_eq!(lines(&output.stdout), listed);
    let manifest = std::fs::read_to_string(root.join("Cargo.toml")).expect("it is read");
    let version = lunarlight_arch::versions::of_workspace(&manifest).expect("it has a version");
    assert!(
        listed
            .iter()
            .any(|line| line.starts_with("Cargo.toml\t") && line.ends_with(&format!("\t{version}")))
    );
}

#[test]
fn it_says_why_the_versions_cannot_be_read() {
    let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-versions-unread")
        .expect("the directory is made");
    scratch
        .write("bytes.ts", [0xff, 0xfe])
        .expect("the file is written");
    let output = asked_in(&scratch, &["versions"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert!(lines(&output.stderr).first().is_some_and(|line| {
        line.starts_with("lunarlight-arch: ") && line.contains("bytes.ts could not be read: ")
    }));
}
