//! Which manager this machine has, and where it reads its definitions.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use lunarlight_clock::Timer;
use lunarlight_daemon::{Installer, Manager, Name, Scope};
use lunarlight_files_std::Directory;
use lunarlight_said::Message;
use lunarlight_withheld::Quoted;

use crate::messages;
use crate::programs::StdCommands;

/// What is there on a Linux that systemd started, and on no other: what
/// `sd_booted(3)` looks at.
const BOOTED: &str = "/run/systemd/system";

/// Where Task Scheduler keeps its tasks. It is handed each on the input of a
/// program, so nothing here reads or writes there.
const TASKS: &str = r"C:\Windows\System32\Tasks";

/// The systems a manager is known of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum System {
    Systemd,
    Mac,
    Windows,
    Other,
}

/// The one this runs on.
fn here() -> System {
    system(std::env::consts::OS, Path::new(BOOTED).is_dir())
}

/// The one Rust calls `os`, which systemd started where it is `booted`.
fn system(os: &str, booted: bool) -> System {
    match os {
        "macos" => System::Mac,
        "windows" => System::Windows,
        _ if booted => System::Systemd,
        _ => System::Other,
    }
}

/// What installs programs on this machine for `owner`, for whoever `scope`
/// says, and waits by `timer` for one to stop.
///
/// # Errors
///
/// [`ManagerError`], where this machine has none that is known, or does not say
/// where a person's definitions are.
pub fn installer<T: Timer>(
    owner: Name,
    scope: Scope,
    timer: T,
) -> Result<Installer<Directory, StdCommands, T>, ManagerError> {
    #[cfg(unix)]
    let person = rustix::process::getuid().as_raw();
    // Windows has no number for whoever runs this, and nothing asks for one
    // there.
    #[cfg(not(unix))]
    let person = 0;
    found(here(), scope, person, |name| std::env::var_os(name))
        .and_then(|(manager, directory)| over(manager, &directory, owner, timer))
}

/// What installs programs for `owner` with `manager`, which reads its
/// definitions in `directory`, and waits by `timer`.
fn over<T: Timer>(
    manager: Manager,
    directory: &Path,
    owner: Name,
    timer: T,
) -> Result<Installer<Directory, StdCommands, T>, ManagerError> {
    // The directory of the machine's own definitions comes with its manager,
    // and so does Task Scheduler's.
    if matches!(
        manager,
        Manager::Systemd(Scope::User) | Manager::Agent { .. }
    ) {
        std::fs::create_dir_all(directory)
            .map_err(|error| ManagerError::Refused(Quoted::new(error)))?;
    }
    let shown = directory
        .to_str()
        .ok_or(ManagerError::Unwritable)?
        .to_owned();
    let (files, programs) = (Directory::new(directory), StdCommands::new());
    Ok(Installer::new(
        manager, owner, files, shown, programs, timer,
    ))
}

/// The manager of `system` and the directory of its definitions, with an
/// environment read through `read`.
fn found(
    system: System,
    scope: Scope,
    person: u32,
    read: impl Fn(&str) -> Option<OsString>,
) -> Result<(Manager, PathBuf), ManagerError> {
    let set = |name: &'static str| {
        read(name)
            .filter(|value| !value.is_empty())
            .ok_or(ManagerError::Unset(name))
    };
    let home = || set("HOME").map(PathBuf::from);
    Ok(match (system, scope) {
        (System::Systemd, Scope::User) => {
            // The standard has a path that is not absolute read as none.
            let config = set("XDG_CONFIG_HOME")
                .map(PathBuf::from)
                .ok()
                .filter(|path| path.has_root());
            let config = match config {
                Some(config) => config,
                None => home()?.join(".config"),
            };
            (Manager::Systemd(scope), config.join("systemd/user"))
        }
        (System::Systemd, Scope::Machine) => {
            (Manager::Systemd(scope), "/etc/systemd/system".into())
        }
        (System::Mac, Scope::User) => {
            let agents = home()?.join("Library/LaunchAgents");
            (Manager::Agent { user: person }, agents)
        }
        (System::Mac, Scope::Machine) => (Manager::Launchd, "/Library/LaunchDaemons".into()),
        (System::Windows, _) => {
            let manager = match scope {
                Scope::Machine => Manager::MachineTask,
                Scope::User => {
                    let text = |name| {
                        set(name)?
                            .into_string()
                            .map_err(|_| ManagerError::Unwritable)
                    };
                    let person = format!("{}\\{}", text("USERDOMAIN")?, text("USERNAME")?);
                    Manager::PersonTask { person }
                }
            };
            (manager, TASKS.into())
        }
        (System::Other, _) => return Err(ManagerError::Unknown),
    })
}

/// Why nothing installs a program on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ManagerError {
    /// It runs none of the managers known here.
    Unknown,
    /// A variable that says where a person's files are is not set.
    Unset(&'static str),
    /// A person's directory or name is no text.
    Unwritable,
    /// A person's directory could not be made.
    Refused(Quoted),
}

impl ManagerError {
    /// Its kind, in `snake_case`: `unknown`, `unset`, `unwritable` or
    /// `refused`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unknown => "unknown",
            Self::Unset(_) => "unset",
            Self::Unwritable => "unwritable",
            Self::Refused(_) => "refused",
        }
    }
}

impl ManagerError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Unknown => messages::unknown(),
            Self::Unset(name) => messages::unset(name),
            Self::Unwritable => messages::unwritable(),
            Self::Refused(said) => messages::refused(said.as_str()),
        }
    }
}

