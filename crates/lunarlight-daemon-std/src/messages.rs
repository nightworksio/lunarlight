//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Message;
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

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

/// The manager is what the machine starts programs with, and keeps them running with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what() -> Sentence<'static> {
    Sentence::plain("daemon_std.explained.what", "Nothing on this machine can install the program to run on its own.")
}

/// It is said of a program that was to run on its own.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means() -> Sentence<'static> {
    Sentence::plain("daemon_std.explained.means", "The program was not installed.")
}

/// The manager is what the machine starts programs with, and keeps them running with. The names are those of three managers.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unknown() -> Sentence<'static> {
    Sentence::plain("daemon_std.explained.unknown", "Install it on a machine that runs systemd, launchd or Task Scheduler, or have what starts programs here start it.")
}

/// The variable is one of the environment a program runs in, such as HOME. The detail is a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unset() -> Sentence<'static> {
    Sentence::plain("daemon_std.explained.unset", "Set the variable the detail names, as the person's own session does.")
}

/// The person is whoever runs the program. A name that is no text holds bytes no letter is written with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritable() -> Sentence<'static> {
    Sentence::plain("daemon_std.explained.unwritable", "Install it for the whole machine, or as a person whose directory and name are text.")
}

/// The person is whoever runs the program, and the directory one of theirs. The detail is a sentence beside this one.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused() -> Sentence<'static> {
    Sentence::plain("daemon_std.explained.refused", "Let the person write the directory, as the detail says what was in the way.")
}
