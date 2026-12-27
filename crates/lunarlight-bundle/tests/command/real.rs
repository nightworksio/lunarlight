//! The command over the real tools: a small crate built twice, its module run
//! and its list served, and what each pin names held to its hash.
//!
//! Each test needs the network, and the first two the wasm32 target and Deno, so
//! none runs unless it is asked for, as CI's job `deno-kv` does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use lunarlight_bundle::{FILES, LIST, Pins};
use lunarlight_crypto::Digest;
use lunarlight_spa::{List, Site, Spa};
use lunarlight_testkit::Scratch;

/// A crate for the browser. Its lock file is this repository's, so its
/// `wasm-bindgen` is the one the command's pin writes glue for.
const MANIFEST: &str = r#"[package]
name = "notes-page"
version = "0.0.0"
edition = "2024"

[lib]
crate-type = ["cdylib"]

[dependencies]
wasm-bindgen = "0.2"

[workspace]
"#;

/// It takes a text, hands one to a snippet of JavaScript, and has a panic
/// that names the file it is in.
const CRATE: &str = r#"//! A page that greets.

use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = "export function marked(text) { return `${text}!`; }")]
extern "C" {
    fn marked(text: &str) -> String;
}

/// `name`, greeted.
#[wasm_bindgen]
pub fn greeted(name: &str) -> String {
    assert!(!name.is_empty(), "nobody is greeted");
    marked(&format!("hello {name}"))
}
"#;

const PAGE: &str = r#"<!doctype html>
<title>Notes</title>
<link rel="stylesheet" href="/style.css">
<link rel="preload" as="fetch" crossorigin href="/assets/notes_bg.wasm">
<link rel="modulepreload" href="/assets/notes_glue.js">
<p id="greeting"></p>
<script type="module" src="/assets/greet.js"></script>
"#;

/// The page's own script, which finds the app started.
const GREET: &str = r#"import { greeted } from "/assets/notes.js";
document.getElementById("greeting").textContent = greeted("you");
"#;

/// An app that is a binary, whose `main` does all there is.
const BINARY: &str = r#"//! A page that says hello as it starts.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = console)]
    fn log(text: &str);
}

fn main() {
    log("hello from main");
}
"#;

/// Starts the app of the page `Deno.args[0]` holds, by the script it names.
const STARTING: &str = r#"const directory = `file://${Deno.args[0]}/`;
const page = await Deno.readTextFile(new URL("index.html", directory));
const [, start] = /<script type="module" src="\/([^"]+)">/.exec(page);
await import(new URL(start, directory).href);
"#;

/// Runs the script a build wrote to start its app, as its page does, and says
/// what the app answers.
const SCRIPT: &str = r#"const directory = `file://${Deno.args[0]}/`;
const { files } = JSON.parse(await Deno.readTextFile(new URL("list.json", directory)));
const start = files.find(({ path }) => /\/notes-[0-9a-f]{16}\.js$/.test(path));
const { greeted } = await import(new URL(start.path.slice(1), directory).href);
console.log(greeted("you"));
"#;

/// Where a build is left for the tests of what serves one, where the tests
/// were built with a directory for it.
const LEFT: Option<&str> = option_env!("LUNARLIGHT_TEST_APP");

/// What `command` writes, once it ended well.
fn ran(command: &mut Command) -> String {
    let ended = command.output().unwrap();
    let wrong = String::from_utf8_lossy(&ended.stderr);
    assert!(ended.status.success(), "{command:?}: {wrong}");
    String::from_utf8(ended.stdout).unwrap()
}

/// Writes the crate of the library and its page below `at` of `scratch`.
fn written(scratch: &Scratch, at: &str) {
    let files = [
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", CRATE),
        ("web/index.html", PAGE),
        ("web/greet.js", GREET),
        ("web/style.css", "p { margin: 0 }"),
        ("web/robots.txt", "User-agent: *"),
    ];
    locked(scratch, at, &files);
}

/// Writes the crate of `files` below `at` of `scratch`, locked to what this
/// repository is.
fn locked(scratch: &Scratch, at: &str, files: &[(&str, &str)]) {
    let lock = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.lock");
    let lock = std::fs::read(lock).unwrap();
    scratch.write(format!("{at}/Cargo.lock"), lock).unwrap();
    for (name, text) in files {
        scratch.write(format!("{at}/{name}"), text).unwrap();
    }
    // The versions stay, and what this crate does not use goes, so that the
    // build finds the lock file whole.
    ran(Command::new("cargo")
        .args(["metadata", "--format-version", "1"])
        .current_dir(scratch.path().join(at)));
}

/// Builds the crate below `at` of `scratch` into `out`, and answers every
/// file it wrote.
fn built(scratch: &Scratch, at: &str, out: &Path) -> BTreeMap<String, Vec<u8>> {
    let of = |name: &str| format!("{at}/{name}");
    ran(Command::new(env!("CARGO_BIN_EXE_lunarlight-bundle"))
        .args(["--package", "notes-page", "--name", "notes"])
        .args(["--directory", at, "--page", &of("web/index.html")])
        .args(["--asset", &of("web/style.css")])
        .args(["--under", "/assets/"])
        .args(["--asset", &format!("/assets/greet.js={at}/web/greet.js")])
        .args(["--file", &of("web/robots.txt")])
        .args(["--budget", "40000", "--tools", "tools", "--out"])
        .arg(out)
        .current_dir(scratch.path())
        // Each builds in a directory of its own, from nothing.
        .env_remove("CARGO_TARGET_DIR"));
    let list = String::from_utf8(std::fs::read(out.join(LIST)).unwrap()).unwrap();
    let list = List::read(&list).unwrap();
    let names = list.names().chain([LIST, FILES]);
    names
        .map(|name| (name.to_owned(), std::fs::read(out.join(name)).unwrap()))
        .collect()
}

