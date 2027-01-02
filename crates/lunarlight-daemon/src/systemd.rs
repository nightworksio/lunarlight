//! systemd: a unit written, and what `systemctl show` says read.

use std::fmt::Write as _;

use crate::daemon::{Daemon, Name, Restart, Scope, account, rooted};
use crate::error::Error;
use crate::ours;
use crate::state::State;

/// How long systemd waits before it starts a program again, in seconds. Its
/// own wait is so short that a program that fails as it starts is given up
/// on within a second.
const RESTART_SECONDS: u32 = 5;

/// The properties [`shown`] reads, as `systemctl show` is asked for them.
pub(crate) const PROPERTIES: &str =
    "ActiveState,ExecMainExitTimestampMonotonic,ExecMainStatus,FragmentPath,UnitFileState";

/// The unit that has systemd keep `daemon` running, marked as `owner`'s: the
/// text of `<name>.service`. One that is run [every](Daemon::every) so long
/// is started by the [`timer`] beside it and by nothing else.
///
/// Each word of the command line is quoted as systemd reads a quoted word:
/// a `\`, a `"` and a control character behind a `\`, and the `%` of its
/// specifiers and the `$` of its variables doubled.
///
/// # Errors
///
/// [`Error::Relative`] for a path that is not absolute,
/// [`Error::Unwritable`] for a value a unit has no spelling for, and
/// [`Error::Unsaid`] for an account in a unit of [`Scope::User`].
pub fn unit(daemon: &Daemon, owner: &Name, scope: Scope) -> Result<String, Error> {
    daemon.hold_variables()?;
    daemon.hold_account(scope)?;
    let (turns, stops) = (daemon.turns()?, daemon.stops()?);
    let program = rooted("program", &daemon.program)?;
    // The program's own path is no word a variable is read in.
    let mut command = quoted("program", program, false)?;
    for argument in &daemon.arguments {
        command.push(' ');
        command.push_str(&quoted("argument", argument, true)?);
    }
    let mut lines = vec![
        "[Unit]".to_owned(),
        format!("Description={}", plain("description", &daemon.description)?),
        String::new(),
        "[Service]".to_owned(),
        format!("Type={}", if turns.is_some() { "oneshot" } else { "exec" }),
        format!("ExecStart={command}"),
    ];
    if let Some(directory) = &daemon.directory {
        let directory = plain("directory", rooted("directory", directory)?)?;
        lines.push(format!("WorkingDirectory={directory}"));
    }
    for (name, value) in &daemon.variables {
        let set = quoted("variable", &format!("{name}={value}"), false)?;
        lines.push(format!("Environment={set}"));
    }
    if let Some(name) = &daemon.account {
        lines.push(format!("User={}", account(name)?));
    }
    if let Some(output) = &daemon.output {
        let output = plain("output", rooted("output", output)?)?;
        lines.push(format!("StandardOutput=append:{output}"));
        lines.push(format!("StandardError=append:{output}"));
    }
    if turns.is_none() {
        let restart = match daemon.restart {
            Restart::OnFailure => "on-failure",
            Restart::Always => "always",
            Restart::Never => "no",
        };
        lines.push(format!("Restart={restart}"));
        lines.push(format!("RestartSec={RESTART_SECONDS}"));
    }
    if let Some(stops) = stops {
        lines.push(format!("TimeoutStopSec={stops}"));
    }
    if turns.is_none() {
        let wanted = match scope {
            Scope::User => "default.target",
            Scope::Machine => "multi-user.target",
        };
        lines.extend([
            String::new(),
            "[Install]".to_owned(),
            format!("WantedBy={wanted}"),
        ]);
    }
    lines.push(String::new());
    Ok(ours::unit(owner)?.mark(&lines.join("\n")))
}

/// The timer that has systemd run `daemon` [every](Daemon::every) so long,
/// marked as `owner`'s: the text of `<name>.timer`, which goes beside the
/// [`unit()`]. There is none for a program that is kept running.
///
/// The first turn is as the timer starts, and each after it as long after the
/// last one began. Unless it is told, systemd moves a turn by up to a minute
/// to wake the machine less often, so it is told a second.
///
/// # Errors
///
/// [`Error::Unwritable`] for a time or a description that is not one a timer
/// takes.
pub fn timer(daemon: &Daemon, owner: &Name) -> Result<Option<String>, Error> {
    let Some(turns) = daemon.turns()? else {
        return Ok(None);
    };
    let description = plain("description", &daemon.description)?;
    let text = format!(
        "[Unit]
Description={description}

[Timer]
OnActiveSec=0
OnUnitActiveSec={turns}
AccuracySec=1

[Install]
WantedBy=timers.target
"
    );
    Ok(Some(ours::unit(owner)?.mark(&text)))
}

/// `text` as one quoted word, with each `$` doubled where `variables` are
/// read in it.
fn quoted(what: &'static str, text: &str, variables: bool) -> Result<String, Error> {
    let mut word = String::from("\"");
    for character in text.chars() {
        match character {
            // systemd reads its lines as C does, where a text ends at one.
            '\0' => return Err(Error::Unwritable { what }),
            '\\' | '"' => word.extend(['\\', character]),
            '%' => word.push_str("%%"),
            '$' if variables => word.push_str("$$"),
            control if control.is_ascii_control() => {
                let _ = write!(word, "\\x{:02x}", u32::from(control));
            }
            other => word.push(other),
        }
    }
    word.push('"');
    Ok(word)
}

/// `text` as the whole of a line's value, which systemd reads with no
/// quotes: a space at its ends would be left out, a `\` at its end would
/// join the next line to it, and a line's end would begin a setting.
fn plain(what: &'static str, text: &str) -> Result<String, Error> {
    let bare = text.trim() != text || text.is_empty();
    if bare || text.ends_with('\\') || text.chars().any(char::is_control) {
        return Err(Error::Unwritable { what });
    }
    Ok(text.replace('%', "%%"))
}

/// What `systemctl show` says of a unit, in lines of `Name=value`. A unit
/// systemd does not know has a state all the same, that of one that does not
/// run.
#[must_use]
pub fn shown(text: &str) -> State {
    let value = |name: &str| {
        text.lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix('='))
            .filter(|value| !value.is_empty())
    };
    // The status is 0 of a program that never ended, too.
    let ended = value("ExecMainExitTimestampMonotonic").is_some_and(|at| at != "0");
    State {
        running: value("ActiveState")
            .map(|state| matches!(state, "active" | "activating" | "reloading")),
        starts: value("UnitFileState").map(|state| state == "enabled"),
        last_exit: value("ExecMainStatus")
            .filter(|_| ended)
            .and_then(|status| status.parse().ok()),
        place: value("FragmentPath").map(str::to_owned),
    }
}
