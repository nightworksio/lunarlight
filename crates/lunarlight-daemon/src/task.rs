//! Windows' Task Scheduler: a task written, and what `schtasks` says read.

use std::fmt::Write as _;

use lunarlight_crypto::Digest;
use lunarlight_csv::{Delimiter, Reading};

use crate::daemon::{Daemon, Name, Restart, Scope, text};
use crate::error::Error;
use crate::ours;
use crate::state::State;

/// The last result of a task that runs, whatever language Windows speaks.
const RUNNING: i64 = 0x0004_1301;

/// The last result of a task that never ran.
const NEVER_RAN: i64 = 0x0004_1303;

/// Where a row of `schtasks /Query /FO CSV /V` holds the last result.
const LAST_RESULT: usize = 6;

/// How often a task that failed is started again. The scheduler counts them
/// and has no way to say without end; this is its most.
const RESTARTS: u32 = 255;

/// Local System, by the identifier it has in every language.
const SYSTEM: &str = "S-1-5-18";

/// The accounts with few rights that need no password: Local Service and
/// Network Service.
const SERVICES: [&str; 2] = ["S-1-5-19", "S-1-5-20"];

/// Who a task is run for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum For<'p> {
    /// One person, `DOMAIN\name` or `MACHINE\name`, from when they sign in.
    Person(&'p str),
    /// The machine, from when it starts.
    Machine,
}

/// The task that has Task Scheduler keep `daemon` running, marked as
/// `owner`'s: the XML the scheduler takes, and `schtasks /Create /XML` of a
/// file in UTF-16.
///
/// Each argument is quoted as a Windows program reads its command line. The
/// scheduler reads `%NAME%` and `$(name)` in it as its own and has no way to
/// write either as it is, so a value that holds one is refused.
///
/// # Errors
///
/// [`Error::Relative`] for a path that is not absolute,
/// [`Error::Unwritable`] for a value a task has no spelling for, and
/// [`Error::Unsaid`] for what a task cannot do: a variable, an output,
/// [`Restart::Always`], a time to stop in, and an account other than the two
/// service accounts.
pub fn task(daemon: &Daemon, owner: &Name, whom: For<'_>) -> Result<String, Error> {
    for (what, asked) in [
        ("variable", !daemon.variables.is_empty()),
        ("output", daemon.output.is_some()),
        (
            "restart",
            daemon.every.is_none() && daemon.restart == Restart::Always,
        ),
        ("stop", daemon.stop.is_some()),
    ] {
        if asked {
            return Err(Error::Unsaid { what });
        }
    }
    let bare = written(daemon, whom, "")?;
    let mark = format!("{}{}", mark(owner), Digest::of(&bare).hex());
    written(daemon, whom, &mark)
}

/// What a task's name stands for in [`REGISTERS`].
const NAME: &str = "NAME";

/// What the flags stand for in [`REGISTERS`], and how the task signs in.
const FLAGS: &str = "FLAGS";
const SIGNS_IN: &str = "SIGNS_IN";

/// What Windows' shell is told, to hand the scheduler the task it reads.
///
/// It names the scheduler by its class and uses no command of a module: the
/// shell looks for those in a directory of the person's own too, where
/// another program of theirs may put one, and this may run with the rights
/// of an administrator.
const REGISTERS: &str = "$ErrorActionPreference = 'Stop'; try { \
    $task = [Console]::In.ReadToEnd(); \
    $class = [Type]::GetTypeFromCLSID('0f87369f-a4e5-4cfc-bd3e-73e6154572dd'); \
    $scheduler = [Activator]::CreateInstance($class); \
    $scheduler.Connect(); \
    [void]$scheduler.GetFolder('\\').RegisterTask('NAME', $task, FLAGS, $null, $null, SIGNS_IN) \
    } catch { [Console]::Error.Write($_.Exception.Message); exit 1 }";

/// What Windows' shell is run with to register the task `name` that it is
/// handed on its input, `over` one that is there or only where none is: so
/// one somebody made since it was looked for is safe.
pub(crate) fn registers(name: &Name, scope: Scope, over: bool) -> [String; 5] {
    // `TASK_CREATE_OR_UPDATE`, or `TASK_CREATE`.
    let flags = if over { "6" } else { "2" };
    // `TASK_LOGON_INTERACTIVE_TOKEN`, or `TASK_LOGON_SERVICE_ACCOUNT`. Who
    // it is, the task says.
    let signs_in = match scope {
        Scope::User => "3",
        Scope::Machine => "5",
    };
    let script = REGISTERS
        .replace(SIGNS_IN, signs_in)
        .replace(FLAGS, flags)
        .replace(NAME, name.as_str());
    let told = ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"];
    let [logo, profile, asks, command] = told.map(str::to_owned);
    [logo, profile, asks, command, script]
}

