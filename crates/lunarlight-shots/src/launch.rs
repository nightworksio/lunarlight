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

/// The most of a browser's output, 64 KiB, read at a look for where it listens.
pub const MOST_LOG_BYTES: usize = 65_536;

/// Why no browser was started.
#[derive(Debug)]
pub enum NotStarted {
    /// No directory of the PATH holds one of the browser's programs, and
    /// no directory of applications holds its app.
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
                "no {} is on the PATH or among the applications: name its program with --binary",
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

/// What makes a directory that is its owner's alone. A host that is no
/// Unix keeps a directory from others by where it is.
fn private() -> std::fs::DirBuilder {
    let builder = std::fs::DirBuilder::new();
    #[cfg(unix)]
    let builder = {
        let mut owned = builder;
        std::os::unix::fs::DirBuilderExt::mode(&mut owned, 0o700);
        owned
    };
    builder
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
/// as the host writes one: the first of its programs a directory holds
/// that can be run, as a shell would take it, so a stale download of the
/// name is passed over for a browser later on the PATH.
#[must_use]
pub fn find(kind: Kind, path: &OsStr) -> Option<PathBuf> {
    let directories: Vec<PathBuf> = std::env::split_paths(path).collect();
    kind.programs().iter().find_map(|program| {
        directories
            .iter()
            .map(|directory| directory.join(program))
            .find(|file| runnable(file))
    })
}

/// The directories of applications a browser's app is looked for in: on
/// macOS, which keeps the program of an app off the PATH and in the app,
/// `/Applications` and the user's own under `home`, where that is known;
/// on another system, none.
#[must_use]
pub fn applications(macos: bool, home: Option<&OsStr>) -> Vec<PathBuf> {
    if !macos {
        return Vec::new();
    }
    let own = home.map(|home| Path::new(home).join("Applications"));
    std::iter::once(PathBuf::from("/Applications"))
        .chain(own)
        .collect()
}

/// The program of the app `kind` is installed as in the first of
/// `applications` that holds one that can be run, each a directory of
/// applications as macOS has them: `/Applications` and the user's own.
#[must_use]
pub fn bundled(kind: Kind, applications: &[PathBuf]) -> Option<PathBuf> {
    applications
        .iter()
        .map(|directory| directory.join(kind.bundle()))
        .find(|file| runnable(file))
}

/// Whether `file` is a file that can be run: on Unix, one that somebody
/// may execute.
fn runnable(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        file.metadata()
            .is_ok_and(|held| held.is_file() && held.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        file.is_file()
    }
}

/// What the browser wrote, as far as the first [`MOST_LOG_BYTES`]: where
/// it listens is among the first lines it writes, and a browser that logs
/// much is read no further at each look.
fn said(log: &Path) -> String {
    let mut read = Vec::new();
    let taken = File::open(log).and_then(|file| {
        let most = u64::try_from(MOST_LOG_BYTES).unwrap_or(u64::MAX);
        io::Read::read_to_end(&mut io::Read::take(file, most), &mut read)
    });
    match taken {
        Ok(_) => String::from_utf8_lossy(&read).into_owned(),
        Err(_) => String::new(),
    }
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
        let said = said(&log);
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

    use lunarlight_testkit::{Program, Scratch};

    use super::*;

    /// A directory of this test's own, and a program in it that does what
    /// `script` says, as a shell reads it.
    pub(crate) fn fake(name: &str, script: &str) -> (Scratch, PathBuf) {
        let home = Scratch::new(name).unwrap();
        let program = home.path().join("google-chrome");
        Program::written(&program, &format!("#!/bin/sh\n{script}\n")).unwrap();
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
        // Brave is found by the last of its names where it has no other.
        assert_eq!(find(Kind::Brave, &path), None);
        let brave = home.path().join("brave");
        Program::written(&brave, "").unwrap();
        assert_eq!(find(Kind::Brave, &path), Some(brave));
    }

    #[test]
    fn apps_are_looked_for_in_the_directories_of_applications_of_macos_alone() {
        let home = Some(OsStr::new("/Users/someone"));
        assert_eq!(
            applications(true, home),
            [
                PathBuf::from("/Applications"),
                PathBuf::from("/Users/someone/Applications")
            ]
        );
        assert_eq!(applications(true, None), [PathBuf::from("/Applications")]);
        assert_eq!(applications(false, home), [] as [PathBuf; 0]);
    }

    #[test]
    fn a_browser_is_found_as_its_app_in_the_first_directory_of_applications_that_holds_it() {
        let home = Scratch::new("shots-bundled").unwrap();
        let [none, mine, theirs] = ["none", "mine", "theirs"].map(|name| home.path().join(name));
        let program = |directory: &Path| directory.join(Kind::Edge.bundle());
        for directory in [&mine, &theirs] {
            let file = program(directory);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            Program::written(&file, "").unwrap();
        }
        std::fs::create_dir_all(&none).unwrap();
        let applications = [none.clone(), mine.clone(), theirs];
        assert_eq!(bundled(Kind::Edge, &applications), Some(program(&mine)));
        assert_eq!(bundled(Kind::Chrome, &applications), None);
        assert_eq!(bundled(Kind::Edge, &[]), None);
        // A directory of the program's name is no program.
        std::fs::create_dir_all(program(&none)).unwrap();
        assert_eq!(bundled(Kind::Edge, &[none]), None);
        let brave = mine.join("Brave Browser.app/Contents/MacOS/Brave Browser");
        assert_eq!(bundled(Kind::Brave, &applications), None);
        std::fs::create_dir_all(brave.parent().unwrap()).unwrap();
        // Nor is a file that nobody may run.
        std::fs::write(&brave, "").unwrap();
        assert_eq!(bundled(Kind::Brave, &applications), None);
        Program::written(&brave, "").unwrap();
        assert_eq!(bundled(Kind::Brave, &applications), Some(brave));
    }

    #[test]
    fn a_file_nobody_may_run_is_passed_over_for_a_browser_later_on_the_path() {
        let (home, program) = fake("shots-stale", "exit 0");
        let empty = home.path().join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let path = std::env::join_paths([empty.as_path(), home.path()]).unwrap();
        let stale = empty.join("google-chrome");
        std::fs::write(&stale, "not a program").unwrap();
        assert_eq!(find(Kind::Chrome, &path), Some(program));
        std::fs::set_permissions(&stale, std::fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(find(Kind::Chrome, &path), Some(stale));
    }

    #[test]
    fn a_browser_s_output_is_read_as_far_as_the_most_a_look_reads() {
        let home = Scratch::new("shots-said").unwrap();
        let output = home.path().join("output");
        assert_eq!(said(&output), "");
        let mut long = "a".repeat(MOST_LOG_BYTES);
        long.push_str("past it");
        std::fs::write(&output, &long).unwrap();
        assert_eq!(said(&output), "a".repeat(MOST_LOG_BYTES));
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
            "no edge is on the PATH or among the applications: name its program with --binary"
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
