//! The port a manager is asked through.

use std::fmt;

use lunarlight_said::Message;
use lunarlight_secret::withheld::Quoted;

use crate::messages;

/// The program that speaks to a manager.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Program {
    /// systemd's.
    Systemctl,
    /// launchd's.
    Launchctl,
    /// Task Scheduler's.
    Schtasks,
    /// Windows' own shell, which hands Task Scheduler a task it was itself
    /// handed on its input: `schtasks` takes one from a file alone.
    Powershell,
}

impl Program {
    /// Its name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Systemctl => "systemctl",
            Self::Launchctl => "launchctl",
            Self::Schtasks => "schtasks",
            Self::Powershell => "powershell",
        }
    }
}

impl fmt::Display for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// How a program ended, and what it wrote.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Ran {
    /// The status it ended with; none where something else ended it.
    pub status: Option<i32>,
    /// What it wrote to its output.
    pub output: Vec<u8>,
    /// What it wrote to its error output.
    pub errors: Vec<u8>,
}

/// What was written is counted and not shown: a manager may quote what the
/// program it runs was handed.
impl fmt::Debug for Ran {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ran")
            .field("status", &self.status)
            .field("output", &self.output.len())
            .field("errors", &self.errors.len())
            .finish()
    }
}

lunarlight_port::port! {
    /// What runs a manager's program.
    ///
    /// It is a port because a core crate starts no process, and because a
    /// test of what installs a program installs none.
    pub trait Commands: Sync {
        /// Runs `program` with `arguments`, each handed over as it is and
        /// read by no shell, with `input` to read and nothing after it, and
        /// waits for it to end. What `input` holds is seen by the program
        /// alone: an implementation writes it to no file.
        ///
        /// A program that ends with any status is an answer.
        ///
        /// # Errors
        ///
        /// Where it could not be started, did not end within the time the
        /// implementation gives it, or wrote more than it reads.
        fn run(
            &self,
            program: Program,
            arguments: Vec<String>,
            input: Vec<u8>,
        ) -> impl Future<Output = Result<Ran, CommandsError>> + Send => run_boxed;
    }

    /// [`Commands`] as a trait object: every `Commands` is one, and a
    /// `dyn DynCommands` is a [`Commands`] again.
    pub trait DynCommands;
}

/// Why a manager's program was not run to its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandsError {
    program: &'static str,
    why: Why,
}

/// What kept a program from its end.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Why {
    /// What the system said.
    Said(Quoted),
    /// It ran longer than it is waited for.
    Late,
    /// It wrote more than is read.
    Long,
}

impl CommandsError {
    /// `program` was not run, for `reason`.
    #[must_use]
    pub fn new(program: Program, reason: impl fmt::Display) -> Self {
        Self::because(program, Why::Said(Quoted::new(reason)))
    }

    /// `program` was ended, as it ran for longer than it is waited for.
    #[must_use]
    pub const fn late(program: Program) -> Self {
        Self::because(program, Why::Late)
    }

    /// `program` wrote more than is read of it.
    #[must_use]
    pub const fn long(program: Program) -> Self {
        Self::because(program, Why::Long)
    }

    const fn because(program: Program, why: Why) -> Self {
        Self {
            program: program.name(),
            why,
        }
    }

    /// Its kind, `not_run`, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "not_run"
    }

    /// The program's [name](Program::name).
    #[must_use]
    pub const fn program(&self) -> &'static str {
        self.program
    }
}

impl CommandsError {
    pub(crate) fn message(&self) -> Message<'_> {
        match &self.why {
            Why::Said(words) => messages::not_run(self.program, words.as_str()),
            Why::Late => {
                messages::not_run_because(self.program, &messages::why_late()).into_owned()
            }
            Why::Long => {
                messages::not_run_because(self.program, &messages::why_long()).into_owned()
            }
        }
    }
}

lunarlight_said::says!(CommandsError);

impl std::error::Error for CommandsError {}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn what_a_program_wrote_is_counted_and_not_shown() {
        let ran = Ran {
            status: Some(1),
            output: b"hunter2".to_vec(),
            errors: Vec::new(),
        };
        assert_eq!(
            format!("{ran:?}"),
            "Ran { status: Some(1), output: 7, errors: 0 }"
        );
    }

    #[test]
    fn a_program_that_was_not_run_is_named_with_why() {
        for (program, name) in [
            (Program::Systemctl, "systemctl"),
            (Program::Launchctl, "launchctl"),
            (Program::Schtasks, "schtasks"),
            (Program::Powershell, "powershell"),
        ] {
            assert_eq!(program.to_string(), name);
            let error = CommandsError::new(program, "No such file");
            assert_eq!((error.kind(), error.program()), ("not_run", name));
            assert_eq!(
                error.to_string(),
                format!("`{name}` was not run: No such file")
            );
        }
    }

    #[test]
    fn a_program_ended_by_a_bound_says_which() {
        for (error, id, said) in [
            (
                CommandsError::late(Program::Systemctl),
                "daemon.why.late",
                "`systemctl` was not run: it did not end in time",
            ),
            (
                CommandsError::long(Program::Systemctl),
                "daemon.why.long",
                "`systemctl` was not run: it wrote more than is read",
            ),
        ] {
            assert_eq!((error.kind(), error.program()), ("not_run", "systemctl"));
            assert_eq!(error.to_string(), said);
            assert_eq!(
                error.said().json(),
                format!(
                    r#"{{"id":"daemon.not_run_because","arguments":{{"program":"systemctl","reason":{{"id":"{id}","arguments":{{}}}}}}}}"#
                )
            );
        }
    }
}
