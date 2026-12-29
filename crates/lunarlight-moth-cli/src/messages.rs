//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The name is the command's. The commands are the program's own, listed with a comma between them.
pub(crate) fn command_reserved<'m>(name: &'m str, commands: &'m str) -> Message<'m> {
    let english = format!("the name `{name}` is one of the program's own commands: {commands}");
    Message::new("moth_cli.command.reserved", english)
        .public("name", name)
        .public("commands", commands)
}

/// The name is the command's.
pub(crate) fn command_repeated(name: &str) -> Message<'_> {
    let english = format!("the program has a command `{name}` already");
    Message::new("moth_cli.command.repeated", english)
        .public("name", name)
}

/// A project is what the starter writes, a crate in a directory of its own.
pub(crate) const fn starter_empty() -> Message<'static> {
    Message::plain("moth_cli.starter.empty", "a project is named, and the name is empty")
}

/// A crate is a Rust package.
pub(crate) fn starter_long(bytes: impl Into<Whole>, most: impl Into<Whole>) -> Message<'static> {
    let bytes: Whole = bytes.into();
    let most: Whole = most.into();
    let english = format!("the name is {bytes} bytes long, and a crate's name holds {most} at most");
    Message::new("moth_cli.starter.long", english)
        .public("bytes", bytes)
        .public("most", most)
}

/// The name is the one given, quoted as Rust writes a string. A crate is a Rust package.
pub(crate) fn starter_start(name: &str) -> Message<'_> {
    let english = format!("the name {name} does not start with one of `a` to `z`, as a crate's name does");
    Message::new("moth_cli.starter.start", english)
        .public("name", name)
}

/// The name is the one given, quoted as Rust writes a string. The byte is where in the name, counted from 0.
pub(crate) fn starter_character(name: &str, at: impl Into<Whole>) -> Message<'_> {
    let at: Whole = at.into();
    let english = format!("the name {name} holds, at byte {at}, something other than `a` to `z`, `0` to `9`, `-` and `_`");
    Message::new("moth_cli.starter.character", english)
        .public("name", name)
        .public("at", at)
}

/// The name is the one given, quoted as Rust writes a string. cargo is Rust's build tool, and stays as it is.
pub(crate) fn starter_reserved(name: &str) -> Message<'_> {
    let english = format!("the name {name} is a word of Rust's or of cargo's, or a crate the project depends on");
    Message::new("moth_cli.starter.reserved", english)
        .public("name", name)
}

/// The name is the one given, quoted as Rust writes a string.
pub(crate) fn starter_unportable(name: &str) -> Message<'_> {
    let english = format!("the name {name} names no directory on every platform");
    Message::new("moth_cli.starter.unportable", english)
        .public("name", name)
}

/// The name is the one given, quoted as Rust writes a string. The directory is the one the project is written into.
pub(crate) fn starter_occupied(name: &str) -> Message<'_> {
    let english = format!("the directory {name} is there and holds something, and a project is written into a directory of its own");
    Message::new("moth_cli.starter.occupied", english)
        .public("name", name)
}

/// A project is what the starter writes.
pub(crate) const fn starter_unwritten() -> Message<'static> {
    Message::plain("moth_cli.starter.unwritten", "a file of the project is not written")
}

/// The program is the one an application builds to run its commands.
#[cfg(feature = "problem")]
pub(crate) const fn explained_command_what() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.command.what", "A command of the program cannot be added.")
}

/// The program is the one an application builds to run its commands.
#[cfg(feature = "problem")]
pub(crate) const fn explained_command_means() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.command.means", "The program is not built, and runs no command until it is.")
}

/// An alias is another name of a command.
#[cfg(feature = "problem")]
pub(crate) const fn explained_command_reserved_todo() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.command.reserved_todo", "Name the command, and each of its aliases, otherwise than the program's own commands.")
}

/// An alias is another name of a command.
#[cfg(feature = "problem")]
pub(crate) const fn explained_command_repeated_todo() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.command.repeated_todo", "Give each command of the application's, and each of its aliases, a name of its own.")
}

/// A project is what the starter writes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_starter_what() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.starter.what", "A project is not written.")
}

/// A project is what the starter writes.
#[cfg(feature = "problem")]
pub(crate) const fn explained_starter_means() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.starter.means", "Its directory holds no whole project to build.")
}

/// The directory is the one the project is written into.
#[cfg(feature = "problem")]
pub(crate) const fn explained_starter_occupied_todo() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.starter.occupied_todo", "Name a directory that is not there, or empty the one that is.")
}

/// The program is the starter, which writes the project.
#[cfg(feature = "problem")]
pub(crate) const fn explained_starter_unwritten_todo() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.starter.unwritten_todo", "Make the directory one the program writes into, take out what it wrote, and run the command again.")
}

/// A crate is a Rust package; the signs between backticks are written as they are.
#[cfg(feature = "problem")]
pub(crate) const fn explained_starter_name_todo() -> Sentence<'static> {
    Sentence::plain("moth_cli.explained.starter.name_todo", "Name the project as a crate and a directory are both named: `a` to `z` first, then `a` to `z`, `0` to `9`, `-` and `_`.")
}
