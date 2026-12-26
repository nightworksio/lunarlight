//! A browser started for one run, on a profile made for it, and taken
//! away again when the run is over.

use std::ffi::OsStr;
use std::fmt;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use crate::browser::{ACTIVE_PORT, Kind};
use crate::endpoint::Endpoint;

/// How long passes between two looks at where the browser listens.
pub const LOOK: Duration = Duration::from_millis(50);

/// How many looks a browser is given to say where it listens: half a
/// minute of them.
pub const LOOKS: u32 = 600;

/// Why no browser was started.
#[derive(Debug)]
pub enum NotStarted {
    /// No directory of the PATH holds one of the browser's programs.
    NotFound(Kind),
    /// The profile could not be made, or the program not started.
    Failed(io::Error),
    /// The browser ended before it said where it listens.
    Ended,
    /// The browser did not say where it listens in the time it is given.
    Silent,
}

impl fmt::Display for NotStarted {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound(kind) => write!(
                f,
                "no {} is on the PATH: name its program with --binary",
                kind.name()
            ),
            Self::Failed(error) => write!(f, "the browser could not be started: {error}"),
            Self::Ended => f.write_str("the browser ended before it listened"),
            Self::Silent => f.write_str("the browser did not say where it listens"),
        }
    }
}

/// A directory made for one run, removed with all it holds when it is let
/// go of.
#[derive(Debug)]
struct Fresh(PathBuf);

impl Fresh {
    /// A directory under `temp` that was not there before, which only its
    /// owner may enter, named by `stamp` and a count: an attempt whose name
    /// is taken, by a directory, a file or a link, tries the next, and
    /// what the last of them failed with is answered where none is made.
    fn under(temp: &Path, stamp: &str) -> io::Result<Self> {
        let made = |attempt: u32| {
            let path = temp.join(format!("lunarlight-shots-{stamp}-{attempt}"));
            private().create(&path).map(|()| Self(path))
        };
        (1..16).fold(made(0), |tried, attempt| tried.or_else(|_| made(attempt)))
    }
}

impl Drop for Fresh {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// What makes a directory that is its owner's alone.
#[cfg(unix)]
fn private() -> std::fs::DirBuilder {
    let mut builder = std::fs::DirBuilder::new();
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder
}

/// What makes a directory, on a host whose directories are kept from
/// others by where they are.
#[cfg(not(unix))]
fn private() -> std::fs::DirBuilder {
    std::fs::DirBuilder::new()
}

/// A browser this command started. Letting go of it kills the browser,
/// waits for it to end, and removes its profile, however the run ended.
#[derive(Debug)]
pub struct Running {
    child: Child,
    // Removed after the browser that writes into it has ended.
    home: Fresh,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Running {
    /// The directory made for this browser, which holds its profile.
    #[must_use]
    pub fn home(&self) -> &Path {
        &self.home.0
    }
}

/// The file `kind` is installed as in the directories of `path`, a PATH
/// as the host writes one: the first of its programs a directory holds.
#[must_use]
pub fn find(kind: Kind, path: &OsStr) -> Option<PathBuf> {
    let directories: Vec<PathBuf> = std::env::split_paths(path).collect();
    kind.programs().iter().find_map(|program| {
        directories
            .iter()
            .map(|directory| directory.join(program))
            .find(|file| file.is_file())
    })
}

/// `program` started as a `kind`, headless, on a fresh profile under
/// `temp` named by `stamp`, and where it listens once it has said so, at
/// two looks in a row, within `looks` looks.
///
/// The browser reads nothing from this command and writes its output to a
/// file beside its profile. It is killed, and its profile removed, where
/// this fails as where the [`Running`] is let go of.
///
/// # Errors
///
/// Where the profile cannot be made or the program started, and where the
/// browser ends or stays silent before it listens.
pub fn start(
    kind: Kind,
    program: &Path,
    temp: &Path,
    stamp: &str,
    looks: u32,
) -> Result<(Running, Endpoint), NotStarted> {
    let home = Fresh::under(temp, stamp).map_err(NotStarted::Failed)?;
    let profile = home.0.join("profile");
    let log = home.0.join("output");
    let child = private()
        .create(&profile)
        .and_then(|()| File::create(&log))
        .and_then(|output| {
            Command::new(program)
                .args(kind.arguments(&profile))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(output)
                .spawn()
        })
        .map_err(NotStarted::Failed)?;
    let mut running = Running { child, home };
    let mut last = None;
    for _ in 0..looks {
        let port = std::fs::read_to_string(profile.join(ACTIVE_PORT)).ok();
        let said = std::fs::read_to_string(&log).unwrap_or_default();
        let found = kind.endpoint(port.as_deref(), &said);
        if let Some(endpoint) = settled(&mut last, found) {
            return Ok((running, endpoint));
        }
        if !matches!(running.child.try_wait(), Ok(None)) {
            return Err(NotStarted::Ended);
        }
        std::thread::sleep(LOOK);
    }
    Err(NotStarted::Silent)
}

/// What a look settles: where the browser listens, once this look found
/// what the `last` one did. A file or a line read while it is written is
/// read short once, and whole the next time.
fn settled(last: &mut Option<Endpoint>, found: Option<Endpoint>) -> Option<Endpoint> {
    let same = found == *last;
    *last = found;
    if same { last.clone() } else { None }
}

#[cfg(test)]
#[cfg(unix)]
pub(crate) mod tests {
    use std::os::unix::fs::PermissionsExt;