/// The app of the files `made`, as a server reads them.
fn served(made: &BTreeMap<String, Vec<u8>>) -> Site {
    let list = List::read(std::str::from_utf8(&made[LIST]).unwrap()).unwrap();
    let spa = Spa::of(&list, |name| made.get(name).cloned()).unwrap();
    spa.path("/").site().unwrap()
}

#[test]
#[ignore = "it needs the network, the wasm32-unknown-unknown target and deno"]
fn a_crate_is_the_same_bytes_wherever_it_is_built_and_runs() {
    let scratch = Scratch::new("bundle-real").unwrap();
    let out = LEFT.map_or_else(|| scratch.path().join("dist"), PathBuf::from);
    written(&scratch, "one");
    written(&scratch, "another/and/deeper");
    let made = built(&scratch, "one", &out);
    let again = scratch.path().join("again");
    let again = built(&scratch, "another/and/deeper", &again);
    let names = |made: &BTreeMap<String, Vec<u8>>| made.keys().cloned().collect::<Vec<_>>();
    assert_eq!(names(&made), names(&again));
    let place = scratch.path().display().to_string();
    for (name, bytes) in &made {
        assert!(bytes == &again[name], "{name} is of other bytes");
        // Nothing says where it was built.
        let found = bytes.windows(place.len()).any(|at| at == place.as_bytes());
        assert!(!found, "{name} names the directory it was built in");
    }

    let site = served(&made);
    let paths: Vec<&str> = site.paths().collect();
    let ending = |end: &str| paths.iter().filter(|path| path.ends_with(end)).count();
    // The page's script, the start, the glue and its snippet, the module and
    // the stylesheet, each once.
    assert_eq!(
        [ending(".js"), ending(".wasm"), ending(".css")],
        [4, 1, 1],
        "{paths:?}"
    );
    scratch.write("run.mjs", SCRIPT).unwrap();
    let out = out.canonicalize().unwrap();
    let said = ran(Command::new("deno")
        .args(["run", "--no-config", "--allow-read"])
        .arg(scratch.path().join("run.mjs"))
        .arg(out));
    assert_eq!(said, "hello you!\n");
}

#[test]
#[ignore = "it needs the network, the wasm32-unknown-unknown target and deno"]
fn a_crate_that_is_a_binary_starts_by_its_main() {
    let scratch = Scratch::new("bundle-real-binary").unwrap();
    let manifest = MANIFEST.replace("[lib]\ncrate-type = [\"cdylib\"]\n", "");
    let page = "<script type=\"module\" src=\"/notes_page.js\"></script>";
    let files = [
        ("Cargo.toml", manifest.as_str()),
        ("src/main.rs", BINARY),
        ("web/index.html", page),
    ];
    locked(&scratch, "one", &files);
    let bundle = |more: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_lunarlight-bundle"))
            .args(["--package", "notes-page", "--directory", "one"])
            .args(["--page", "one/web/index.html", "--tools", "tools"])
            .args(["--out", "dist"])
            .args(more)
            .current_dir(scratch.path())
            .env_remove("CARGO_TARGET_DIR")
            .output()
            .unwrap()
    };
    let refused = String::from_utf8(bundle(&[]).stderr).unwrap();
    let why = "`notes-page` has no library, and --bin names a binary of it: `notes-page`";
    assert!(refused.contains(why), "{refused}");
    let built = bundle(&["--bin", "notes-page"]);
    let wrong = String::from_utf8_lossy(&built.stderr);
    assert!(built.status.success(), "{wrong}");

    scratch.write("run.mjs", STARTING).unwrap();
    let out = scratch.path().join("dist").canonicalize().unwrap();
    let said = ran(Command::new("deno")
        .args(["run", "--no-config", "--allow-read"])
        .arg(scratch.path().join("run.mjs"))
        .arg(out));
    assert_eq!(said, "hello from main\n");
}

/// Each platform's build is held to its pin here, on whichever this is: a
/// hash and the names in an archive are read alike anywhere.
#[test]
#[ignore = "it needs the network, for some hundred megabytes"]
fn each_pin_names_the_file_that_is_there_and_the_tool_in_it() {
    let scratch = Scratch::new("bundle-pins").unwrap();
    let pins = Pins::own().unwrap();
    for (tool, pin) in [
        ("wasm-bindgen", pins.wasm_bindgen),
        ("wasm-opt", pins.wasm_opt),
    ] {
        for (system, build) in pin.builds {
            let archive = scratch.path().join(format!("{tool}-{system}.tar.gz"));
            ran(Command::new("curl")
                .args(["-sSfL", "--proto", "=https", "--tlsv1.2", "--retry", "3"])
                .arg("-o")
                .arg(&archive)
                .arg(&build.url));
            let digest = Digest::of(std::fs::read(&archive).unwrap()).hex();
            assert_eq!(digest, build.sha256, "{tool} for {system}");
            let listed = ran(Command::new("tar").arg("tzf").arg(&archive));
            assert!(
                listed.lines().any(|name| name == build.member),
                "{tool} for {system} has no {}",
                build.member
            );
            std::fs::remove_file(&archive).unwrap();
        }
    }
}
