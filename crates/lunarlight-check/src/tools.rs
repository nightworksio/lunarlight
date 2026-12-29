//! The tools a check starts, found on a PATH and run in the project's
//! directory, with that PATH, so a script a tier runs finds the same tools
//! the tier does.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::PathBuf;
use std::process::Command;

use crate::output::shown;

/// Where the checks find their tools, and the directory they run them in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tools {
    variable: OsString,
    path: Vec<PathBuf>,
    directory: PathBuf,
}

/// How a tool ended: whether it passed, and what it said.
///
/// What it said is kept as a report shows it, the end of it with every
/// credential withheld, and what it answered on its standard output whole,
/// for the check that reads it.
///
/// Its `Debug` says how long each is and shows neither: the standard
/// output is kept as the tool wrote it, credentials and all.
#[derive(Clone, PartialEq, Eq)]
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
            variable: path.to_owned(),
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

    /// The directory the tools run in, the project's.
    #[must_use]
    pub fn directory(&self) -> &std::path::Path {
        &self.directory
    }

    /// `program` run with `arguments`, or nothing where no directory of the
    /// PATH holds it. Its output is what it wrote to its standard output and
    /// then to its standard error. One that cannot be started fails, and its
    /// output says why.
    #[must_use]
    pub fn run<S: AsRef<OsStr>>(&self, program: &str, arguments: &[S]) -> Option<Ran> {
        self.run_with(program, arguments, &[])
    }

    /// [`Tools::run`], with each of `variables` set in the tool's
    /// environment beside the PATH it was found on.
    #[must_use]
    pub fn run_with<S: AsRef<OsStr>>(
        &self,
        program: &str,
        arguments: &[S],
        variables: &[(&str, &OsStr)],
    ) -> Option<Ran> {
        let file = self.find(program)?;
        let ran = Command::new(&file)
            .args(arguments)
            .current_dir(&self.directory)
            .env("PATH", &self.variable)
            .envs(variables.iter().copied())
            .output();
        Some(match ran {
            Ok(output) => {
                let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                Ran {
                    passed: output.status.success(),
                    output: shown(&stdout, &String::from_utf8_lossy(&output.stderr)),
                    stdout,
                }
            }
            Err(error) => Ran {
                passed: false,
                output: shown(
                    &format!("{} could not be started: {error}", file.display()),
                    "",
                ),
                stdout: String::new(),
            },
        })
    }
}

/// Shows whether the tool passed and the length of what it said, never
/// the words: a tool that printed a credential would have a `{ran:?}`
/// print it too.
impl fmt::Debug for Ran {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ran")
            .field("passed", &self.passed)
            .field("output_bytes", &self.output.len())
            .field("stdout_bytes", &self.stdout.len())
            .finish()
    }
}

impl Ran {
    /// Whether the tool exited with success.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.passed
    }

    /// What the tool wrote, its standard output and then its standard
    /// error, as a report shows it: at most the last
    /// [`MOST_OUTPUT`](crate::MOST_OUTPUT) characters, every credential
    /// withheld, trimmed.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_tool_said_is_never_printed_by_debug() {
        let token = "s3cr3t-of-the-tool";
        let ran = Ran {
            passed: false,
            output: format!("failed with {token}"),
            stdout: format!("GITHUB_TOKEN={token}\n"),
        };
        assert_eq!(
            format!("{ran:?}"),
            "Ran { passed: false, output_bytes: 30, stdout_bytes: 32 }"
        );
        assert!(!format!("{ran:#?}").contains(token));
    }
}
