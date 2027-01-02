//! A manager's own program, run.

use std::future::Future;
use std::io::{Read, Write};
use std::pin::Pin;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::Duration;

use lunarlight_daemon::{Commands, CommandsError, Program, Ran};

/// How long a program is waited for. systemd gives one that it stops a
/// minute and a half, and answers once it did.
const WAITS: Duration = Duration::from_mins(2);

/// How long is waited between two looks at whether it ended.
const LOOKS: Duration = Duration::from_millis(10);

/// How long what it wrote is waited for once it ended: a program of its own
/// may hold the output open for longer.
const REST: Duration = Duration::from_secs(1);

/// Windows, as its kernel names it.
const WINDOWS: &str = r"\\?\GLOBALROOT\SystemRoot";

/// What a path is written after where it is said with no abbreviation.
const VERBATIM: &str = r"\\?\";

/// The variables Windows' shell is handed as they are. None of them says
/// where a program or a library is: others do, and would have it load one.
const KEPT: [&str; 4] = ["TEMP", "TMP", "USERPROFILE", "LOCALAPPDATA"];

/// The most bytes that are read of its output, and of its errors.
const MOST_OUTPUT_BYTES: u64 = 1 << 20;

/// The [`Commands`] port over the programs of this machine.
///
/// `launchctl` and the programs of Windows are named by where the system keeps
/// them, so that no other program of the name is run in their place. Where
/// Windows is, its kernel says: the variables that say it too are a person's
/// to set, and this may run with the rights of an administrator. For the same
/// reason Windows' shell is handed nothing of the environment but where the
/// person's own files are. `systemctl` is where the system's own `PATH` finds it,
/// which is not one place on every Linux.
///
/// A program is run, and waited for, on a thread of its own, started when the
/// future [`run`](Commands::run) answers is first polled: a future made and
/// dropped runs nothing, and no thread of the caller's runtime sleeps while
/// the manager works. A future dropped after that leaves its program to end,
/// or be ended at its bound, on that thread.
#[derive(Debug, Clone, Copy)]
pub struct StdCommands {
    waits: Duration,
}

impl StdCommands {
    /// Programs waited for for two minutes.
    #[must_use]
    pub const fn new() -> Self {
        Self { waits: WAITS }
    }

    /// The same, with each ended once it ran for `waits`.
    #[must_use]
    pub const fn waiting(self, waits: Duration) -> Self {
        Self { waits }
    }
}

impl Default for StdCommands {
    fn default() -> Self {
        Self::new()
    }
}

impl Commands for StdCommands {
    fn run(
        &self,
        program: Program,
        arguments: Vec<String>,
        input: Vec<u8>,
    ) -> impl Future<Output = Result<Ran, CommandsError>> + Send {
        let waits = self.waits;
        let work = move || {
            command(program, WINDOWS)
                .map_err(Unrun::System)
                .and_then(|mut command| ran(command.args(arguments), input, waits))
        };
        Answering {
            program,
            running: Running::Unstarted(work),
        }
    }
}

/// What [`StdCommands::run`] answers: the program's run, told as the port's.
struct Answering<W> {
    program: Program,
    running: Running<W>,
}

impl<W: FnOnce() -> Result<Ran, Unrun> + Send + Unpin + 'static> Future for Answering<W> {
    type Output = Result<Ran, CommandsError>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let program = this.program;
        Pin::new(&mut this.running)
            .poll(context)
            .map(|ran| ran.map_err(|why| why.of(program)))
    }
}

/// Work that blocks, done on a thread of its own that is started when the
/// future is first polled, and that wakes it when the work is done.
enum Running<W> {
    /// Not yet polled: nothing has run.
    Unstarted(W),
    /// Its thread works, and leaves the answer and wakes the future in
    /// what both hold.
    Started(Arc<Mutex<Told>>),
    /// It answered.
    Done,
}

