//! The tools a check starts, found on a PATH and run in the project's
//! directory, with that PATH, so a script a tier runs finds the same tools
//! the tier does.
//!
//! What a tool writes is read as it writes it and is not all kept: a
//! report shows the end of it, and a check reads what it answers on its
//! standard output, which is kept whole up to [`MOST_ANSWER`] bytes. A
//! test that writes without end holds no more than that in memory. What a
//! check's tool writes is told to the job's log as well, as it is written.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{RecvTimeoutError, SyncSender, channel};
use std::time::Duration;

use lunarlight_ci::Variables;

use crate::live::Live;
use crate::output::{TAIL_BYTES, Withholder};

/// The most bytes of a tool's standard output kept whole, for the check
/// that reads what it answers: git's list of the files of a project of
/// some hundred thousand of them. A tool that writes more answers nothing,
/// and the end of what it wrote is shown.
pub const MOST_ANSWER: usize = 16 << 20;

/// How many bytes are read from a stream at once: 64 KiB.
const CHUNK: usize = 65_536;

/// Where the checks find their tools, and the directory they run them in.
#[derive(Debug, Clone)]
pub struct Tools {
    variable: OsString,
    path: Vec<PathBuf>,
    directory: PathBuf,
    withholder: Withholder,
    log: Option<SyncSender<String>>,
    longest: Option<Duration>,
}

