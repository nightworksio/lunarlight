//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// The store is where the application keeps what it knows, such as a database. The reason is what the store or its driver said, in English.
pub(crate) fn failed_unavailable(reason: &str) -> Message<'_> {
    let english = format!("the store could not be reached: {reason}");
    Message::new("store.failed.unavailable", english)
        .private("reason", reason)
}

/// The store is where the application keeps what it knows, such as a database. The reason is what the store or its driver said, in English.
pub(crate) fn failed_refused(reason: &str) -> Message<'_> {
    let english = format!("the store refused: {reason}");
    Message::new("store.failed.refused", english)
        .private("reason", reason)
}

/// The store is where the application keeps what it knows, such as a database. The reason is what the store or its driver said, in English.
pub(crate) fn failed_unaddressed(reason: &str) -> Message<'_> {
    let english = format!("the store's address could not be read: {reason}");
    Message::new("store.failed.unaddressed", english)
        .private("reason", reason)
}

/// The store is where the application keeps what it knows, such as a database. The reason is what the store or its driver said, in English.
pub(crate) fn failed_foreign(reason: &str) -> Message<'_> {
    let english = format!("what is kept there is not the store's: {reason}");
    Message::new("store.failed.foreign", english)
        .private("reason", reason)
}

/// The store is where the application keeps what it knows, such as a database. The reason is what the store or its driver said, in English. A server that follows another takes no writes.
pub(crate) fn failed_standby(reason: &str) -> Message<'_> {
    let english = format!("the store's server is not the one written to: {reason}");
    Message::new("store.failed.standby", english)
        .private("reason", reason)
}

/// A record is what the store keeps under one key. The reason is one of the messages under `failed`.
pub(crate) fn record_unsettled(reason: &dyn Says) -> Message<'_> {
    let english = format!("it is not known whether the record was changed: {reason}");
    Message::new("store.record.unsettled", english)
        .public("reason", reason.said())
}

/// A record is what the store keeps under one key. The reason is what read it said, in English.
pub(crate) fn record_unreadable(reason: &str) -> Message<'_> {
    let english = format!("what the store holds is not a record of the type asked for: {reason}");
    Message::new("store.record.unreadable", english)
        .private("reason", reason)
}

/// A record is what the store keeps under one key. The reason is what wrote it said, in English.
pub(crate) fn record_unwritable(reason: &str) -> Message<'_> {
    let english = format!("the record cannot be written as bytes: {reason}");
    Message::new("store.record.unwritable", english)
        .private("reason", reason)
}

/// A record is what the store keeps under one key.
pub(crate) fn record_contended(attempts: impl Into<Whole>) -> Message<'static> {
    let attempts: Whole = attempts.into();
    let english = if attempts.get() == 1 {
        format!("the record kept changing: its {attempts} try lost to another writer")
    } else {
        format!("the record kept changing: each of {attempts} tries, made one after the other without waiting, lost to another writer")
    };
    Message::new("store.record.contended", english)
        .public("attempts", attempts)
}

/// A caller hands over a list of records, and is to answer a list of what becomes of each, as long. The first number is how many it answered.
pub(crate) fn record_unmatched(given: impl Into<Whole>, listed: impl Into<Whole>) -> Message<'static> {
    let given: Whole = given.into();
    let listed: Whole = listed.into();
    let english = format!("the changes answered are a list of {given}, for a list of {listed}");
    Message::new("store.record.unmatched", english)
        .public("given", given)
        .public("listed", listed)
}

/// A migration is a change to how the database is laid out, and each runs once, in order. The reason is one of the messages under `failed`.
pub(crate) fn migrate_unread(reason: &dyn Says) -> Message<'_> {
    let english = format!("which migrations ran could not be read: {reason}");
    Message::new("store.migrate.unread", english)
        .public("reason", reason.said())
}

/// A migration is a change to how the database is laid out, and each runs once, in order. `lunarlight_migrations` is the name of a table.
pub(crate) const fn migrate_foreign() -> Message<'static> {
    Message::plain("store.migrate.foreign", "the table lunarlight_migrations does not hold a list of migrations that ran")
}

