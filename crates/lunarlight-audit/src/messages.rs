//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// An audit log holds who did what to what, and when, an entry for each. The field is the name of a part of an entry, actor, action or target, and stays as it is.
pub(crate) fn field_empty(field: &str) -> Message<'_> {
    let english = format!("the audit entry's {field} is empty");
    Message::new("audit.field.empty", english)
        .public("field", field)
}

/// An audit log holds who did what to what, and when, an entry for each. The field is the name of a part of an entry, actor, action or target, and stays as it is.
pub(crate) fn field_too_long(field: &str, most: impl Into<Whole>) -> Message<'_> {
    let most: Whole = most.into();
    let english = format!("the audit entry's {field} is longer than {most} bytes");
    Message::new("audit.field.too_long", english)
        .public("field", field)
        .public("most", most)
}

/// An audit log holds who did what to what, and when, an entry for each. The field is the name of a part of an entry, actor, action or target, and stays as it is.
pub(crate) fn field_control(field: &str) -> Message<'_> {
    let english = format!("the audit entry's {field} holds a control or invisible character");
    Message::new("audit.field.control", english)
        .public("field", field)
}

/// An audit log holds who did what to what, and when, an entry for each.
pub(crate) const fn clock() -> Message<'static> {
    Message::plain("audit.clock", "the clock reads an instant the audit log cannot keep, before 1970 or past 2554")
}

/// An audit log holds who did what to what, and when, an entry for each. Why follows it.
pub(crate) const fn undrawn() -> Message<'static> {
    Message::plain("audit.undrawn", "no random bytes were drawn for the audit entry's key")
}

/// An audit log holds who did what to what, and when, an entry for each. The store is the database it is kept in. Why follows it.
pub(crate) const fn store() -> Message<'static> {
    Message::plain("audit.store", "the audit log's store failed")
}

/// An audit log holds who did what to what, and when, an entry for each. The key is what the entry is kept under.
pub(crate) const fn taken() -> Message<'static> {
    Message::plain("audit.taken", "the audit entry's key holds an entry already")
}

/// An audit log holds who did what to what, and when, an entry for each. The entry is the key of what is there, which another program may have written.
pub(crate) fn unreadable(entry: &str) -> Message<'_> {
    let english = format!("the audit log holds no entry it can read at `{entry}`");
    Message::new("audit.unreadable", english)
        .private("entry", entry)
}

/// An audit log holds who did what to what, and when, an entry for each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unwritten() -> Sentence<'static> {
    Sentence::plain("audit.explained.unwritten", "Nothing was written to the log.")
}

/// An audit log holds who did what to what, and when, an entry for each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_what() -> Sentence<'static> {
    Sentence::plain("audit.explained.unfit.what", "An audit entry does not fit the log.")
}

/// An audit log holds who did what to what, and when, an entry for each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfit_todo() -> Sentence<'static> {
    Sentence::plain("audit.explained.unfit.todo", "Write the entry within the log's bounds, as the detail says.")
}

/// An audit log holds who did what to what, and when, an entry for each. The key is what the entry is kept under.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkeyed_what() -> Sentence<'static> {
    Sentence::plain("audit.explained.unkeyed.what", "An audit entry could not be given its key.")
}

/// The host is the machine or the platform the program runs on.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unkeyed_todo() -> Sentence<'static> {
    Sentence::plain("audit.explained.unkeyed.todo", "Mend the host's clock or its source of random bytes, as the detail says.")
}

/// An audit log holds who did what to what, and when, an entry for each. The store is the database it is kept in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_what() -> Sentence<'static> {
    Sentence::plain("audit.explained.store.what", "The audit log's store failed.")
}

/// An audit log holds who did what to what, and when, an entry for each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_means() -> Sentence<'static> {
    Sentence::plain("audit.explained.store.means", "An entry being written may be kept or not; reading the log tells.")
}

/// An audit log holds who did what to what, and when, an entry for each. The store is the database it is kept in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_todo() -> Sentence<'static> {
    Sentence::plain("audit.explained.store.todo", "Mend the store, as the detail says, and try again.")
}

/// An audit log holds who did what to what, and when, an entry for each. The key is what the entry is kept under.
#[cfg(feature = "problem")]
pub(crate) const fn explained_taken_what() -> Sentence<'static> {
    Sentence::plain("audit.explained.taken.what", "An audit entry's key holds an entry already.")
}

/// An audit log holds who did what to what, and when, an entry for each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_taken_means() -> Sentence<'static> {
    Sentence::plain("audit.explained.taken.means", "The entry kept there is kept as it is, and this one was not written.")
}

/// An audit log holds who did what to what, and when, an entry for each. The key is what the entry is kept under.
#[cfg(feature = "problem")]
pub(crate) const fn explained_taken_todo() -> Sentence<'static> {
    Sentence::plain("audit.explained.taken.todo", "Write the entry again, under a key of its own.")
}

/// An audit log holds who did what to what, and when, an entry for each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_what() -> Sentence<'static> {
    Sentence::plain("audit.explained.unreadable.what", "The audit log holds what it does not write.")
}

/// An audit log holds who did what to what, and when, an entry for each.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_means() -> Sentence<'static> {
    Sentence::plain("audit.explained.unreadable.means", "The log was not read.")
}

/// The prefix is what the key of each entry begins with.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unreadable_todo() -> Sentence<'static> {
    Sentence::plain("audit.explained.unreadable.todo", "Find what wrote under the log's prefix, as the detail says, and move it.")
}
