//! A program that a test starts, such as the command its own crate builds:
//! its arguments, its environment, its streams and its exit code are a
//! process's own, which no test of a library reaches.

use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Child, Command, Output, Stdio};

/// The variables a program is handed though no test names them: where a run
/// that is measured for coverage writes what it ran, which would count for
/// nothing otherwise, and where Windows is, without which little starts there.
const KEPT: [&str; 2] = ["LLVM_PROFILE_FILE", "SystemRoot"];

/// A program a test starts, with a pipe for each of its streams and no
/// variable but those it is given, so that what a machine or a CI has set
/// changes nothing of the test. Two are kept all the same, where they are
/// set: what a run measured for coverage writes by, and where Windows is.
///
/// A crate that spawns no process keeps the ban on `std::process::Command`,
/// in its tests too: it is lifted here, where nothing but a test reaches it.
///
/// ```no_run
/// use lunarlight_testkit::Program;
///
/// let ran = Program::new("target/debug/greet")
///     .arguments(["--loud"])
///     .variable("NAME", "Ee")
///     .ran("")?;
/// assert_eq!(ran.status.code(), Some(0));
/// assert_eq!(ran.stdout, b"HELLO EE\n");
/// # Ok::<(), std::io::Error>(())
/// ```
#[derive(Clone)]
pub struct Program {
    path: OsString,
    arguments: Vec<OsString>,
    variables: Vec<(OsString, OsString)>,
}

/// Its path, how many arguments it has and the names of its variables: a
/// live test hands a token in a variable or an argument, and a failed
/// assertion prints what it shows.
impl fmt::Debug for Program {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&OsString> = self.variables.iter().map(|(name, _)| name).collect();
        f.debug_struct("Program")
            .field("path", &self.path)
            .field("arguments", &self.arguments.len())
            .field("variables", &names)
            .finish()
    }
}

impl Program {
    /// The program at `path`, which for a command of the test's own crate is
    /// what Cargo names `CARGO_BIN_EXE_<name>`.
    #[must_use]
    pub fn new(path: impl Into<OsString>) -> Self {
        Self {
            path: path.into(),
            arguments: Vec::new(),
            variables: Vec::new(),
        }
    }