/// A migration is a change to how the database is laid out, and each runs once, in order. The two names are of migrations.
pub(crate) fn migrate_replaced<'m>(number: impl Into<Whole>, name: &'m str, ran: &'m str) -> Message<'m> {
    let number: Whole = number.into();
    let english = format!("migration {number} is \"{name}\" here, and \"{ran}\" ran in its place");
    Message::new("store.migrate.replaced", english)
        .public("number", number)
        .public("name", name)
        .private("ran", ran)
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn migrate_newer(ran: impl Into<Whole>, known: impl Into<Whole>) -> Message<'static> {
    let ran: Whole = ran.into();
    let known: Whole = known.into();
    let english = if ran.get() == 1 {
        format!("{ran} migration ran and this program knows {known}; run the newer program")
    } else {
        format!("{ran} migrations ran and this program knows {known}; run the newer program")
    };
    Message::new("store.migrate.newer", english)
        .public("ran", ran)
        .public("known", known)
}

/// A migration is a change to how the database is laid out, and each runs once, in order. The reason is one of the messages under `failed`.
pub(crate) fn migrate_failed<'m>(number: impl Into<Whole>, name: &'m str, reason: &'m dyn Says) -> Message<'m> {
    let number: Whole = number.into();
    let english = format!("migration {number}, \"{name}\", failed: {reason}");
    Message::new("store.migrate.failed", english)
        .public("number", number)
        .public("name", name)
        .public("reason", reason.said())
}

/// A page is a part of a long list of keys.
pub(crate) fn page(most: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let english = format!("a page holds at least one key, and no more than {most} of them");
    Message::new("store.page", english)
        .public("most", most)
}

/// A lease lets one program at a time do some work, for a while.
#[cfg(feature = "lease")]
pub(crate) const fn lifetime() -> Message<'static> {
    Message::plain("store.lifetime", "a lease holds for more than no time, and for less than a lifetime a clock can count")
}

/// The store keeps a long value as several short pieces, and a head that says which.
#[cfg(feature = "pieces")]
pub(crate) fn room(least: impl Into<Whole>) -> Message<'static> {
    let least: Whole = least.into();
    let english = format!("a piece holds at least the {least} bytes of a head, and a value is kept in at least one piece");
    Message::new("store.room", english)
        .public("least", least)
}

/// It is the end of a sentence that begins with the name of a setting, which holds the address of a database.
pub(crate) const fn address_unknown() -> Message<'static> {
    Message::plain("store.address.unknown", "names no database this host opens: it begins postgres://, postgresql:// or sqlite:")
}

/// It is the end of a sentence that begins with the name of a setting, which holds the address of a database.
pub(crate) const fn address_no_path() -> Message<'static> {
    Message::plain("store.address.no_path", "names no SQLite database: sqlite: is followed by its path or its label")
}

/// It is the end of a sentence that begins with the name of a setting, which holds the address of a database.
pub(crate) const fn address_options() -> Message<'static> {
    Message::plain("store.address.options", "names a SQLite database with options after a `?`, which are not read")
}

