//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
pub(crate) const fn definition_name() -> Message<'static> {
    Message::plain("daemon.definition.name", "the name is not one every manager takes")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program. What is not set is named by a word of the program, such as output, that stays as it is.
pub(crate) fn definition_unsaid(what: &str) -> Message<'_> {
    let english = format!("the manager has no way to set the `{what}`");
    Message::new("daemon.definition.unsaid", english)
        .public("what", what)
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program. What cannot be written is named by a word of the program, such as argument, that stays as it is.
pub(crate) fn definition_unwritable(what: &str) -> Message<'_> {
    let english = format!("the definition has no spelling for the `{what}`");
    Message::new("daemon.definition.unwritable", english)
        .public("what", what)
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program. The path is named by a word of the program, such as directory, that stays as it is.
pub(crate) fn definition_relative(what: &str) -> Message<'_> {
    let english = format!("the `{what}` is not an absolute path");
    Message::new("daemon.definition.relative", english)
        .public("what", what)
}

/// The program is one of the system, such as systemctl. The reason is what the system said, in English.
pub(crate) fn not_run<'m>(program: &'m str, reason: &'m str) -> Message<'m> {
    let english = format!("`{program}` was not run: {reason}");
    Message::new("daemon.not_run", english)
        .public("program", program)
        .private("reason", reason)
}

/// The program is one of the system, such as systemctl. The reason is one of the messages under `why`.
pub(crate) fn not_run_because<'m>(program: &'m str, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("`{program}` was not run: {reason}");
    Message::new("daemon.not_run_because", english)
        .public("program", program)
        .public("reason", reason.said())
}

/// It ends the message `not_run_because`, and is said of a program of the system.
pub(crate) const fn why_late() -> Message<'static> {
    Message::plain("daemon.why.late", "it did not end in time")
}

/// It ends the message `not_run_because`, and is said of what a program of the system wrote.
pub(crate) const fn why_long() -> Message<'static> {
    Message::plain("daemon.why.long", "it wrote more than is read")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program. The place is the path of a file, or the name of a task.
pub(crate) fn installed_foreign(place: &str) -> Message<'_> {
    let english = format!("{place} is somebody else's");
    Message::new("daemon.installed.foreign", english)
        .private("place", place)
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program. The place is the path of a file.
pub(crate) fn installed_changed(place: &str) -> Message<'_> {
    let english = format!("{place} was changed since it was written");
    Message::new("daemon.installed.changed", english)
        .private("place", place)
}

/// The program is one of the system, such as systemctl.
pub(crate) fn installed_refused(program: &str) -> Message<'_> {
    let english = format!("`{program}` refused");
    Message::new("daemon.installed.refused", english)
        .public("program", program)
}

/// The program is one of the system, such as systemctl, and the status the number it ended with.
pub(crate) fn installed_refused_with(program: &str, status: impl Into<Whole>) -> Message<'_> {
    let status: Whole = status.into();
    let english = format!("`{program}` refused with {status}");
    Message::new("daemon.installed.refused_with", english)
        .public("program", program)
        .public("status", status)
}

/// The refusal is `installed.refused` or `installed.refused_with`, and the words are what the program of the system said.
pub(crate) fn installed_words<'m>(refusal: &'m dyn Says, words: &'m str) -> Message<'m> {
    let english = format!("{refusal}: {words}");
    Message::new("daemon.installed.words", english)
        .public("refusal", refusal.said())
        .private("words", words)
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
pub(crate) const fn installed_running() -> Message<'static> {
    Message::plain("daemon.installed.running", "the program did not stop")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_written() -> Sentence<'static> {
    Sentence::plain("daemon.explained.not_written", "Nothing was installed or changed.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.name.what", "The name is not one a program can be installed under.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_name_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.name.todo", "Use letters, digits and underscores, in parts with a dot or a hyphen between them.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsaid_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.unsaid.what", "This system cannot run the program as it was asked to.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unsaid_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.unsaid.todo", "Leave that out, or have the program do it itself.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritable_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.unwritable.what", "A value cannot be written in the program's definition.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritable_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.unwritable.todo", "Take the character out that has no place there, such as a line's end.")
}

/// An absolute path begins at the root of the disk.
#[cfg(feature = "problem")]
pub(crate) const fn explained_relative_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.relative.what", "A path is not absolute.")
}

/// It is said of the path of a file or a directory.
#[cfg(feature = "problem")]
pub(crate) const fn explained_relative_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.relative.todo", "Write the path from the root of the disk.")
}

/// The program is one of the system, such as systemctl, that installs others.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_run_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.not_run.what", "The system's own program for this could not be run.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_run_means() -> Sentence<'static> {
    Sentence::plain("daemon.explained.not_run.means", "Whether the program is installed or runs is not known.")
}

/// The program is one of the system, such as systemctl, that installs others.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_run_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.not_run.todo", "Check that this machine has it, and that you may run it.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.foreign.what", "Something else is installed under this name.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.foreign.todo", "Choose another name, or remove the other first if you know it is not needed.")
}

/// It is said of a definition, the file that tells the machine of a program to keep running.
#[cfg(feature = "problem")]
pub(crate) const fn explained_left() -> Sentence<'static> {
    Sentence::plain("daemon.explained.left", "It was left as it is.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_changed_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.changed.what", "The definition was changed by hand since it was installed.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_changed_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.changed.todo", "Keep a copy of the change, then ask for it to be replaced.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.refused.what", "The system refused to do it.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_means() -> Sentence<'static> {
    Sentence::plain("daemon.explained.refused.means", "What was done before it refused was kept, and doing it again goes on from there.")
}

/// The reason is printed below this sentence. An administrator is a person who may change the machine.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.refused.todo", "Read why below: often it asks for an administrator, or for you to be signed in.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_running_what() -> Sentence<'static> {
    Sentence::plain("daemon.explained.running.what", "The program was told to stop and is still running.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_running_means() -> Sentence<'static> {
    Sentence::plain("daemon.explained.running.means", "Its definition was left in place.")
}

/// The program is one the application keeps running, and the manager is what the machine starts it with, such as systemd. The definition is the file that tells the manager of the program.
#[cfg(feature = "problem")]
pub(crate) const fn explained_running_todo() -> Sentence<'static> {
    Sentence::plain("daemon.explained.running.todo", "Look at what it is doing, and try again once it has ended.")
}