/// What a running work's thread and its future share.
struct Told {
    answer: Option<Result<Ran, Unrun>>,
    waker: Option<Waker>,
}

/// `told`, held: an answer or a waker is put in whole or not at all, so one
/// that a panicking thread held still holds what is whole.
fn held(told: &Mutex<Told>) -> std::sync::MutexGuard<'_, Told> {
    told.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<W: FnOnce() -> Result<Ran, Unrun> + Send + Unpin + 'static> Future for Running<W> {
    type Output = Result<Ran, Unrun>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        match std::mem::replace(this, Self::Done) {
            Self::Unstarted(work) => {
                let told = Arc::new(Mutex::new(Told {
                    answer: None,
                    waker: Some(context.waker().clone()),
                }));
                let telling = Arc::clone(&told);
                let working = move || {
                    let answer = work();
                    let waker = {
                        let mut held = held(&telling);
                        held.answer = Some(answer);
                        held.waker.take()
                    };
                    if let Some(waker) = waker {
                        waker.wake();
                    }
                };
                thread::Builder::new()
                    .spawn(working)
                    .map_err(Unrun::System)?;
                *this = Self::Started(told);
                Poll::Pending
            }
            Self::Started(told) => {
                let answer = {
                    let mut held = held(&told);
                    let answer = held.answer.take();
                    if answer.is_none() {
                        held.waker = Some(context.waker().clone());
                    }
                    answer
                };
                answer.map_or_else(
                    || {
                        *this = Self::Started(told);
                        Poll::Pending
                    },
                    Poll::Ready,
                )
            }
            // A future that answered is not polled again; one that is waits.
            Self::Done => Poll::Pending,
        }
    }
}

/// `program`, to be run, on a Windows whose kernel names it `named`.
fn command(program: Program, named: &str) -> std::io::Result<Command> {
    let windows = match program {
        Program::Systemctl | Program::Launchctl => String::new(),
        Program::Schtasks | Program::Powershell => windows(named)?,
    };
    let mut command = Command::new(path(program, &windows));
    if program == Program::Powershell {
        command.env_clear().env("SystemRoot", &windows);
        command.envs(
            KEPT.iter()
                .filter_map(|name| Some((name, std::env::var_os(name)?))),
        );
    }
    Ok(command)
}

/// Where the directory is that the system calls `named`, as a program that
/// takes no verbatim path reads it.
fn windows(named: &str) -> std::io::Result<String> {
    let path = std::fs::canonicalize(named)?;
    let text = path.to_string_lossy();
    Ok(text.strip_prefix(VERBATIM).unwrap_or(&text).to_owned())
}

/// Where `program` is, on a Windows that is at `windows`.
fn path(program: Program, windows: &str) -> String {
    match program {
        Program::Systemctl => "systemctl".to_owned(),
        Program::Launchctl => "/bin/launchctl".to_owned(),
        Program::Schtasks => format!(r"{windows}\System32\schtasks.exe"),
        Program::Powershell => {
            format!(r"{windows}\System32\WindowsPowerShell\v1.0\powershell.exe")
        }
    }
}

/// Why a program was not run to its end.
#[derive(Debug)]
enum Unrun {
    System(std::io::Error),
    Late,
    Long,
}

impl Unrun {
    /// It, as why `program` was not run.
    fn of(self, program: Program) -> CommandsError {
        match self {
            Self::System(error) => CommandsError::new(program, error),
            Self::Late => CommandsError::late(program),
            Self::Long => CommandsError::long(program),
        }
    }
}

/// How `command` went, with `input` to read, run for `waits` at most.
fn ran(command: &mut Command, input: Vec<u8>, waits: Duration) -> Result<Ran, Unrun> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(Unrun::System)?;
    if let Some(pipe) = child.stdin.take() {
        writing(pipe, input);
    }
    // Each is read beside the wait: a pipe nobody reads fills, and the
    // program would wait for it to be read.
    let output = child.stdout.take().map(reading);
    let errors = child.stderr.take().map(reading);
    let status = ended(&mut child, waits)?;
    Ok(Ran {
        status: status.code(),
        output: written(output)?,
        errors: written(errors)?,
    })
}