/// It is the end of a sentence that begins with the name of a setting, which holds the address of a database.
pub(crate) const fn address_memory() -> Message<'static> {
    Message::plain("store.address.memory", "names a database in memory, which this host keeps none of")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unavailable_what() -> Sentence<'static> {
    Sentence::plain("store.explained.unavailable.what", "The store could not be reached.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unavailable_means() -> Sentence<'static> {
    Sentence::plain("store.explained.unavailable.means", "What was being written may or may not have been kept.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unavailable_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.unavailable.todo", "Check that the store is running and reachable from here, then read what it holds.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_what() -> Sentence<'static> {
    Sentence::plain("store.explained.refused.what", "The store refused what it was asked.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_means() -> Sentence<'static> {
    Sentence::plain("store.explained.refused.means", "Nothing was written.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_refused_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.refused.todo", "Check that the program and the store's layout belong together.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unaddressed_what() -> Sentence<'static> {
    Sentence::plain("store.explained.unaddressed.what", "The store's address could not be read.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unaddressed_means() -> Sentence<'static> {
    Sentence::plain("store.explained.unaddressed.means", "Nothing was asked of the store, so nothing was written.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unaddressed_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.unaddressed.todo", "Check the address the program is given for its store.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_what() -> Sentence<'static> {
    Sentence::plain("store.explained.foreign.what", "What is kept where the store looked is not the store's.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_means() -> Sentence<'static> {
    Sentence::plain("store.explained.foreign.means", "It was not read as a value, and was left as it is.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.foreign.todo", "Look at what another wrote there, then move it away or give the store a place of its own.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_standby_what() -> Sentence<'static> {
    Sentence::plain("store.explained.standby.what", "The store's server follows another, and may answer what was there before.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_standby_means() -> Sentence<'static> {
    Sentence::plain("store.explained.standby.means", "Nothing was asked of it, so nothing was written.")
}

/// The store is where the application keeps what it knows, such as a database.
#[cfg(feature = "problem")]
pub(crate) const fn explained_standby_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.standby.todo", "Give the program the address of the server that takes writes.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_means() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.means", "The program does not start on a database laid out for another.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_unread_what() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.unread.what", "Which migrations ran could not be read.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_unread_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.unread.todo", "Check that the database is running, and that this login may read its tables.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_foreign_what() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.foreign.what", "The list of migrations that ran is not one.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_foreign_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.foreign.todo", "Check that this is the right database, and give the program one of its own.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_replaced_what() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.replaced.what", "Another migration ran in the place of one of these.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_replaced_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.replaced.todo", "Put the migrations that ran back in their order, and add new ones after them.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_newer_what() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.newer.what", "A newer program laid the database out.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_newer_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.newer.todo", "Run that program, or a later one.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_failed_what() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.failed.what", "A migration failed.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_migrate_failed_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.migrate.failed.todo", "Read why below, put it right, and start the program again.")
}

/// A page is a part of a long list of keys.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_what() -> Sentence<'static> {
    Sentence::plain("store.explained.page.what", "A page of keys could not be asked for at the size given.")
}

/// A page is a part of a long list of keys.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_means() -> Sentence<'static> {
    Sentence::plain("store.explained.page.means", "No page was asked for, so nothing was read.")
}

/// A page is a part of a long list of keys.
#[cfg(feature = "problem")]
pub(crate) const fn explained_page_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.page.todo", "Ask for a page of at least one key, and of no more than a page holds.")
}

/// A lease lets one program at a time do some work, for a while.
#[cfg(all(feature = "problem", feature = "lease"))]
pub(crate) const fn explained_lifetime_what() -> Sentence<'static> {
    Sentence::plain("store.explained.lifetime.what", "A lease could not be made for the lifetime given.")
}

/// A lease lets one program at a time do some work, for a while.
#[cfg(all(feature = "problem", feature = "lease"))]
pub(crate) const fn explained_lifetime_means() -> Sentence<'static> {
    Sentence::plain("store.explained.lifetime.means", "Nothing was taken, so the work it was to guard is not started.")
}

/// A lease lets one program at a time do some work, for a while.
#[cfg(all(feature = "problem", feature = "lease"))]
pub(crate) const fn explained_lifetime_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.lifetime.todo", "Give the lease a lifetime longer than none, and shorter than a clock can count.")
}

/// The store keeps a long value as several short pieces, and a head that says which.
#[cfg(all(feature = "problem", feature = "pieces"))]
pub(crate) const fn explained_room_what() -> Sentence<'static> {
    Sentence::plain("store.explained.room.what", "A store of pieces could not be made for the sizes given.")
}

/// The store keeps a long value as several short pieces, and a head that says which.
#[cfg(all(feature = "problem", feature = "pieces"))]
pub(crate) const fn explained_room_means() -> Sentence<'static> {
    Sentence::plain("store.explained.room.means", "No store was made, so nothing was written.")
}

/// The store keeps a long value as several short pieces, and a head that says which.
#[cfg(all(feature = "problem", feature = "pieces"))]
pub(crate) const fn explained_room_todo() -> Sentence<'static> {
    Sentence::plain("store.explained.room.todo", "Give each piece room for a head, and keep a value in at least one piece.")
}