lunarlight_said::says!(ManagerError);

impl std::error::Error for ManagerError {}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;
    use lunarlight_testkit::{Scratch, StoppedTimer};

    use super::*;

    fn owner() -> Name {
        Name::new("acme").unwrap()
    }

    #[test]
    fn a_system_is_told_by_its_name_and_a_linux_by_what_started_it() {
        for (os, booted, told) in [
            ("macos", false, System::Mac),
            ("windows", false, System::Windows),
            ("linux", true, System::Systemd),
            ("linux", false, System::Other),
            ("freebsd", false, System::Other),
        ] {
            assert_eq!(system(os, booted), told, "{os}");
        }
    }

    #[test]
    fn a_machine_with_a_manager_has_an_installer_for_itself() {
        let made = installer(owner(), Scope::Machine, StoppedTimer::default());
        assert_eq!(made.is_ok(), here() != System::Other);
    }

    #[test]
    fn a_person_s_directory_is_made_and_the_machine_s_is_not() {
        let made = Scratch::new("lunarlight-daemon-std-directory").unwrap();
        let within = |manager, directory: &Path| {
            over(manager, directory, owner(), StoppedTimer::default())
                .map(|_| directory.is_dir())
                .map_err(|refused| refused.kind())
        };
        for (at, manager) in [Manager::Systemd(Scope::User), Manager::Agent { user: 501 }]
            .into_iter()
            .enumerate()
        {
            let directory = made.path().join(format!("person/{at}"));
            assert_eq!(within(manager, &directory), Ok(true), "{at}");
        }
        for manager in [Manager::Systemd(Scope::Machine), Manager::Launchd] {
            assert_eq!(within(manager, &made.path().join("machine")), Ok(false));
        }
        // A file stands where the directory would.
        made.write("file", "").unwrap();
        let below = made.path().join("file/below");
        let refused = within(Manager::Systemd(Scope::User), &below);
        assert_eq!(refused, Err("refused"));
    }

    fn asked(
        system: System,
        scope: Scope,
        set: &[(&str, &str)],
    ) -> Result<(Manager, PathBuf), ManagerError> {
        found(system, scope, 501, |name| {
            let (_, value) = set.iter().find(|(set, _)| *set == name)?;
            Some(OsString::from(value))
        })
    }

    #[test]
    fn a_person_s_units_are_in_their_configuration() {
        let units = |set: &[(&str, &str)]| asked(System::Systemd, Scope::User, set);
        let in_directory = |path: &str| Ok((Manager::Systemd(Scope::User), PathBuf::from(path)));
        let home = ("HOME", "/home/ann");
        let own = in_directory("/home/ann/.config/systemd/user");
        assert_eq!(units(&[home]), own);
        assert_eq!(units(&[home, ("XDG_CONFIG_HOME", "")]), own);
        assert_eq!(units(&[home, ("XDG_CONFIG_HOME", "config")]), own);
        assert_eq!(
            units(&[("XDG_CONFIG_HOME", "/cfg")]),
            in_directory("/cfg/systemd/user")
        );
        assert_eq!(units(&[]), Err(ManagerError::Unset("HOME")));
    }

    #[test]
    fn each_system_has_its_manager_and_its_directory() {
        let home = [("HOME", "/Users/ann")];
        assert_eq!(
            asked(System::Mac, Scope::User, &home),
            Ok((
                Manager::Agent { user: 501 },
                "/Users/ann/Library/LaunchAgents".into()
            ))
        );
        assert_eq!(
            asked(System::Mac, Scope::User, &[]),
            Err(ManagerError::Unset("HOME"))
        );
        assert_eq!(
            asked(System::Mac, Scope::Machine, &[]),
            Ok((Manager::Launchd, "/Library/LaunchDaemons".into()))
        );
        assert_eq!(
            asked(System::Systemd, Scope::Machine, &[]),
            Ok((
                Manager::Systemd(Scope::Machine),
                "/etc/systemd/system".into()
            ))
        );
        for scope in [Scope::User, Scope::Machine] {
            assert_eq!(
                asked(System::Other, scope, &home),
                Err(ManagerError::Unknown)
            );
        }
    }

    #[test]
    fn a_task_is_the_machine_s_or_the_person_s_by_their_name() {
        assert_eq!(
            asked(System::Windows, Scope::Machine, &[]),
            Ok((Manager::MachineTask, TASKS.into()))
        );
        let named = [("USERDOMAIN", "PC"), ("USERNAME", "ann")];
        let person = r"PC\ann".to_owned();
        assert_eq!(
            asked(System::Windows, Scope::User, &named),
            Ok((Manager::PersonTask { person }, TASKS.into()))
        );
        assert_eq!(
            asked(System::Windows, Scope::User, &named[..1]),
            Err(ManagerError::Unset("USERNAME"))
        );
    }

    #[test]
    fn each_reason_says_what_is_missing() {
        for (none, kind, said) in [
            (
                ManagerError::Unknown,
                "unknown",
                "this machine runs no systemd, launchd or Task Scheduler",
            ),
            (
                ManagerError::Unset("HOME"),
                "unset",
                "the variable HOME is not set",
            ),
            (
                ManagerError::Unwritable,
                "unwritable",
                "the person's directory or name is no text",
            ),
            (
                ManagerError::Refused(Quoted::new("read-only")),
                "refused",
                "the person's directory was not made: read-only",
            ),
        ] {
            assert_eq!((none.kind(), none.to_string().as_str()), (kind, said));
            assert_eq!(none.said().id(), format!("daemon_std.{kind}"));
        }
    }
}
