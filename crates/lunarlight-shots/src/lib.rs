//! Screenshots of the marked elements of web pages, taken by a browser on
//! this machine, as one command, `lunarlight-shots`.
//!
//! A design review, a visual test and a manual's pictures want the same of
//! a browser: this page, whole, and each part somebody marked, cut out.
//! The page marks a part with an attribute whose value names it, `<section
//! data-shot="hero">`, and the command writes a PNG of each page, a PNG of
//! each part, and a manifest that says which file is what.
//!
//! ```text
//! lunarlight-shots --out shots https://app.example/pricing
//! lunarlight-shots --out shots --browser firefox --viewport 390x844 --scale 300 https://app.example/
//! lunarlight-shots --out shots --endpoint ws://127.0.0.1:9222/devtools/browser/<id> https://app.example/
//! ```
//!
//! # The browser
//!
//! `--browser` is `chrome` (the default), `chromium`, `edge` or `firefox`.
//! The command starts the first of the browser's programs the PATH holds,
//! or the one `--binary` names, headless, on a profile made for the run
//! in the system's directory of temporary files, which only its owner may
//! enter.
//!
//! The browser listens on a port of the system's choosing, on this
//! machine alone, and says where: the Chromium family in its profile, and
//! Firefox in its output. When the run is over, or cannot begin, the
//! browser is killed and its profile removed. A signal that ends the
//! command itself ends it before it can do so.
//!
//! No browser is downloaded: one that is not installed is not found, and
//! the command says so. On a system that keeps its browsers off the PATH,
//! `--binary` names the program.
//!
//! `--endpoint` names a browser that is running already, in place of one
//! started here, at a `ws://` address on this machine. It speaks its
//! browser's own protocol, the Chrome `DevTools` Protocol for the Chromium
//! family and `WebDriver` `BiDi` for Firefox, unless `--protocol` says `cdp`
//! or `bidi`.
//!
//! Safari is not driven: it has no WebSocket of its own to drive it over,
//! only its driver's HTTP.
//!
//! # What the command connects to
//!
//! One address: the browser's own WebSocket, at `127.0.0.1`, `localhost`
//! or the loopback address of IPv6. The connection is held to a policy that lists that host
//! and no other and reaches it directly, whatever proxy the environment
//! names, and the address is sent in cleartext, which is how a browser on
//! this machine is reached. The command never fetches a page itself.
//!
//! **The browser loads the addresses it is given**, from where it runs: a
//! server on this machine or its network is as near to it as the internet
//! is. Addresses a stranger wrote need the browser itself kept from what
//! it must not reach, by a network of its own or a proxy, since nothing
//! here stands between the browser and a page.
//!
//! # The files
//!
//! `page-<n>.png` is the page numbered `n`, from zero, whole, and
//! `page-<n>-<p>-<name>.png` its `p`th marked element, by the name its
//! attribute gives it. A name is letters, digits, `.`, `_` and `-`, so no
//! name leads out of the directory.
//!
//! `manifest.json` lists each page with
//! its address, its size, whether it was cut short at 16,384 pixels, its
//! file and its elements, each with its rectangle and its file, or with
//! why it was not shot (`zero_size` or `off_page`); and each page that
//! was not shot, with the reason. An address is written without its
//! query, which may hold a token.
//!
//! # A tab of its own
//!
//! The library holds what the command is made of, and beside it a [`Tab`]
//! of a browser it started: gone to an address in, told of keys and of a
//! composition as a person's keyboard tells it, and asked what a screen
//! reader is handed. A test of a page drives it, each wait for a thing that
//! happens.
//!
//! # The exit code
//!
//! `0` where every page was shot and written, `1` where a page was not,
//! the browser was lost or a file could not be written, and `2` where the
//! command could not begin: its arguments, its output directory, its
//! browser or its connection.

#![forbid(unsafe_code)]

mod browser;
mod carry;
mod endpoint;
mod launch;
mod options;
mod output;
mod tab;

use std::ffi::OsStr;
use std::fmt::Display;
use std::io::Write;
use std::path::Path;

use lunarlight_browser::{Protocol, Shots};
use lunarlight_clock::{Clock, SystemClock};
use lunarlight_egress::Policy;
use lunarlight_socket::WebSockets;

pub use browser::{ACTIVE_PORT, Kind};
pub use carry::{Shot, Socket, carry, open, policy};
pub use endpoint::Endpoint;
pub use launch::{LOOK, LOOKS, NotStarted, Running, find, start};
pub use options::{Options, USAGE};
pub use output::{Directory, Files, MANIFEST, Manifest, element_file, page_file};
pub use tab::{Tab, Untried};