    use lunarlight_testkit::Scratch;

    use super::*;

    /// A directory of this test's own, and a program in it that does what
    /// `script` says, as a shell reads it.
    pub(crate) fn fake(name: &str, script: &str) -> (Scratch, PathBuf) {
        let home = Scratch::new(name).unwrap();
        let program = home.path().join("google-chrome");
        std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
        (home, program)
    }

    /// The profile a fake is started on, from its third argument.
    const PROFILE: &str = r#"profile="${3#--user-data-dir=}""#;

    /// The script of a program that says where it listens, in its output
    /// and in its profile, and then runs until it is killed.
    pub(crate) fn listening() -> String {
        format!(
            "{PROFILE}\necho started >&2\nprintf '41327\\n/devtools/browser/guid-1' > \"$profile/DevToolsActivePort\"\nexec sleep 60"
        )
    }

    #[test]
    fn a_browser_is_found_as_the_first_of_its_programs_a_path_holds() {
        let (home, program) = fake("shots-found", "exit 0");
        let empty = home.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let path = std::env::join_paths([empty.as_path(), home.path()]).unwrap();
        assert_eq!(find(Kind::Chrome, &path), Some(program));
        assert_eq!(find(Kind::Firefox, &path), None);
        assert_eq!(find(Kind::Chrome, empty.as_os_str()), None);
        // A directory of the program's name is no program.
        std::fs::create_dir_all(empty.join("firefox")).unwrap();
        assert_eq!(find(Kind::Firefox, &path), None);
    }

    #[test]
    fn a_browser_is_started_and_killed_and_its_profile_removed() {
        let (home, program) = fake("shots-started", &listening());
        let (running, endpoint) = start(Kind::Chrome, &program, home.path(), "run", LOOKS).unwrap();
        assert_eq!(
            endpoint.as_str(),
            "ws://127.0.0.1:41327/devtools/browser/guid-1"
        );
        let made = running.home().to_owned();
        assert_eq!(made, home.path().join("lunarlight-shots-run-0"));
        assert!(made.join("profile").is_dir());
        assert_eq!(
            std::fs::read_to_string(made.join("output")).unwrap(),
            "started\n"
        );
        let rights = made.metadata().unwrap().permissions().mode();
        assert_eq!(rights & 0o777, 0o700);
        let id = running.child.id().to_string();
        drop(running);
        assert!(!made.exists());
        let alive = Command::new("kill")
            .args(["-0", &id])
            .stderr(Stdio::null())
            .status();
        assert!(!alive.unwrap().success(), "the browser was left running");
    }

    #[test]
    fn a_browser_that_ends_or_stays_silent_is_not_started() {
        let (home, ended) = fake("shots-ended", "exit 3");
        let refused = start(Kind::Chrome, &ended, home.path(), "run", LOOKS).unwrap_err();
        assert!(matches!(refused, NotStarted::Ended), "{refused}");
        assert_eq!(refused.to_string(), "the browser ended before it listened");
        let (quiet, silent) = fake("shots-silent", "exec sleep 60");
        let refused = start(Kind::Chrome, &silent, quiet.path(), "run", 2).unwrap_err();
        assert!(matches!(refused, NotStarted::Silent), "{refused}");
        assert_eq!(
            refused.to_string(),
            "the browser did not say where it listens"
        );
        assert!(!quiet.path().join("lunarlight-shots-run-0").exists());
        let missing = quiet.path().join("no-such-program");
        let refused = start(Kind::Chrome, &missing, quiet.path(), "run", LOOKS).unwrap_err();
        assert!(matches!(refused, NotStarted::Failed(_)), "{refused}");
        assert!(
            refused
                .to_string()
                .starts_with("the browser could not be started: ")
        );
        assert_eq!(
            NotStarted::NotFound(Kind::Edge).to_string(),
            "no edge is on the PATH: name its program with --binary"
        );
    }

    #[test]
    fn where_a_browser_listens_is_what_two_looks_in_a_row_found() {
        let short = Endpoint::read("ws://127.0.0.1:41327/devtools/browser/gu");
        let whole = Endpoint::read("ws://127.0.0.1:41327/devtools/browser/guid-1");
        let mut last = None;
        assert_eq!(settled(&mut last, None), None);
        assert_eq!(settled(&mut last, short.clone()), None);
        assert_eq!(last, short);
        assert_eq!(settled(&mut last, whole.clone()), None);
        assert_eq!(settled(&mut last, whole.clone()), whole);
        assert_eq!(settled(&mut last, None), None);
        assert_eq!(settled(&mut last, whole.clone()), None);
    }

    #[test]
    fn a_fresh_directory_is_one_that_was_not_there() {
        let (home, _) = fake("shots-fresh", "exit 0");
        let first = Fresh::under(home.path(), "same").unwrap();
        let second = Fresh::under(home.path(), "same").unwrap();
        assert_eq!(first.0, home.path().join("lunarlight-shots-same-0"));
        assert_eq!(second.0, home.path().join("lunarlight-shots-same-1"));
        let kept: Vec<Fresh> = (2..16)
            .map(|_| Fresh::under(home.path(), "same").unwrap())
            .collect();
        let full = Fresh::under(home.path(), "same").unwrap_err();
        assert_eq!(full.kind(), io::ErrorKind::AlreadyExists);
        drop(kept);
        let nowhere = Fresh::under(&home.path().join("missing"), "same").unwrap_err();
        assert_eq!(nowhere.kind(), io::ErrorKind::NotFound);
    }
}