/// How a tool ended: whether it passed, and what it said.
///
/// What it said is kept as a report shows it, the end of it with every
/// credential withheld, and what it answered on its standard output whole,
/// for the check that reads it, where it was no longer than
/// [`MOST_ANSWER`] bytes.
///
/// Its `Debug` says how long each is and shows neither: the standard
/// output is kept as the tool wrote it, credentials and all.
#[derive(Clone, PartialEq, Eq)]
pub struct Ran {
    passed: bool,
    output: String,
    answer: Option<String>,
    ended_after: Option<Duration>,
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
            withholder: Withholder::new(&Variables::default()),
            log: None,
            longest: None,
        }
    }

    /// The same tools, whose output a report shows with the value of each
    /// of the job `variables` withheld whose name says it holds a
    /// credential, such as `API_TOKEN` or `DB_PASSWORD`, and that is eight
    /// characters or longer: a test that prints the job's own secret prints
    /// what no shape tells from a word.
    #[must_use]
    pub fn withholding(mut self, variables: &Variables) -> Self {
        self.withholder = Withholder::new(variables);
        self
    }

    /// The same tools, each of which tells `log` what it writes as it writes
    /// it: whole lines, with every credential withheld and no command of a
    /// CI's log among them. A tool waits where the log is slower than it.
    ///
    /// What [`Tools::run`] runs is not told: a check reads what it answers,
    /// such as git's list of a project's files.
    #[must_use]
    pub fn telling(mut self, log: SyncSender<String>) -> Self {
        self.log = Some(log);
        self
    }

    /// The same tools, each ended where it has not ended by itself after
    /// `longest`, with every process it started that is still in its group.
    /// Without this a tool that hangs is waited for for ever.
    #[must_use]
    pub const fn ending_after(mut self, longest: Duration) -> Self {
        self.longest = Some(longest);
        self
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
    pub fn directory(&self) -> &Path {
        &self.directory
    }

    /// What `first` and then `then` hold, as a report shows what a tool
    /// wrote: the end of it, with every credential withheld, the job's
    /// own among them.
    pub(crate) fn shown(&self, first: &str, then: &str) -> String {
        self.withholder.shown(first, then)
    }

    /// `program` run with `arguments`, or nothing where no directory of the
    /// PATH holds it. Its output is what it wrote to its standard output and
    /// then to its standard error. One that cannot be started fails, and its
    /// output says why.
    #[must_use]
    pub fn run<S: AsRef<OsStr>>(&self, program: &str, arguments: &[S]) -> Option<Ran> {
        self.started(program, arguments, &[], None)
    }

    /// [`Tools::run`], with each of `variables` set in the tool's
    /// environment beside the PATH it was found on, and what it writes told
    /// to the log as [`Tools::telling`] says.
    ///
    /// Both of its streams are read as it writes them, at once, so that a
    /// tool that fills one while the other is read does not wait for ever.
    /// Of each only the end is kept, and the start of the standard output
    /// up to [`MOST_ANSWER`] bytes.
    #[must_use]
    pub fn run_with<S: AsRef<OsStr>>(
        &self,
        program: &str,
        arguments: &[S],
        variables: &[(&str, &OsStr)],
    ) -> Option<Ran> {
        self.started(program, arguments, variables, self.log.as_ref())
    }

    /// How `program` ended, or nothing where no directory of the PATH holds
    /// it, with what it writes told to `log`.
    fn started<S: AsRef<OsStr>>(
        &self,
        program: &str,
        arguments: &[S],
        variables: &[(&str, &OsStr)],
        log: Option<&SyncSender<String>>,
    ) -> Option<Ran> {
        let file = self.find(program)?;
        Some(
            self.ran(&file, arguments, variables, log)
                .unwrap_or_else(|error| self.unrun(&file, &error)),
        )
    }

    /// How `file` ended, run with `arguments` and `variables`, or why it
    /// could not be started, read to its end or waited for.
    fn ran<S: AsRef<OsStr>>(
        &self,
        file: &Path,
        arguments: &[S],
        variables: &[(&str, &OsStr)],
        log: Option<&SyncSender<String>>,
    ) -> std::io::Result<Ran> {
        let mut command = Command::new(file);
        command
            .args(arguments)
            .current_dir(&self.directory)
            .env("PATH", &self.variable)
            .envs(variables.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Only a tool that is ended leads a group, so that one a person
        // started ends with the rest where they stop the command.
        if self.longest.is_some() {
            leading(&mut command);
        }
        let mut child = command.spawn()?;
        let group = child.id();
        let live = || Some(Live::new(self.withholder.stream()?, log?.clone()));
        let (told, told_beside) = (live(), live());
        let (running, ended) = channel::<()>();
        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        let (out, err, status, late) = std::thread::scope(|scope| {
            let watch = self.longest.map(|longest| {
                scope.spawn(move || {
                    let late = ended.recv_timeout(longest) == Err(RecvTimeoutError::Timeout);
                    if late {
                        end(group);
                    }
                    late
                })
            });
            let err = scope.spawn(move || Stream::read(stderr, 0, told_beside));
            let out = Stream::read(stdout, MOST_ANSWER, told);
            let stopped = std::io::Error::other("the reader of its standard error stopped");
            let err = err.join().unwrap_or(Err(stopped));
            // Its streams are closed once read, so a tool still writing to
            // one ends, and is waited for.
            let status = child.wait();
            drop(running);
            let late = watch.is_some_and(|watch| watch.join().unwrap_or_default());
            (out, err, status, late)
        });
        let (out, err, status) = (out?, err?, status?);
        let ended_after = self.longest.filter(|_| late);
        let said = String::from_utf8_lossy(err.tail());
        let said = match ended_after {
            None => said.into_owned(),
            Some(longest) => format!(
                "{said}\nit had not ended after {} s, and was ended",
                longest.as_secs()
            ),
        };
        Ok(Ran {
            passed: status.success() && !late,
            output: self.shown(&String::from_utf8_lossy(out.tail()), &said),
            answer: out
                .whole()
                .map(|whole| String::from_utf8_lossy(whole).into_owned()),
            ended_after,
        })
    }

    /// A run of `file` that could not be made, for `error`.
    fn unrun(&self, file: &Path, error: &std::io::Error) -> Ran {
        Ran {
            passed: false,
            output: self.shown(&format!("{} could not be run: {error}", file.display()), ""),
            answer: None,
            ended_after: None,
        }
    }
}

/// `command` made the leader of a group of processes, which those it starts
/// are in, so that all of them can be ended together.
#[cfg(unix)]
fn leading(command: &mut Command) {
    std::os::unix::process::CommandExt::process_group(command, 0);
}

/// Elsewhere there is no such group.
#[cfg(not(unix))]
const fn leading(_: &mut Command) {}

/// Ends every process of `group`. A test a shell started holds the shell's
/// streams open, so ending the shell alone would leave them read for ever.
/// The shell is asked to, as the standard library ends no group; where it
/// cannot be, the tool is waited for.
fn end(group: u32) {
    let _ = Command::new("/bin/sh")
        .args(["-c", r#"kill -KILL "-$1""#, "sh", &group.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
}

/// What is kept of one stream of a tool: its start, while it is no longer
/// than it is kept whole, and its last [`TAIL_BYTES`].
struct Stream {
    first: Vec<u8>,
    last: Vec<u8>,
    read: usize,
    whole: usize,
}

impl Stream {
    /// `from` read to its end, kept whole where it is `whole` bytes or
    /// fewer, and told to `live` as it comes; nothing where there is no
    /// stream.
    fn read(
        from: Option<impl Read>,
        whole: usize,
        mut live: Option<Live>,
    ) -> std::io::Result<Self> {
        let mut stream = Self {
            first: Vec::new(),
            last: Vec::new(),
            read: 0,
            whole,
        };
        let Some(mut from) = from else {
            return Ok(stream);
        };
        let mut chunk = vec![0; CHUNK];
        loop {
            match from.read(&mut chunk) {
                Ok(0) => {
                    if let Some(live) = live {
                        live.ended();
                    }
                    return Ok(stream);
                }
                Ok(count) => {
                    let read = chunk.get(..count).unwrap_or_default();
                    stream.keep(read);
                    if let Some(live) = &mut live {
                        live.wrote(read);
                    }
                }
                Err(error) if error.kind() == ErrorKind::Interrupted => {}
                Err(error) => return Err(error),
            }
        }
    }

    /// `bytes`, the next the stream holds, kept: in its start while it is
    /// still whole, which is let go of once it no longer is, and at its
    /// end, of which no more than twice [`TAIL_BYTES`] is ever held.
    fn keep(&mut self, bytes: &[u8]) {
        self.read = self.read.saturating_add(bytes.len());
        if self.read <= self.whole {
            self.first.extend_from_slice(bytes);
        } else {
            self.first = Vec::new();
        }
        self.last.extend_from_slice(bytes);
        if self.last.len() > TAIL_BYTES.saturating_mul(2) {
            let over = self.last.len().saturating_sub(TAIL_BYTES);
            self.last.drain(..over);
        }
    }

    /// The whole stream, where it is no longer than it is kept whole.
    fn whole(&self) -> Option<&[u8]> {
        (self.read <= self.whole).then_some(self.first.as_slice())
    }

    /// Its last [`TAIL_BYTES`] bytes, or all of it where it is shorter.
    fn tail(&self) -> &[u8] {
        let start = self.last.len().saturating_sub(TAIL_BYTES);
        self.last.get(start..).unwrap_or_default()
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
            .field("answer_bytes", &self.answer.as_ref().map(String::len))
            .field("ended_after", &self.ended_after)
            .finish()
    }
}

impl Ran {
    /// Whether the tool exited with success.
    #[must_use]
    pub const fn passed(&self) -> bool {
        self.passed
    }

    /// How long the tool ran before it was ended, where
    /// [`Tools::ending_after`] ended it.
    #[must_use]
    pub const fn ended_after(&self) -> Option<Duration> {
        self.ended_after
    }

    /// What the tool wrote, its standard output and then its standard
    /// error, as a report shows it: at most the last
    /// [`MOST_OUTPUT`](crate::MOST_OUTPUT) characters, every credential
    /// withheld, trimmed.
    #[must_use]
    pub fn output(&self) -> &str {
        &self.output
    }

    /// What the tool answered on its standard output alone, without the
    /// warnings it writes beside it, where it passed and wrote no more
    /// than [`MOST_ANSWER`] bytes there; nothing where it failed or wrote
    /// more.
    #[must_use]
    pub fn answer(&self) -> Option<&str> {
        self.answer.as_deref().filter(|_| self.passed)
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
            answer: Some(format!("GITHUB_TOKEN={token}\n")),
            ended_after: None,
        };
        assert_eq!(
            format!("{ran:?}"),
            "Ran { passed: false, output_bytes: 30, answer_bytes: Some(32), ended_after: None }"
        );
        assert!(!format!("{ran:#?}").contains(token));
    }

    #[test]
    fn a_failed_run_answers_nothing() {
        let ran = |passed| Ran {
            passed,
            output: String::new(),
            answer: Some("listed".to_owned()),
            ended_after: None,
        };
        assert_eq!(ran(true).answer(), Some("listed"));
        assert_eq!(ran(false).answer(), None);
    }

    /// A reader that hands out `bytes` a thousand at a time, and is
    /// interrupted once before each.
    struct Slow {
        bytes: Vec<u8>,
        interrupted: bool,
    }

    impl Read for Slow {
        fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
            self.interrupted = !self.interrupted;
            if self.interrupted {
                return Err(ErrorKind::Interrupted.into());
            }
            let count = self.bytes.len().min(into.len()).min(1000);
            into[..count].copy_from_slice(&self.bytes[..count]);
            self.bytes.drain(..count);
            Ok(count)
        }
    }

    fn slow(bytes: &[u8]) -> Slow {
        Slow {
            bytes: bytes.to_vec(),
            interrupted: false,
        }
    }

    /// `count` bytes, each other than the one before it.
    fn bytes(count: usize) -> Vec<u8> {
        (0..count)
            .map(|at| u8::try_from(at % 251).unwrap())
            .collect()
    }

    #[test]
    fn a_stream_as_long_as_is_kept_whole_is_kept_whole_and_one_byte_more_is_not() {
        let text = bytes(5000);
        let kept = Stream::read(Some(slow(&text)), 5000, None).unwrap();
        assert_eq!(kept.whole(), Some(text.as_slice()));
        assert_eq!(kept.tail(), text.as_slice());
        let kept = Stream::read(Some(slow(&text)), 4999, None).unwrap();
        assert_eq!(kept.whole(), None);
        assert!(kept.first.is_empty(), "what is not whole is let go of");
        assert_eq!(kept.tail(), text.as_slice());
        let none = Stream::read(None::<Slow>, 10, None).unwrap();
        assert_eq!((none.whole(), none.tail()), (Some(&[][..]), &[][..]));
    }

    #[test]
    fn of_a_long_stream_the_last_bytes_alone_are_kept() {
        let text = bytes(TAIL_BYTES * 5 + 7);
        let kept = Stream::read(Some(slow(&text)), 0, None).unwrap();
        assert_eq!(kept.read, text.len());
        assert_eq!(kept.whole(), None);
        assert_eq!(kept.tail(), &text[text.len() - TAIL_BYTES..]);
        assert!(kept.last.len() <= TAIL_BYTES * 2);
        assert_eq!(kept.first.len(), 0);
        // One no longer than is held is never cut.
        let text = bytes(TAIL_BYTES * 2);
        let kept = Stream::read(Some(slow(&text)), 0, None).unwrap();
        assert_eq!(kept.last, text);
    }

    /// A reader that fails.
    struct Broken;

    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("the pipe broke"))
        }
    }

    #[test]
    fn a_stream_that_cannot_be_read_says_why() {
        let error = Stream::read(Some(Broken), 10, None).err().unwrap();
        assert_eq!(error.to_string(), "the pipe broke");
    }
}
