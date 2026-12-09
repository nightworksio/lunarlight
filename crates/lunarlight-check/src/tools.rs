//! The tools a check starts, found on a PATH and run in the project's
//! directory.

use std::ffi::OsStr;
use std::path::PathBuf;
use std::process::Command;

/// Where the checks find their tools, and the directory they run them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    path: Vec<PathBuf>,
    directory: PathBuf,
}

/// How a tool ended: whether it passed, and what it said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    passed: bool,
    output: String,
    stdout: String,
}

impl Tools {
    /// The tools in the directories of `path`, a PATH as the host writes
    /// one, each run in `directory`.
    #[must_use]
    pub fn new(path: &OsStr, directory: impl Into<PathBuf>) -> Self {
        Self {
            path: std::env::split_paths(path).collect(),
            directory: directory.into(),
        }
    }

    /// The file `program` is on the PATH, the first directory's where
    /// several hold one.
    #[must_use]
    pub fn find(&self, program: &str) -> Option<PathBuf> {
        self.path
            .iter()
            .map(|directory| directory.join(program))
            .find(|file| file.is_file())
    }

    /// `program` run with `arguments`, or nothing where no directory of the
    /// PATH holds it. Its output is what it wrote to its standard output and
    /// then to its standard error. One that cannot be started fails, and its
    /// output says why.
    #[must_use]
    pub fn run<S: AsRef<OsStr>>(&self, program: &str, arguments: &[S]) -> Option<Ran> {
        let file = self.find(program)?;
        let ran = Command::new(&file)
            .args(arguments)
            .current_dir(&self.directory)
            .output();
        Some(match ran {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                Ran {
                    passed: output.status.success(),
                    output: format!("{stdout}{}", String::from_utf8_lossy(&output.stderr)),
                    stdout,
                }
            }
            Err(error) => Ran {
                passed: false,
                output: format!("{} could not be started: {error}", file.display()),
                stdout: String::new(),
            },
        })
    }
}

impl Ran {
    /// Whether the tool exited with success.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.passed
    }

    /// What the tool wrote, its standard output and then its standard
    /// error.
    #[must_use]
    pub fn output(&self) -> &str {
        &self.output
    }

    /// What the tool wrote to its standard output alone: what it answers,
    /// without the warnings it writes beside it.
    #[must_use]
    pub fn stdout(&self) -> &str {
        &self.stdout
    }
}