/// The status `child` ends with, which is ended once `waits` is over.
fn ended(child: &mut Child, waits: Duration) -> Result<ExitStatus, Unrun> {
    let looks = waits
        .as_millis()
        .checked_div(LOOKS.as_millis())
        .unwrap_or_default();
    for _ in 0..=looks {
        if let Some(status) = child.try_wait().map_err(Unrun::System)? {
            return Ok(status);
        }
        thread::sleep(LOOKS);
    }
    // One that ended by itself since is as good as ended.
    child.kill().ok();
    child.wait().map_err(Unrun::System)?;
    Err(Unrun::Late)
}

/// Writes `input` to `pipe` on a thread of its own and closes it: a program
/// that reads none of it would hold the wait up.
fn writing(mut pipe: impl Write + Send + 'static, input: Vec<u8>) {
    // One that ended before it read it all has said why by its status. Where
    // no thread is made the pipe is closed, and the program reads nothing.
    let write = move || pipe.write_all(&input).ok();
    drop(thread::Builder::new().spawn(write));
}

/// What `pipe` holds, read on a thread of its own, one byte past the bound
/// at most.
fn reading(pipe: impl Read + Send + 'static) -> Receiver<Vec<u8>> {
    let (tell, told) = channel();
    let read = move || {
        let mut held = Vec::new();
        let read = pipe
            .take(MOST_OUTPUT_BYTES.saturating_add(1))
            .read_to_end(&mut held);
        // Nobody listens any more where the program was given up on.
        read.ok().and_then(|_| tell.send(held).ok())
    };
    // Where no thread is made its end of the channel is gone, which reads as
    // an output that never came.
    drop(thread::Builder::new().spawn(read));
    told
}