/// `task` in ASCII, each other character by its number, as XML reads it: the
/// shell reads its input in whichever encoding the machine is set to, and
/// ASCII is the same in each.
pub(crate) fn ascii(task: &str) -> String {
    let mut written = String::with_capacity(task.len());
    for character in task.chars() {
        if character.is_ascii() {
            written.push(character);
        } else {
            let _ = write!(written, "&#{};", u32::from(character));
        }
    }
    written
}

/// The start of the mark of `owner`'s tasks, before their digest.
fn mark(owner: &Name) -> String {
    format!("Written by {owner}; sha256 ")
}

/// The digest `task` is marked with, where it is `owner`'s: what the
/// scheduler gives back of a task that was made. It writes the task anew, so
/// nothing but the mark is read of it, and whether somebody changed it since
/// is not known.
///
/// It is read as bytes, as `schtasks` writes the text in one encoding and
/// says another in it. The mark is ASCII in each.
#[must_use]
pub fn owned(task: &[u8], owner: &Name) -> Option<String> {
    let ascii: Vec<u8> = task.iter().copied().filter(|byte| *byte != 0).collect();
    let text = String::from_utf8_lossy(&ascii);
    let (_, source) = text.split_once("<Source>")?;
    let (source, _) = source.split_once("</Source>")?;
    source.strip_prefix(&mark(owner)).map(str::to_owned)
}

/// Whether `task`, which carries no owner's mark, holds one of `lines` as a
/// line of its own, read as [`owned`] reads it.
pub(crate) fn holds(task: &[u8], lines: &[&str]) -> bool {
    let ascii: Vec<u8> = task.iter().copied().filter(|byte| *byte != 0).collect();
    let text = String::from_utf8_lossy(&ascii);
    !text.contains("<Source>Written by ") && ours::holds(&text, lines)
}

/// The task, with `source` as what says who wrote it.
fn written(daemon: &Daemon, whom: For<'_>, source: &str) -> Result<String, Error> {
    let program = path("program", &daemon.program)?;
    let arguments: Vec<String> = daemon
        .arguments
        .iter()
        .map(|argument| kept("argument", argument).map(quoted))
        .collect::<Result<_, _>>()?;
    let description = text("description", &daemon.description)?;
    let (trigger, principal) = run_for(daemon, whom)?;
    let mut action = vec![format!("<Command>{program}</Command>")];
    if !arguments.is_empty() {
        let arguments = text("argument", &arguments.join(" "))?;
        action.push(format!("<Arguments>{arguments}</Arguments>"));
    }
    if let Some(directory) = &daemon.directory {
        let directory = path("directory", directory)?;
        action.push(format!("<WorkingDirectory>{directory}</WorkingDirectory>"));
    }
    let action = action.join("\n      ");
    let restart = match daemon.restart {
        // One that failed is run again at its next turn.
        _ if daemon.every.is_some() => String::new(),
        Restart::Never => String::new(),
        Restart::OnFailure | Restart::Always => format!(
            "
    <RestartOnFailure>
      <Interval>PT1M</Interval>
      <Count>{RESTARTS}</Count>
    </RestartOnFailure>"
        ),
    };
    Ok(format!(
        "<?xml version=\"1.0\" encoding=\"UTF-16\"?>
<Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\">
  <RegistrationInfo>
    <Source>{source}</Source>
    <Description>{description}</Description>
  </RegistrationInfo>
  <Triggers>
    {trigger}
  </Triggers>
  <Principals>
    <Principal id=\"Author\">
      {principal}
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>{restart}
  </Settings>
  <Actions Context=\"Author\">
    <Exec>
      {action}
    </Exec>
  </Actions>
</Task>
"
    ))
}

/// When a program that is run every so long is run for the first time, as the
/// scheduler is told. It lies in the past, so each turn since is counted from
/// it, and the next one comes whenever the task is made.
const BEGAN: &str = "2000-01-01T00:00:00";

