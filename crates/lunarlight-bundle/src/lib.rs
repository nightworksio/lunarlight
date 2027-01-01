//! Tools, host: a crate for the browser made into the files that are served,
//! as one command, `lunarlight-bundle`.
//!
//! What stands between `cargo build` and a page that runs is the same for
//! every app: the module bound and shrunk, each file named by what it holds
//! so that a browser may keep it for good, the page written with those names,
//! and each file packed once and not for each visitor. The command does it,
//! and writes the list that `lunarlight-spa` serves the files by.
//!
//! ```text
//! lunarlight-bundle --package notes-page --name notes --page web/index.html --asset web/style.css --file web/robots.txt --budget 300000 --out dist
//! ```
//!
//! # The page
//!
//! The page is yours, and names each file by the path it has before its
//! hash, in quotes and from the root:
//!
//! ```text
//! <link rel="stylesheet" href="/style.css">
//! <script type="module" src="/notes.js"></script>
//! ```
//!
//! The command writes the name with the hash in its place, in the page, in a
//! script, and in a stylesheet that names a picture, a font or another
//! stylesheet. There an address is read as CSS says: in `url(…)` without
//! quotes too, with its escapes, and against the stylesheet's own path.
//!
//! `/<name>.js` is a script the command writes, which starts the app. A page
//! that does more has a script of its own, given with `--asset` and named by
//! its `src`. It imports what the crate exports from that same script, and
//! finds the app started:
//!
//! ```text
//! import { greeted } from "/notes.js";
//! document.title = greeted("you");
//! ```
//!
//! So the app needs no inline script, and runs under a policy that lets in
//! the files of its own origin, with no nonce and no hash. An inline script
//! that names one of the app's is refused.
//!
//! `/<name>_bg.wasm` is the module and `/<name>_glue.js` the script of
//! `wasm-bindgen` that loads it. The start names both, and a page may have
//! them fetched ahead: the one by `preload`, the other by `modulepreload`.
//!
//! The start is one file more in the row a browser goes through, and costs one
//! round trip to the server over an inline script. With the glue fetched
//! ahead it costs none.
//!
//! With `--under /assets/` the scripts and the module are below that path, and
//! the page names them there, `/assets/notes.js`. Any other file is where its
//! own `--asset` or `--file` says: `--asset /assets/style.css=web/style.css`.
//!
//! # What it writes
//!
//! - `index.html`, each file by its name with its hash, and each one that is
//!   given with `--file` by its own.
//! - Beside each, `.br` and `.gz`, where that is smaller.
//! - `list.json`, which `lunarlight_spa::List` reads.
//! - `files.rs`, which embeds them all: `LIST`, and `read`, the bytes of a
//!   file by its name. A program takes it as a module, `#[path =
//!   "../dist/files.rs"] mod files;`, and makes its app of the two with
//!   `Spa::of`.
//!
//! They take the place of those a build before wrote there, whole or stopped
//! half way, and of nothing else: a directory or a file that no build wrote,
//! and a link, are refused before anything is changed.
//!
//! The app is read as its server reads it before any of it is written, so a
//! page that names a file nobody gave fails the build and not the start. What
//! the page loads from another origin is the application's to name, with
//! `Spa::outside`, and is looked for as it starts.
//!
//! A path with a part that begins with a dot is refused, as `.env` and
//! `.git/config` are where they are by mistake. `/.well-known/` at the root is
//! taken, which every site has to be read by all.
//!
//! The same crate, page and files make the same bytes, on any machine of the
//! same system and toolchain: no file holds a time, a machine's name or a
//! path of it.
//!
//! # How the crate is compiled
//!
//! The app is the library of the crate, a `cdylib`, or the binary `--bin`
//! names, whose `main` runs as the app starts. A crate that has not the one
//! asked for is refused before anything is compiled, with those it has.
//!
//! Small and as one module, with the flags of `rustc` the command's own: they
//! take the machine's paths out of it. cargo reads flags from one place alone,
//! so `RUSTFLAGS` and the `rustflags` of a `.cargo/config.toml` are passed
//! over. A `cfg` the crate cannot be built without is given by a feature, or
//! by its build script.
//!
//! # The tools
//!
//! `wasm-bindgen` and `wasm-opt` each run at one version. One on the PATH that
//! says it is that version is taken. Any other is downloaded with `curl`, held
//! to the SHA-256 its pin names before `tar` unpacks it, and kept below
//! `--tools`, which is `lunarlight-bundle` in cargo's home where nothing is
//! said.
//!
//! One on the PATH is the user's own, and is taken on what it says its
//! version is: the pin's digest holds only for a download. A build that has
//! to be held to the pins, such as a release's, says `--only-downloaded`, and
//! takes each tool only as downloaded and kept.
//!
//! The pins are the command's own, and `--pins` names others, as JSON of the
//! same form as `src/pins.json` in this crate. `wasm-bindgen` writes glue for
//! the library of its own version alone, so the crate's lock file and the pin
//! name one.
//!
//! # The exit code
//!
//! `0` where the files were written, and `1` where a step failed: the command
//! names the step, what went wrong and what to do about it. A module larger
//! than `--budget`, as its smallest form is downloaded, is such a failure.
//!
//! With the `problem` feature, which is off by default, the `Failed` a program
//! that builds through this crate is handed explains itself as a
//! `lunarlight_problem::Problem`.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;