/// What was read of an output, within the bound.
fn written(told: Option<Receiver<Vec<u8>>>) -> Result<Vec<u8>, Unrun> {
    let held = told
        .and_then(|told| told.recv_timeout(REST).ok())
        .ok_or(Unrun::Late)?;
    if u64::try_from(held.len()).is_ok_and(|length| length <= MOST_OUTPUT_BYTES) {
        Ok(held)
    } else {
        Err(Unrun::Long)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Instant;

    use lunarlight_testkit::{Counted, poll_with, waited};

    use super::*;

    /// Waits until `waker` was woken `times`, for a few seconds at most.
    fn woken(counted: &Counted, times: usize) -> bool {
        let began = Instant::now();
        while counted.woken() < times && began.elapsed() < Duration::from_secs(5) {
            thread::sleep(LOOKS);
        }
        counted.woken() == times
    }

    #[test]
    fn nothing_runs_before_the_future_is_polled() {
        let ran = Arc::new(AtomicBool::new(false));
        let work = || {
            let running = Arc::clone(&ran);
            Running::Unstarted(move || {
                running.store(true, Ordering::SeqCst);
                Err::<Ran, _>(Unrun::Late)
            })
        };
        drop(work());
        thread::sleep(LOOKS);
        assert!(!ran.load(Ordering::SeqCst));
        // The same work, polled once, runs.
        let (counted, waker) = Counted::waker();
        let mut polled = work();
        assert!(poll_with(Pin::new(&mut polled), &waker).is_pending());
        assert!(woken(&counted, 1), "the work did not end");
        assert!(ran.load(Ordering::SeqCst));
        drop(StdCommands::new().run(Program::Launchctl, Vec::new(), Vec::new()));
    }

    #[test]
    fn the_work_is_done_on_its_own_thread_which_wakes_the_last_waker() {
        let (release, released) = channel::<()>();
        let caller = thread::current().id();
        let mut running = Running::Unstarted(move || {
            released.recv().ok();
            let elsewhere = thread::current().id() != caller;
            elsewhere.then(Ran::default).ok_or(Unrun::Long)
        });
        let (first, first_waker) = Counted::waker();
        let (last, last_waker) = Counted::waker();
        let mut running = Pin::new(&mut running);
        assert!(poll_with(running.as_mut(), &first_waker).is_pending());
        assert!(poll_with(running.as_mut(), &last_waker).is_pending());
        release.send(()).unwrap();
        assert!(woken(&last, 1), "the last waker was not woken");
        assert_eq!(first.woken(), 0, "a waker given before was woken");
        let answer = poll_with(running.as_mut(), &last_waker);
        assert!(matches!(answer, Poll::Ready(Ok(_))), "{answer:?}");
        assert!(
            poll_with(running, &last_waker).is_pending(),
            "it answers once"
        );
    }

    #[test]
    fn work_that_ends_before_the_second_poll_is_answered_by_it() {
        let mut running = Running::Unstarted(|| Err(Unrun::Long));
        let (counted, waker) = Counted::waker();
        let mut running = Pin::new(&mut running);
        assert!(poll_with(running.as_mut(), &waker).is_pending());
        assert!(woken(&counted, 1), "the first waker was not woken");
        let answer = poll_with(running, &waker);
        assert!(
            matches!(answer, Poll::Ready(Err(Unrun::Long))),
            "{answer:?}"
        );
    }

    #[test]
    fn each_program_is_where_the_system_keeps_it() {
        assert_eq!(path(Program::Systemctl, ""), "systemctl");
        assert_eq!(path(Program::Launchctl, ""), "/bin/launchctl");
        assert_eq!(
            path(Program::Schtasks, r"D:\Win"),
            r"D:\Win\System32\schtasks.exe"
        );
        assert_eq!(
            path(Program::Powershell, r"D:\Win"),
            r"D:\Win\System32\WindowsPowerShell\v1.0\powershell.exe"
        );
    }

    #[test]
    fn windows_shell_is_handed_no_variable_that_says_where_a_library_is() {
        // Any directory that is there stands for Windows.
        let here = std::env::current_dir().unwrap();
        let named = here.to_str().unwrap();
        let shell = command(Program::Powershell, named).unwrap();
        let mut handed: Vec<_> = shell.get_envs().map(|(name, _)| name.to_owned()).collect();
        handed.retain(|name| !KEPT.iter().any(|kept| name == kept));
        assert_eq!(handed, ["SystemRoot"]);
        let path = shell.get_program().to_str().unwrap();
        assert!(path.starts_with(&windows(named).unwrap()), "{path}");
        assert!(!path.starts_with(VERBATIM), "{path}");
        // The others are handed all of it.
        let other = command(Program::Schtasks, named).unwrap();
        assert_eq!(other.get_envs().count(), 0);
        assert!(command(Program::Schtasks, "no-such-windows").is_err());
        // One of another system asks for no Windows.
        let other = command(Program::Systemctl, "no-such-windows").unwrap();
        assert_eq!(other.get_program(), "systemctl");
    }

    #[cfg(windows)]
    #[test]
    fn the_kernel_says_where_windows_is() {
        let said = windows(WINDOWS).unwrap();
        let set = std::env::var("SystemRoot").unwrap();
        assert!(said.eq_ignore_ascii_case(&set), "{said}");
    }

    /// More than a pipe holds, and a variable of this process's beside it,
    /// which the shell is not handed.
    #[cfg(windows)]
    #[test]
    fn windows_shell_reads_what_it_is_handed() {
        let script = "[Console]::Out.Write([Console]::In.ReadToEnd() + $env:Path)";
        let arguments = [
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ];
        let programs = StdCommands::new();
        let ran = programs.run(
            Program::Powershell,
            arguments.map(str::to_owned).to_vec(),
            "<a>&#233;</a>".repeat(10_000).into_bytes(),
        );
        let ran = waited(ran).unwrap();
        let said = String::from_utf8_lossy(&ran.errors).into_owned();
        assert_eq!(ran.status, Some(0), "{said}");
        let output = String::from_utf8(ran.output).unwrap();
        assert!(output.starts_with(&"<a>&#233;</a>".repeat(10_000)));
        assert!(!output.contains(".cargo"), "the person's own `Path`");
    }

    #[test]
    fn a_program_that_is_not_there_is_refused() {
        let none = ran(
            &mut Command::new("lunarlight-no-such-manager"),
            Vec::new(),
            WAITS,
        );
        assert!(matches!(none, Err(Unrun::System(_))), "{none:?}");
        // One of the three is missing on every machine.
        let missing = [Program::Schtasks, Program::Launchctl][usize::from(cfg!(windows))];
        let refused = waited(StdCommands::default().run(missing, Vec::new(), Vec::new()));
        assert_eq!(refused.unwrap_err().program(), missing.name());
    }

    #[test]
    fn each_reason_is_said() {
        let system = Unrun::System(std::io::Error::other("denied"));
        for (unrun, said) in [
            (Unrun::Late, "it did not end in time"),
            (Unrun::Long, "it wrote more than is read"),
            (system, "denied"),
        ] {
            let error = unrun.of(Program::Systemctl).to_string();
            assert_eq!(error, format!("`systemctl` was not run: {said}"));
        }
    }

    /// Programs of the tests' own: the shell of a Unix machine.
    #[cfg(unix)]
    mod run {
        use super::*;

        fn shell(script: &str, waits: Duration) -> Result<Ran, Unrun> {
            handed(script, Vec::new(), waits)
        }

        fn handed(script: &str, input: Vec<u8>, waits: Duration) -> Result<Ran, Unrun> {
            let arguments = ["-c", script, "sh", "two words", "$HOME"];
            ran(Command::new("/bin/sh").args(arguments), input, waits)
        }

        #[test]
        fn it_reads_what_it_is_handed_to_the_end_and_may_leave_it() {
            // More than a pipe holds, so it is written beside the wait.
            let long = vec![b'x'; 1 << 19];
            assert_eq!(handed("cat", long.clone(), WAITS).unwrap().output, long);
            assert_eq!(handed("exit 3", long, WAITS).unwrap().status, Some(3));
        }

        #[test]
        fn what_it_wrote_and_its_status_are_answered() {
            let ran = shell("printf '%s|' \"$@\"; printf no >&2; exit 5", WAITS).unwrap();
            assert_eq!(ran.status, Some(5));
            assert_eq!(ran.output, b"two words|$HOME|");
            assert_eq!(ran.errors, b"no");
        }

        #[test]
        fn it_has_nothing_to_read_and_its_signal_is_no_status() {
            assert_eq!(shell("cat", WAITS).unwrap().status, Some(0));
            assert_eq!(shell("kill -9 $$", WAITS).unwrap().status, None);
        }

        #[test]
        fn one_that_takes_too_long_is_ended() {
            // One waited for to its end would have exited, and been run.
            let late = shell("exec sleep 60", Duration::from_millis(50));
            assert!(matches!(late, Err(Unrun::Late)), "{late:?}");
            assert_eq!(
                StdCommands::new().waiting(LOOKS).waits,
                LOOKS,
                "the caller's own bound"
            );
        }

        #[test]
        fn one_that_writes_without_end_is_refused_and_one_at_the_bound_is_not() {
            let writes = |bytes: u64| shell(&format!("head -c {bytes} /dev/zero"), WAITS);
            let most = usize::try_from(MOST_OUTPUT_BYTES).unwrap();
            assert_eq!(writes(MOST_OUTPUT_BYTES).unwrap().output.len(), most);
            let long = writes(MOST_OUTPUT_BYTES + 1);
            assert!(matches!(long, Err(Unrun::Long)), "{long:?}");
        }
    }
}