/// What starts `daemon` for `whom`, and whom it runs as.
fn run_for(daemon: &Daemon, whom: For<'_>) -> Result<(String, String), Error> {
    let (trigger, principal) = match whom {
        For::Machine => {
            let account = daemon.account.as_deref().unwrap_or(SYSTEM);
            if account != SYSTEM && !SERVICES.contains(&account) {
                return Err(Error::Unsaid { what: "account" });
            }
            let trigger = "<BootTrigger>
      <Enabled>true</Enabled>
    </BootTrigger>";
            let principal = format!(
                "<UserId>{account}</UserId>
      <RunLevel>LeastPrivilege</RunLevel>"
            );
            (trigger.to_owned(), principal)
        }
        For::Person(person) => {
            daemon.hold_account(Scope::User)?;
            let person = text("person", person)?;
            let trigger = format!(
                "<LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{person}</UserId>
    </LogonTrigger>"
            );
            let principal = format!(
                "<UserId>{person}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>LeastPrivilege</RunLevel>"
            );
            (trigger, principal)
        }
    };
    // A person's own is run while they are signed in, whatever starts it.
    let trigger = daemon.turns()?.map_or(trigger, |turns| {
        format!(
            "<TimeTrigger>
      <Enabled>true</Enabled>
      <StartBoundary>{BEGAN}</StartBoundary>
      <Repetition>
        <Interval>PT{turns}S</Interval>
      </Repetition>
    </TimeTrigger>"
        )
    });
    Ok((trigger, principal))
}

/// `value`, where the scheduler reads nothing in it as its own.
fn kept<'v>(what: &'static str, value: &'v str) -> Result<&'v str, Error> {
    // One `%` alone names nothing, as in `50%`.
    if value.matches('%').nth(1).is_some() || value.contains("$(") {
        return Err(Error::Unwritable { what });
    }
    Ok(value)
}

/// The path `value` as the text of an element, where Windows reads it as an
/// absolute one: of a drive, or of another machine.
fn path(what: &'static str, value: &str) -> Result<String, Error> {
    let drive = matches!(value.as_bytes(), [letter, b':', b'\\' | b'/', ..] if letter.is_ascii_alphabetic());
    if !drive && !value.starts_with("\\\\") {
        return Err(Error::Relative { what });
    }
    // No path of Windows' holds a quote or a control character.
    if value.contains('"') || value.chars().any(char::is_control) {
        return Err(Error::Unwritable { what });
    }
    text(what, kept(what, value)?)
}

/// `argument` as a program of Windows' reads one from its command line: in
/// quotes where it is empty or holds a space, a tab, a line's end or a
/// quote. A quote in it is written `\"`, and each `\` before a quote twice.
fn quoted(argument: &str) -> String {
    let parts = [' ', '\t', '\n', '\u{b}', '"'];
    if !argument.is_empty() && !argument.contains(parts) {
        return argument.to_owned();
    }
    let mut word = String::from("\"");
    let mut slashes = 0_usize;
    for character in argument.chars() {
        if character == '"' {
            // Those before it once more, and one for the quote itself.
            word.push_str(&"\\".repeat(slashes.saturating_add(1)));
        }
        slashes = if character == '\\' {
            slashes.saturating_add(1)
        } else {
            0
        };
        word.push(character);
    }
    word.push_str(&"\\".repeat(slashes));
    word.push('"');
    word
}

/// What `schtasks /Query /FO CSV /V /NH` says of a task: its first row, of
/// which only the last result is read, a number in every language where the
/// words beside it are Windows' own language's.
#[must_use]
pub fn queried(output: &[u8]) -> State {
    let last = Reading::new()
        .windows_1252()
        .delimiter(Delimiter::Comma)
        .read(output)
        .ok()
        .and_then(|table| table.rows().first()?.cell(LAST_RESULT).parse::<i64>().ok());
    State {
        running: last.map(|last| last == RUNNING),
        starts: None,
        last_exit: last.filter(|last| *last != RUNNING && *last != NEVER_RAN),
        place: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_is_registered_by_its_name_over_the_owner_s_own_alone() {
        let name = Name::new("nl.acme.agent").unwrap();
        for (scope, over, call) in [
            (Scope::User, false, "$task, 2, $null, $null, 3)"),
            (Scope::User, true, "$task, 6, $null, $null, 3)"),
            (Scope::Machine, false, "$task, 2, $null, $null, 5)"),
        ] {
            let told = registers(&name, scope, over);
            assert_eq!(
                told[..4],
                ["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"]
            );
            let whole = format!(r"GetFolder('\').RegisterTask('nl.acme.agent', {call}");
            assert!(told[4].contains(&whole), "{}", told[4]);
            assert!(!told[4].contains(['\n', '"']), "{}", told[4]);
        }
    }

    #[test]
    fn a_task_reaches_the_shell_in_ascii_and_reads_as_it_was() {
        assert_eq!(
            ascii("<a>\n caf\u{e9} \u{1f319}</a>"),
            "<a>\n caf&#233; &#127769;</a>"
        );
    }
}