mod assemble;
mod build;
mod failed;
mod options;
mod output;
mod pack;
mod pins;
#[cfg(feature = "problem")]
mod problem;
mod programs;
mod sheet;

pub use assemble::{Assembled, FILES, LIST, Parts, assemble};
pub use build::build;
pub use failed::{Failed, Step};
pub use options::Options;
pub use pins::{Build, Pin, Pins};
pub use programs::Programs;

/// Runs the command with `arguments`, in the environment `variables`, and
/// answers its exit code. What it built is written to `said`, and why it did
/// not to `wrong`.
pub fn run(
    arguments: &[String],
    variables: &BTreeMap<OsString, OsString>,
    said: &mut impl Write,
    wrong: &mut impl Write,
) -> u8 {
    let options = match Options::read(arguments) {
        Ok(Some(options)) => options,
        Ok(None) => return told(said, options::USAGE, 0),
        Err(failed) => return told(wrong, &format!("lunarlight-bundle: {failed}\n"), 1),
    };
    let variable = |name: &str| variables.get(&OsString::from(name)).cloned();
    let home = variable("CARGO_HOME").map_or_else(
        || PathBuf::from(variable("HOME").unwrap_or_default()).join(".cargo"),
        PathBuf::from,
    );
    let kept = options
        .tools
        .clone()
        .unwrap_or_else(|| home.join("lunarlight-bundle"));
    // A tool runs in a directory of the build's, where a path that is read
    // from this one leads elsewhere.
    let kept = std::path::absolute(&kept).unwrap_or(kept);
    let programs = Programs::new(&variable("PATH").unwrap_or_default(), kept);
    let programs = if options.only_downloaded {
        programs.only_downloaded()
    } else {
        programs
    };
    match build(&options, &programs, &home) {
        Ok(made) => {
            let text = format!(
                "{}: {} files, of whose module a visitor downloads {} bytes\n",
                options.out.display(),
                made.files().len(),
                made.downloaded()
            );
            told(said, &text, 0)
        }
        Err(failed) => told(wrong, &format!("lunarlight-bundle: {failed}\n"), 1),
    }
}

/// `code`, with `text` told; or `1` where nobody could be told it.
fn told(to: &mut impl Write, text: &str, code: u8) -> u8 {
    if to.write_all(text.as_bytes()).is_ok() {
        code
    } else {
        1
    }
}
