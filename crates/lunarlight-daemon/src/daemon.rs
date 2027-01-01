//! What a manager is asked to keep running.

use std::fmt;
use std::time::Duration;

use crate::error::Error;

/// The most bytes a [`Name`] holds.
pub const MOST_NAME_BYTES: usize = 100;

/// The least and the most seconds between two turns of a program that is run
/// again and again: a minute and 31 days, which is what Task Scheduler takes,
/// and every other manager does too.
const TURNS: (u64, u64) = (60, 31 * 24 * 60 * 60);

/// The least and the most seconds a program is given to stop. systemd's own
/// bound is the most: `systemctl` answers once the program stopped, and is
/// waited for in turn.
pub(crate) const STOPS: (u64, u64) = (1, 90);

/// The name a program is installed under, or the one who installs it: letters
/// and digits of ASCII and `_`, in parts with one `.` or `-` between them,
/// such as `nl.acme.agent`.
///
/// It is a file's name, a label, a task's name and a word of a command line,
/// and a name of these characters is one thing to each manager and an option
/// or a path to none.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Name(String);

impl Name {
    /// The name `text`.
    ///
    /// # Errors
    ///
    /// [`Error::Name`] where it is empty, longer than [`MOST_NAME_BYTES`],
    /// or not in such parts.
    pub fn new(text: &str) -> Result<Self, Error> {
        let part = |part: &str| {
            let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
            !part.is_empty() && part.bytes().all(word)
        };
        if text.len() > MOST_NAME_BYTES || !text.split(['.', '-']).all(part) {
            return Err(Error::Name);
        }
        Ok(Self(text.to_owned()))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Whose a program is run for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    /// One person, from when they sign in: it needs no administrator.
    User,
    /// The machine, from when it starts: an administrator installs it.
    Machine,
}

/// When a program that ended is started again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Restart {
    /// Once it failed. Every manager has it.
    #[default]
    OnFailure,
    /// However it ended. Task Scheduler starts no task again that ended
    /// well, so a task that asks for it is refused.
    Always,
    /// Never, until the person signs in or the machine starts again.
    Never,
}

/// A program a manager keeps running, or runs again and again, said once for
/// all of them.
///
/// What a manager has no way to do is refused as its definition is written,
/// as [`Error::Unsaid`], and never left out.
///
/// A definition is a file others may read, and a command line is seen by
/// every user of the machine, so neither holds a credential: the program
/// reads that from a file of its own.
#[derive(Clone, PartialEq, Eq)]
pub struct Daemon {
    pub(crate) name: Name,
    pub(crate) description: String,
    pub(crate) program: String,
    pub(crate) arguments: Vec<String>,
    pub(crate) variables: Vec<(String, String)>,
    pub(crate) directory: Option<String>,
    pub(crate) account: Option<String>,
    pub(crate) output: Option<String>,
    pub(crate) restart: Restart,
    pub(crate) every: Option<Duration>,
    pub(crate) stop: Option<Duration>,
}

/// The arguments and the values of the variables are counted and not shown:
/// whoever put a credential there put it in no log.
impl fmt::Debug for Daemon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Daemon")
            .field("name", &self.name.as_str())
            .field("program", &self.program)
            .field("arguments", &self.arguments.len())
            .field("variables", &self.variables.len())
            .field("restart", &self.restart)
            .field("every", &self.every)
            .finish_non_exhaustive()
    }
}

impl Daemon {
    /// The program at the absolute path `program`, kept running under
    /// `name`, and started again where it fails.
    #[must_use]
    pub fn new(name: Name, program: impl Into<String>) -> Self {
        Self {
            description: name.as_str().to_owned(),
            name,
            program: program.into(),
            arguments: Vec::new(),
            variables: Vec::new(),
            directory: None,
            account: None,
            output: None,
            restart: Restart::OnFailure,
            every: None,
            stop: None,
        }
    }

    /// The name it is kept under.
    #[must_use]
    pub const fn name(&self) -> &Name {
        &self.name
    }

    /// The same, said to a person as `description`: its name unless it is
    /// said.
    #[must_use]
    pub fn described(mut self, description: impl Into<String>) -> Self {
        self.description = description.into();
        self
    }

