//! The platform's own opener of a page, and whether there is a browser it
//! could open one in.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::page::Page;

/// How long an opener is waited for. One that hands the page to a browser
/// that runs is done in a moment, and one that starts a browser in a few.
const WAITS: Duration = Duration::from_secs(5);

/// What SSH sets for a command it runs, one of which every version does.
const REMOTE: [&str; 3] = ["SSH_CONNECTION", "SSH_CLIENT", "SSH_TTY"];

/// What names the display a program of a desktop is shown on, on a platform
/// whose desktop is X11's or Wayland's.
const DISPLAYS: [&str; 2] = ["WAYLAND_DISPLAY", "DISPLAY"];

/// The variable that names where Windows is.
const SYSTEM_ROOT: &str = "SystemRoot";

/// Where Windows is, unless it says.
const WINDOWS: &str = r"C:\Windows";

/// The status `xdg-open` ends with where the machine has no browser, nor
/// anything else that opens a page.
const NOTHING_OPENS: i32 = 3;

/// The platforms an opener is known of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Platform {
    Mac,
    Windows,
    /// Every other, whose desktop follows the freedesktop.org standards.
    Desktop,
}

/// The one this is built for.
const HERE: Platform = if cfg!(target_os = "macos") {
    Platform::Mac
} else if cfg!(windows) {
    Platform::Windows
} else {
    Platform::Desktop
};

/// A program and what is written before the page's address.
type Opener = (OsString, &'static [&'static str]);

/// Opens `page` in the browser of the person at this machine, waiting for the
/// platform's opener to say how it went, five seconds at most.
///
/// The address is one argument of that program, and no shell reads it.
///
/// # Errors
///
/// [`NoBrowser`], where there is none to open it in, or it was not opened:
/// whoever asked shows [`Page::address`] in its place.
pub fn open(page: &Page) -> Result<(), NoBrowser> {
    opener(HERE, variable).and_then(|(program, before)| ran(&program, before, page, WAITS))
}

/// The variable `name` of the process's environment, where it is set.
fn variable(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// What opens a page on `platform`, with an environment read through `read`.
///
/// Each is named by where the system keeps it where that is known, so that no
/// other program of its name is started in its place.
fn opener(
    platform: Platform,
    read: impl Fn(&str) -> Option<OsString>,
) -> Result<Opener, NoBrowser> {
    let set = |name: &&str| read(name).is_some_and(|value| !value.is_empty());
    if REMOTE.iter().any(set) {
        return Err(NoBrowser::Remote);
    }
    match platform {
        Platform::Mac => Ok(("/usr/bin/open".into(), &[])),
        Platform::Windows => {
            // `start` is a command of `cmd`, which reads `&` and `^` in an
            // address as its own. This is the call that `start` makes for a
            // URL, made with no shell before it.
            let mut program = read(SYSTEM_ROOT).unwrap_or_else(|| WINDOWS.into());
            program.push(r"\System32\rundll32.exe");
            Ok((program, &["url.dll,FileProtocolHandler"]))
        }
        Platform::Desktop if DISPLAYS.iter().any(set) => Ok(("xdg-open".into(), &[])),
        Platform::Desktop => Err(NoBrowser::NoDisplay),
    }
}

/// How `program` went, run with `before` and the address of `page` as its
/// arguments, and with nothing to read or write; one still running once
/// `waits` is over opened it.
fn ran(program: &OsStr, before: &[&str], page: &Page, waits: Duration) -> Result<(), NoBrowser> {
    let mut opening = Command::new(program)
        .args(before)
        .arg(page.address())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => NoBrowser::NoOpener,
            _ => NoBrowser::Failed,
        })?;
    let (tell, told) = mpsc::channel();
    // A thread of its own waits, for as long as the opener runs, so that a
    // browser that outlives the wait leaves nothing unread when it ends.
    let waiting = thread::Builder::new().spawn(move || tell.send(opening.wait()).ok());
    drop(waiting);
    let Ok(ended) = told.recv_timeout(waits) else {
        return Ok(());
    };
    match ended.map(|status| status.code()) {
        Ok(Some(0)) => Ok(()),
        Ok(Some(NOTHING_OPENS)) => Err(NoBrowser::NoOpener),
        _ => Err(NoBrowser::Failed),
    }
}

/// Why no page was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NoBrowser {
    /// The command runs over SSH, so its person is at another machine, whose
    /// browser it cannot reach.
    Remote,
    /// The machine shows no display: a server, or a container.
    NoDisplay,
    /// The machine has nothing that opens a page.
    NoOpener,
    /// What opens a page could not be started, or did not open it.
    Failed,
}

impl NoBrowser {
    /// Its kind, in `snake_case`: `remote`, `no_display`, `no_opener` or
    /// `failed`.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Remote => "remote",
            Self::NoDisplay => "no_display",
            Self::NoOpener => "no_opener",
            Self::Failed => "failed",
        }
    }
}

impl fmt::Display for NoBrowser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Remote => "No browser was opened, as this runs over SSH",
            Self::NoDisplay => "No browser was opened, as this machine has no display",
            Self::NoOpener => "No browser was opened, as this machine has none that is known",
            Self::Failed => "No browser was opened, as the one that was asked did not",
        })
    }
}

impl std::error::Error for NoBrowser {}

#[cfg(test)]
mod tests;
