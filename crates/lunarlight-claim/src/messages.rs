//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then. The lifetime is how long it holds without being renewed.
pub(crate) const fn refused_lifetime() -> Message<'static> {
    Message::plain("claim.refused.lifetime", "a claim holds for a millisecond at least, and for one it can write")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then. The holder is the program, and its name is a text the application chose.
pub(crate) fn refused_holder(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a holder's name is one line of 1 to {most} bytes");
    Message::new("claim.refused.holder", english)
        .public("most", most)
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
pub(crate) const fn refused_late() -> Message<'static> {
    Message::plain("claim.refused.late", "the claim was not renewed within its lifetime")
}

/// The path is that of a file, and the reason one of the messages under `record`.
pub(crate) fn refused_foreign<'m>(path: &'m str, reason: &'m dyn Says) -> Message<'m> {
    let english = format!("{path}: {reason}");
    Message::new("claim.refused.foreign", english)
        .private("path", path)
        .public("reason", reason.said())
}

/// A presence is how a machine shows that the program holding a claim still runs. The reason is what the machine said, in English.
pub(crate) fn presence(reason: &str) -> Message<'_> {
    let english = format!("the host made no presence: {reason}");
    Message::new("claim.presence", english)
        .private("reason", reason)
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
pub(crate) fn record_too_long(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a claim holds at most {most} bytes");
    Message::new("claim.record.too_long", english)
        .public("most", most)
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
pub(crate) const fn record_not_a_claim() -> Message<'static> {
    Message::plain("claim.record.not_a_claim", "the file is not a claim")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then. The value is the name of a line in the file, such as holder.
pub(crate) fn record_malformed(value: &str) -> Message<'_> {
    let english = format!("the claim's `{value}` is not as a claim has it");
    Message::new("claim.record.malformed", english)
        .public("value", value)
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_not_asked() -> Sentence<'static> {
    Sentence::plain("claim.explained.not_asked", "The claim was not asked for.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_what() -> Sentence<'static> {
    Sentence::plain("claim.explained.foreign.what", "A file that is not a claim stands where one is kept.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_means() -> Sentence<'static> {
    Sentence::plain("claim.explained.foreign.means", "The file was left as it is, and nobody was given the claim.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_todo() -> Sentence<'static> {
    Sentence::plain("claim.explained.foreign.todo", "Look at what the file is, and keep the claim in a directory of its own.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then. The lifetime is how long it holds without being renewed.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lifetime_what() -> Sentence<'static> {
    Sentence::plain("claim.explained.lifetime.what", "The lifetime of the claim is not one a claim can have.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then. The lifetime is how long it holds without being renewed, and a write one to the disk.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lifetime_todo() -> Sentence<'static> {
    Sentence::plain("claim.explained.lifetime.todo", "Choose a lifetime well above the time a write takes, such as 30 seconds.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then. The holder is the program, and its name is a text the application chose.
#[cfg(feature = "problem")]
pub(crate) const fn explained_holder_what() -> Sentence<'static> {
    Sentence::plain("claim.explained.holder.what", "The holder's name is not one a claim can hold.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then. The holder is the program, and its name is a text the application chose.
#[cfg(feature = "problem")]
pub(crate) const fn explained_holder_todo() -> Sentence<'static> {
    Sentence::plain("claim.explained.holder.todo", "Use a short name of one line that says what the holder does.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_late_what() -> Sentence<'static> {
    Sentence::plain("claim.explained.late.what", "The program could not show in time that it still holds the claim.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_late_means() -> Sentence<'static> {
    Sentence::plain("claim.explained.late.means", "The work was stopped, as another may hold the claim.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then. The lifetime is how long it holds without being renewed.
#[cfg(feature = "problem")]
pub(crate) const fn explained_late_todo() -> Sentence<'static> {
    Sentence::plain("claim.explained.late.todo", "Look at what holds up the disk the claim is kept on, or choose a longer lifetime.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_presence_what() -> Sentence<'static> {
    Sentence::plain("claim.explained.presence.what", "The machine could not show that the program holds the claim.")
}

/// The reason is printed below this sentence. A directory is a folder.
#[cfg(feature = "problem")]
pub(crate) const fn explained_presence_todo() -> Sentence<'static> {
    Sentence::plain("claim.explained.presence.todo", "Read why below, and give the program a directory of this machine's own disk to write in.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_record_what() -> Sentence<'static> {
    Sentence::plain("claim.explained.record.what", "The file is not a claim this program can read.")
}

/// A claim is what one program holds, in a file, so that no other does the same work; whoever holds it renews it now and then.
#[cfg(feature = "problem")]
pub(crate) const fn explained_record_means() -> Sentence<'static> {
    Sentence::plain("claim.explained.record.means", "Who holds the claim is not known, so nobody was given it.")
}

/// A version is one of the program that reads this.
#[cfg(feature = "problem")]
pub(crate) const fn explained_record_todo() -> Sentence<'static> {
    Sentence::plain("claim.explained.record.todo", "Look at what wrote the file: another program, or a later version of this one.")
}