    /// The program that `script`, of 4 KiB at the most, is once it is written to
    /// `file`, for its owner to run. Its first line names what reads it.
    ///
    /// A shell writes the file, so that this process never holds a handle on
    /// it. Tests run on threads, and one that starts a process while another
    /// writes a file hands that handle to its child, and until the child lets
    /// go of it Linux refuses to run the file ("Text file busy").
    ///
    /// # Errors
    ///
    /// Where the file cannot be written, with what the shell says of it, and on
    /// a host with no `/bin/sh`.
    pub fn written(file: &Path, script: &str) -> io::Result<Self> {
        let ran = Self::new("/bin/sh")
            .arguments(["-c", r#"cat > "$1" && chmod 700 "$1""#, "sh"])
            .arguments([file])
            .variable("PATH", "/usr/bin:/bin")
            .ran(script)?;
        if ran.status.success() {
            Ok(Self::new(file))
        } else {
            Err(io::Error::other(
                String::from_utf8_lossy(&ran.stderr).into_owned(),
            ))
        }
    }

    /// The same program, given `arguments` after those it has.
    #[must_use]
    pub fn arguments<A: Into<OsString>>(self, arguments: impl IntoIterator<Item = A>) -> Self {
        let given = arguments.into_iter().map(Into::into);
        Self {
            path: self.path,
            arguments: self.arguments.into_iter().chain(given).collect(),
            variables: self.variables,
        }
    }

    /// The same program, with the variable `name` set to `value`.
    #[must_use]
    pub fn variable(mut self, name: impl Into<OsString>, value: impl Into<OsString>) -> Self {
        self.variables.push((name.into(), value.into()));
        self
    }

    /// The program, started, for a test that speaks to it while it runs.
    ///
    /// # Errors
    ///
    /// Where it cannot be started.
    pub fn started(&self) -> io::Result<Child> {
        let kept = KEPT
            .into_iter()
            .filter_map(|name| Some((name, std::env::var_os(name)?)));
        Command::new(&self.path)
            .args(&self.arguments)
            .env_clear()
            .envs(kept)
            .envs(self.variables.iter().map(|(name, value)| (name, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
    }

    /// What the program came to, run to its end with `input` on its standard
    /// input, which it need not read.
    ///
    /// All of `input` is written before anything the program says is read, so
    /// it is no longer than a pipe holds: 4 KiB on every system.
    ///
    /// # Errors
    ///
    /// Where it cannot be started, written to or read.
    pub fn ran(&self, input: &str) -> io::Result<Output> {
        let mut child = self.started()?;
        // Taken, so that it is closed once it is written, and the program
        // reads its end.
        let stdin = child.stdin.take();
        let written = stdin.map_or(Ok(()), |mut stdin| stdin.write_all(input.as_bytes()));
        written.or_else(unread)?;
        child.wait_with_output()
    }
}

/// Passes over `error`, of writing a program its input, where the program
/// ended without having read it.
fn unread(error: io::Error) -> io::Result<()> {
    match error.kind() {
        io::ErrorKind::BrokenPipe => Ok(()),
        _ => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    /// Set where this test binary is run as the program of the tests below.
    const AS_ONE: &str = "LUNARLIGHT_TEST_PROGRAM";

    /// This binary, run as the program below and no other test.
    fn itself() -> Program {
        Program::new(std::env::current_exe().unwrap()).arguments([
            "--exact",
            "program::tests::says_what_it_was_given",
            "--nocapture",
        ])
    }

    /// The program: says what it heard, and whether it has a PATH.
    #[test]
    fn says_what_it_was_given() {
        let Some(given) = std::env::var_os(AS_ONE) else {
            return;
        };
        let mut heard = String::new();
        io::stdin().read_to_string(&mut heard).unwrap();
        let path = std::env::var_os("PATH").is_some();
        writeln!(io::stdout(), "heard {heard}, given {given:?}, path {path}").unwrap();
        writeln!(io::stderr(), "and said so").unwrap();
    }

    #[test]
    fn a_program_has_its_input_its_variables_and_nothing_of_the_test_s_own() {
        let ran = itself().variable(AS_ONE, "one").ran("hello").unwrap();
        assert_eq!(ran.status.code(), Some(0));
        let said = String::from_utf8(ran.stdout).unwrap();
        assert!(
            said.contains(r#"heard hello, given "one", path false"#),
            "{said}"
        );
        let errors = String::from_utf8(ran.stderr).unwrap();
        assert!(errors.contains("and said so"), "{errors}");
    }

    #[test]
    fn a_program_shows_the_names_of_its_variables_and_none_of_their_values() {
        let program = Program::new("greet")
            .arguments(["--token", "hunter2"])
            .variable("TOKEN", "hunter2");
        let shown = format!("{program:?}");
        assert_eq!(
            shown,
            r#"Program { path: "greet", arguments: 2, variables: ["TOKEN"] }"#
        );
    }

    #[test]
    fn a_program_that_fails_and_reads_nothing_is_told_by_its_code() {
        let refused = itself().arguments(["--no-such-option"]).ran("unread");
        let code = refused.unwrap().status.code();
        assert!(code.is_some_and(|code| code != 0), "{code:?}");
    }

    #[test]
    fn an_input_not_read_is_passed_over_and_one_not_written_is_an_error() {
        assert!(unread(io::ErrorKind::BrokenPipe.into()).is_ok());
        let full = unread(io::ErrorKind::StorageFull.into()).unwrap_err();
        assert_eq!(full.kind(), io::ErrorKind::StorageFull);
    }

    #[cfg(unix)]
    #[test]
    fn a_script_is_written_as_a_program_its_owner_may_run() {
        use std::os::unix::fs::PermissionsExt as _;

        let home = crate::Scratch::new("lunarlight-testkit-program").unwrap();
        let file = home.join("a program");
        let script = "#!/bin/sh\necho \"told $1\"\nexit 3\n";
        let ran = Program::written(&file, script)
            .unwrap()
            .arguments(["so"])
            .ran("")
            .unwrap();
        assert_eq!(ran.status.code(), Some(3));
        assert_eq!(ran.stdout, b"told so\n");
        assert_eq!(std::fs::read(&file).unwrap(), script.as_bytes());
        let mode = file.metadata().unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
        let nowhere = Program::written(&home.join("missing/program"), script).unwrap_err();
        assert!(nowhere.to_string().contains("missing/program"), "{nowhere}");
    }

    #[test]
    fn a_program_that_is_not_there_is_an_error() {
        let error = Program::new("/no/such/program").ran("").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::NotFound);
    }
}