    /// The same, started with `arguments` after those it has. Each reaches
    /// the program as it is: no shell reads it, and what a manager would
    /// read as its own is escaped.
    #[must_use]
    pub fn arguments<A: Into<String>>(mut self, arguments: impl IntoIterator<Item = A>) -> Self {
        self.arguments.extend(arguments.into_iter().map(Into::into));
        self
    }

    /// The same, with the variable `name` set to `value`, in place of what
    /// it was set to before. Task Scheduler sets none, so a task that asks
    /// for one is refused.
    #[must_use]
    pub fn variable(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        let name = name.into();
        self.variables.retain(|(set, _)| *set != name);
        self.variables.push((name, value.into()));
        self
    }

    /// The same, started in the absolute path `directory`.
    #[must_use]
    pub fn directory(mut self, directory: impl Into<String>) -> Self {
        self.directory = Some(directory.into());
        self
    }

    /// The same, run as `account` in place of the machine's own. It is for
    /// [`Scope::Machine`] alone. On Windows it is `S-1-5-19` or `S-1-5-20`,
    /// the two service accounts with few rights: any other asks for a
    /// password.
    #[must_use]
    pub fn account(mut self, account: impl Into<String>) -> Self {
        self.account = Some(account.into());
        self
    }

    /// The same, with what it writes to its output and its error output
    /// added to the file at the absolute path `output`. Unless it is said,
    /// systemd keeps it in its journal and the others drop it. Task
    /// Scheduler keeps none, so a task that asks for it is refused.
    #[must_use]
    pub fn output(mut self, output: impl Into<String>) -> Self {
        self.output = Some(output.into());
        self
    }

    /// The same, kept running and started again as `restart` says, in place
    /// of [`every`](Self::every) where that was said before.
    #[must_use]
    pub const fn restart(mut self, restart: Restart) -> Self {
        self.restart = restart;
        self.every = None;
        self
    }

    /// The same, run at once and then each time `every` has passed, and not
    /// kept running: for a program that does its work and ends. A turn that
    /// comes while the last one still runs is left out, and one that failed
    /// is run again at the next turn and not before. What
    /// [`restart`](Self::restart) said before is over.
    ///
    /// It is whole seconds, from a minute to 31 days. Any other is refused
    /// as the definition is written.
    ///
    /// A turn that came while the machine slept is not made up for.
    #[must_use]
    pub const fn every(mut self, every: Duration) -> Self {
        self.every = Some(every);
        self
    }

    /// The same, given `stop` to end once it is told to stop, and killed
    /// after that: whole seconds, from one to 90. Unless it is said, systemd
    /// gives a program 90 seconds and launchd 20. Task Scheduler ends a
    /// program without telling it, so a task that asks for this is refused.
    #[must_use]
    pub const fn stops_within(mut self, stop: Duration) -> Self {
        self.stop = Some(stop);
        self
    }

    /// The seconds between two turns, where it is not kept running.
    pub(crate) fn turns(&self) -> Result<Option<u64>, Error> {
        self.every
            .map(|every| seconds("every", every, TURNS))
            .transpose()
    }

    /// The seconds it is given to stop, where that is said.
    pub(crate) fn stops(&self) -> Result<Option<u64>, Error> {
        self.stop
            .map(|stop| seconds("stop", stop, STOPS))
            .transpose()
    }

    /// Refuses a variable whose name is none a program can read.
    pub(crate) fn hold_variables(&self) -> Result<(), Error> {
        let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
        let named = |(name, _): &(String, String)| {
            name.bytes().all(word) && name.starts_with(|first: char| !first.is_ascii_digit())
        };
        if !self.variables.iter().all(named) {
            return Err(Error::Unwritable { what: "variable" });
        }
        Ok(())
    }

    /// Refuses an account for a person's own program, which no manager runs
    /// as another.
    pub(crate) const fn hold_account(&self, scope: Scope) -> Result<(), Error> {
        match (scope, &self.account) {
            (Scope::User, Some(_)) => Err(Error::Unsaid { what: "account" }),
            _ => Ok(()),
        }
    }
}

/// The seconds of `time`, where they are whole and no fewer and no more than
/// `bounds` say.
fn seconds(what: &'static str, time: Duration, bounds: (u64, u64)) -> Result<u64, Error> {
    let (least, most) = bounds;
    let whole = time.as_secs();
    if time.subsec_nanos() == 0 && (least..=most).contains(&whole) {
        Ok(whole)
    } else {
        Err(Error::Unwritable { what })
    }
}