/// The code of a run that shot and wrote every page.
pub const SHOT: u8 = 0;

/// The code of a run that left a page unshot, lost its browser or could
/// not write a file.
pub const FAILED: u8 = 1;

/// The code of a run that could not begin.
pub const UNBEGUN: u8 = 2;

/// One run of the command: `arguments` after the program's name, a
/// browser found on `path`, a PATH as the host writes one, and its
/// profile made under `temp`. What was shot goes to `out`, and what went
/// wrong to `err`. It answers the code the process exits with.
pub fn run(
    arguments: &[String],
    path: &OsStr,
    temp: &Path,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    run_over(
        arguments,
        path,
        temp,
        out,
        err,
        lunarlight_egress_tokio::client,
    )
}

/// [`run`], over the sockets `sockets` makes of the policy the one
/// connection is held to: the one place a run reaches the network, so a
/// caller with sockets of its own hands those over.
pub fn run_over<W: WebSockets, E: Display>(
    arguments: &[String],
    path: &OsStr,
    temp: &Path,
    out: &mut impl Write,
    err: &mut impl Write,
    sockets: impl FnOnce(Policy) -> Result<W, E>,
) -> u8 {
    let clock = SystemClock;
    let stamp = format!("{}-{}", std::process::id(), clock.now().as_nanosecond());
    let begun = Options::read(arguments)
        .map_err(|why| format!("{why}\n\n{USAGE}"))
        .and_then(|options| {
            let files = Directory::at(&options.out)
                .map_err(|why| format!("the output directory cannot be made: {why}"))?;
            let (running, endpoint) = if let Some(endpoint) = options.endpoint.clone() {
                (None, endpoint)
            } else {
                let (running, endpoint) = options
                    .binary
                    .clone()
                    .or_else(|| find(options.browser, path))
                    .ok_or(NotStarted::NotFound(options.browser))
                    .and_then(|program| start(options.browser, &program, temp, &stamp, LOOKS))
                    .map_err(|why| why.to_string())?;
                (Some(running), endpoint)
            };
            let shots = Shots::new(options.plan, options.protocol);
            // Where the socket does not open, the browser is let go of
            // here, and so killed.
            let held = policy(&endpoint).map_err(|why| why.to_string())?;
            let sockets = sockets(held.clone()).map_err(|why| why.to_string())?;
            let socket = open(&sockets, &held, &endpoint, shots.most_bytes())
                .map_err(|why| why.to_string())?;
            Ok((shots, options.protocol, socket, files, running))
        });
    match begun {
        Ok((shots, protocol, mut socket, mut files, running)) => {
            let code = shoot(shots, protocol, &mut socket, &clock, &mut files, out, err);
            drop(socket);
            drop(running);
            code
        }
        Err(why) => {
            let _ = writeln!(err, "lunarlight-shots: {why}");
            UNBEGUN
        }
    }
}

/// `shots`, a run over `protocol`, carried over `socket` by `clock`, each
/// page written into `files` with a manifest of them all. A line for each
/// page goes to `out`, and what went wrong beside the pages to `err`. It
/// answers [`SHOT`] or [`FAILED`].
pub fn shoot<S: Socket, C: Clock>(
    shots: Shots,
    protocol: Protocol,
    socket: &mut S,
    clock: &C,
    files: &mut impl Files,
    out: &mut impl Write,
    err: &mut impl Write,
) -> u8 {
    let mut manifest = Manifest::new(protocol);
    let mut unwritten = None;
    let lost = carry(shots, socket, clock, |shot| match shot {
        Shot::Page(page) => match manifest.page(&mut *files, &page) {
            Ok(()) => {
                let _ = writeln!(out, "shot {} {}", page.index(), page.url().shown());
            }
            Err(why) => unwritten = unwritten.take().or(Some(why)),
        },
        Shot::Failed(failed) => {
            let (index, url) = (failed.index(), failed.url().shown());
            let _ = writeln!(out, "failed {index} {url}: {}", failed.reason().says());
            manifest.failed(&failed);
        }
    });
    // The manifest is written whatever else was not: it says what there is.
    let manifest_unwritten = files.write(MANIFEST, manifest.written().as_bytes()).err();
    let unwritten = unwritten.or(manifest_unwritten);
    if let Some(why) = &lost {
        let _ = writeln!(err, "lunarlight-shots: the browser was lost: {why}");
    }
    if let Some(why) = &unwritten {
        let _ = writeln!(err, "lunarlight-shots: a file could not be written: {why}");
    }
    let (_, failed) = manifest.counts();
    if failed == 0 && lost.is_none() && unwritten.is_none() {
        SHOT
    } else {
        FAILED
    }
}

#[cfg(test)]
mod tests;
