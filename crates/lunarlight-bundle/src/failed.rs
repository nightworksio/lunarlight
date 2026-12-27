//! Where a build failed, why, and what to do about it.

use std::fmt;

/// A step of the build, in the order they are taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Step {
    /// The command's arguments, and the files they name.
    Options,
    /// `wasm-bindgen` and `wasm-opt`, at their pins.
    Tools,
    /// The crate, compiled by cargo.
    Compile,
    /// The module's glue, written by `wasm-bindgen`.
    Bind,
    /// The module, shrunk by `wasm-opt`.
    Shrink,
    /// Each file, named by its hash, and the page written with those names.
    Name,
    /// The app, read as its server reads it.
    Check,
    /// The module's size, held to the caller's budget.
    Budget,
    /// The files, written.
    Write,
}

impl Step {
    /// Every step, in the order they are taken.
    pub const ALL: [Self; 9] = [
        Self::Options,
        Self::Tools,
        Self::Compile,
        Self::Bind,
        Self::Shrink,
        Self::Name,
        Self::Check,
        Self::Budget,
        Self::Write,
    ];

    /// The step's name, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Options => "options",
            Self::Tools => "tools",
            Self::Compile => "compile",
            Self::Bind => "bind",
            Self::Shrink => "shrink",
            Self::Name => "name",
            Self::Check => "check",
            Self::Budget => "budget",
            Self::Write => "write",
        }
    }

    /// What to do where it fails.
    #[must_use]
    pub const fn todo(self) -> &'static str {
        match self {
            Self::Options => "Run the command with --help, and mend the argument it names.",
            Self::Tools => {
                "Put the tool on the PATH at the version it is pinned at, or let the command download it; --pins names other pins."
            }
            Self::Compile => {
                "Mend what cargo says. A library needs `crate-type = [\"cdylib\"]` under its `[lib]`, a binary is named with --bin, and rustup needs the target wasm32-unknown-unknown."
            }
            Self::Bind => {
                "Give the crate the wasm-bindgen the command is pinned at, `=` its version, or name the pin of the crate's with --pins."
            }
            Self::Shrink => {
                "Read what wasm-opt says of the module, and report it where the crate is not at fault."
            }
            Self::Name => {
                "Write the address in the page or in a script in quotes and from the root, or in a stylesheet as CSS has it."
            }
            Self::Check => {
                "Mend the page or the file it names: the server would refuse to serve the app."
            }
            Self::Budget => {
                "Take out what the module does not need, or raise --budget where it is worth its download."
            }
            Self::Write => {
                "Name a directory that is not there, that is empty, or that a build before wrote."
            }
        }
    }
}

/// Why nothing was built: the step that failed and what it says.
///
/// What it says is of the project's own files and what its tools wrote, for
/// whoever runs the build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    step: Step,
    why: String,
}

impl Failed {
    /// `step` failed, because `why`.
    pub(crate) fn at(step: Step, why: impl Into<String>) -> Self {
        Self {
            step,
            why: why.into(),
        }
    }

    /// The step that failed.
    #[must_use]
    pub const fn step(&self) -> Step {
        self.step
    }

    /// The step's name, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.step.name()
    }

    /// What it says.
    #[must_use]
    pub fn why(&self) -> &str {
        &self.why
    }
}

impl fmt::Display for Failed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}\n{}", self.kind(), self.why, self.step.todo())
    }
}

impl std::error::Error for Failed {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_step_has_a_name_and_something_to_do() {
        let names: Vec<&str> = Step::ALL.iter().map(|step| step.name()).collect();
        assert_eq!(
            names,
            [
                "options", "tools", "compile", "bind", "shrink", "name", "check", "budget", "write"
            ]
        );
        for step in Step::ALL {
            let failed = Failed::at(step, "it is so");
            assert_eq!((failed.step(), failed.kind()), (step, step.name()));
            assert_eq!(failed.why(), "it is so");
            let said = format!("{}: it is so\n{}", step.name(), step.todo());
            assert_eq!(failed.to_string(), said);
            assert!(step.todo().ends_with('.'), "{}", step.name());
        }
    }
}