/// `path`, where it is absolute as Unix writes one.
pub(crate) fn rooted<'p>(what: &'static str, path: &'p str) -> Result<&'p str, Error> {
    if path.starts_with('/') {
        Ok(path)
    } else {
        Err(Error::Relative { what })
    }
}

/// `account`, where it is a name a Unix system gives one.
pub(crate) fn account(name: &str) -> Result<&str, Error> {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.');
    if name.bytes().all(known) && !name.is_empty() && !name.starts_with(['-', '.']) {
        Ok(name)
    } else {
        Err(Error::Unwritable { what: "account" })
    }
}

/// `text`, which the definition writes as `what`, as the text of an element
/// of XML.
pub(crate) fn text(what: &'static str, text: &str) -> Result<String, Error> {
    lunarlight_xml::Escape::new()
        .text(text)
        .map(std::borrow::Cow::into_owned)
        .map_err(|_| Error::Unwritable { what })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_parts_of_letters_digits_and_underscores() {
        for name in ["acme", "nl.acme.agent", "acme-agent_2", "A"] {
            assert_eq!(Name::new(name).unwrap().to_string(), name);
        }
        for name in [
            "", ".acme", "-acme", "acme.", "acme-", "a..b", "a--b", "a.-b", "a b", "a/b", "a\\b",
            "é", "a\n", "a%i", "a@b",
        ] {
            assert_eq!(Name::new(name), Err(Error::Name), "{name:?}");
        }
        assert!(Name::new(&"a".repeat(MOST_NAME_BYTES)).is_ok());
        assert_eq!(
            Name::new(&"a".repeat(MOST_NAME_BYTES + 1)),
            Err(Error::Name)
        );
    }

    #[test]
    fn neither_an_argument_nor_a_variable_is_shown() {
        let daemon = Daemon::new(Name::new("acme").unwrap(), "/usr/bin/acme")
            .arguments(["--key", "hunter2"])
            .variable("KEY", "hunter2");
        assert_eq!(daemon.name().as_str(), "acme");
        let shown = format!("{daemon:?}");
        assert!(!shown.contains("hunter2"), "{shown}");
        assert!(shown.contains("arguments: 2, variables: 1"), "{shown}");
    }

    #[test]
    fn a_time_is_whole_seconds_within_what_every_manager_takes() {
        let daemon = || Daemon::new(Name::new("acme").unwrap(), "/bin/acme");
        let day = 24 * 60 * 60;
        for every in [60, 61, 31 * day] {
            let turns = daemon().every(Duration::from_secs(every)).turns();
            assert_eq!(turns, Ok(Some(every)));
        }
        for every in [
            Duration::ZERO,
            Duration::from_secs(59),
            Duration::from_millis(60_500),
            Duration::from_secs(31 * day + 1),
        ] {
            let refused = Err(Error::Unwritable { what: "every" });
            assert_eq!(daemon().every(every).turns(), refused, "{every:?}");
        }
        for stop in [1, 90] {
            let stops = daemon().stops_within(Duration::from_secs(stop)).stops();
            assert_eq!(stops, Ok(Some(stop)));
        }
        for stop in [0, 91] {
            let stops = daemon().stops_within(Duration::from_secs(stop)).stops();
            assert_eq!(stops, Err(Error::Unwritable { what: "stop" }));
        }
        assert_eq!((daemon().turns(), daemon().stops()), (Ok(None), Ok(None)));
        // The last that is said of when it runs holds.
        let kept = daemon().every(Duration::ZERO).restart(Restart::Never);
        assert_eq!(kept.turns(), Ok(None));
    }

    #[test]
    fn a_variable_has_a_name_every_program_reads() {
        let with = |name: &str| {
            Daemon::new(Name::new("acme").unwrap(), "/bin/acme")
                .variable("GOOD_1", "")
                .variable(name, "")
                .hold_variables()
        };
        assert_eq!(with("_A9"), Ok(()));
        for name in ["", "9A", "A=B", "A B", "é"] {
            let refused = Err(Error::Unwritable { what: "variable" });
            assert_eq!(with(name), refused, "{name:?}");
        }
    }
}
