//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

/// The manager is what the machine starts programs with, and keeps them running with. The names are those of three managers.
pub(crate) const fn unknown() -> Message<'static> {
    Message::plain("daemon_std.unknown", "this machine runs no systemd, launchd or Task Scheduler")
}

/// The variable is one of the environment a program runs in, such as HOME.
pub(crate) fn unset(name: &str) -> Message<'_> {
    let english = format!("the variable {name} is not set");
    Message::new("daemon_std.unset", english)
        .public("name", name)
}

/// The person is whoever runs the program. A name that is no text holds bytes no letter is written with.
pub(crate) const fn unwritable() -> Message<'static> {
    Message::plain("daemon_std.unwritable", "the person's directory or name is no text")
}

/// The person is whoever runs the program, and the directory one of theirs. The reason is what the system said, in English.
pub(crate) fn refused(reason: &str) -> Message<'_> {
    let english = format!("the person's directory was not made: {reason}");
    Message::new("daemon_std.refused", english)
        .private("reason", reason)
}
