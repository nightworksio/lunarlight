//! The platform's own opener of a page, and whether there is a browser it
//! could open one in.

use std::ffi::{OsStr, OsString};
use std::io;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use lunarlight_said::Message;

use crate::messages;
use crate::page::Page;

/// How long an opener is waited for. One that hands the page to a browser
/// that runs is done in a moment, and one that starts a browser in a few.
const WAITS: Duration = Duration::from_secs(5);

/// How often an opener is looked at where no thread of its own waits for it.
const LOOKS: Duration = Duration::from_millis(10);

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
/// [`OpenError`], where there is none to open it in, or it was not opened:
/// whoever asked shows [`Page::address`] in its place.
pub fn open(page: &Page) -> Result<(), OpenError> {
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
) -> Result<Opener, OpenError> {
    let set = |name: &&str| read(name).is_some_and(|value| !value.is_empty());
    if REMOTE.iter().any(set) {
        return Err(OpenError::Remote);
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
        Platform::Desktop => Err(OpenError::NoDisplay),
    }
}

/// How `program` went, run with `before` and the address of `page` as its
/// arguments, and with nothing to read or write; one still running once
/// `waits` is over opened it.
fn ran(program: &OsStr, before: &[&str], page: &Page, waits: Duration) -> Result<(), OpenError> {
    let opening = Command::new(program)
        .args(before)
        .arg(page.address())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => OpenError::NoOpener,
            _ => OpenError::Failed,
        })?;
    let (tell, told) = mpsc::channel();
    let (hand, handed) = mpsc::channel::<Child>();
    // A thread of its own waits, for as long as the opener runs, so that a
    // browser that outlives the wait leaves nothing unread when it ends.
    drop(thread::Builder::new().spawn(move || {
        if let Ok(mut opening) = handed.recv() {
            tell.send(opening.wait()).ok();
        }
    }));
    settled(waited(&hand, &told, opening, waits))
}

/// How `opening` ended, handed to the thread that waits for it through `hand`
/// and told by it through `told`, until `waits` is over. Where that thread
/// could not be started, or is gone, nobody takes it, and it is looked at from
/// here.
fn waited(
    hand: &Sender<Child>,
    told: &Receiver<io::Result<ExitStatus>>,
    opening: Child,
    waits: Duration,
) -> Result<io::Result<ExitStatus>, RecvTimeoutError> {
    match hand.send(opening) {
        Ok(()) => told.recv_timeout(waits),
        Err(mpsc::SendError(mut opening)) => looked_at(&mut opening, waits),
    }
}

/// How an opener went: still running once the wait was over is opened, and
/// one nobody could wait for is failed.
fn settled(ended: Result<io::Result<ExitStatus>, RecvTimeoutError>) -> Result<(), OpenError> {
    match ended {
        Err(RecvTimeoutError::Timeout) => Ok(()),
        Err(RecvTimeoutError::Disconnected) => Err(OpenError::Failed),
        Ok(ended) => match ended.map(|status| status.code()) {
            Ok(Some(0)) => Ok(()),
            Ok(Some(NOTHING_OPENS)) => Err(OpenError::NoOpener),
            _ => Err(OpenError::Failed),
        },
    }
}

/// How `opening` ended, looked at every few milliseconds on this thread
/// until `waits` is over.
fn looked_at(
    opening: &mut Child,
    waits: Duration,
) -> Result<io::Result<ExitStatus>, RecvTimeoutError> {
    let began = Instant::now();
    loop {
        if let Some(ended) = opening.try_wait().transpose() {
            return Ok(ended);
        }
        let waited = began.elapsed();
        if waited >= waits {
            return Err(RecvTimeoutError::Timeout);
        }
        thread::sleep(LOOKS.min(waits.saturating_sub(waited)));
    }
}

/// Why no page was opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OpenError {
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

impl OpenError {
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

impl OpenError {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Remote => messages::browser_remote(),
            Self::NoDisplay => messages::browser_no_display(),
            Self::NoOpener => messages::browser_no_opener(),
            Self::Failed => messages::browser_failed(),
        }
    }
}

lunarlight_said::says!(OpenError);

impl std::error::Error for OpenError {}

#[cfg(test)]
mod tests;
