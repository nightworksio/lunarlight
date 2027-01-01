//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// A statement is what the application asks its database, and a parameter, written $1, stands in it for a value.
pub(crate) fn sql_unbound(number: impl Into<Whole>) -> Message<'static> {
    let number: Whole = number.into();
    let english = format!("the statement names the parameter ${number}, and no value is given for it");
    Message::new("sql.sql.unbound", english)
        .public("number", number)
}

/// A statement is what the application asks its database, and a parameter, written $1, stands in it for a value.
pub(crate) fn sql_unused(number: impl Into<Whole>) -> Message<'static> {
    let number: Whole = number.into();
    let english = format!("value {number} is given, and the statement names no parameter ${number}");
    Message::new("sql.sql.unused", english)
        .public("number", number)
}

/// A row is what a database answers, a value in each column.
pub(crate) fn sql_width(found: impl Into<Whole>, wanted: impl Into<Whole>) -> Message<'static> {
    let found: Whole = found.into();
    let wanted: Whole = wanted.into();
    let english = format!("a row of {found} columns was read as one of {wanted}");
    Message::new("sql.sql.width", english)
        .public("found", found)
        .public("wanted", wanted)
}

/// A row is what a database answers, a value in each column. What was wanted is one of the messages under `wanted`, or one of the application's own.
pub(crate) fn sql_unfit(column: impl Into<Whole>, wanted: &dyn Says) -> Message<'_> {
    let column: Whole = column.into();
    let english = format!("column {column} of a row holds no {wanted}");
    Message::new("sql.sql.unfit", english)
        .public("column", column)
        .public("wanted", wanted.said())
}

/// A row is what a database answers, a value in each column.
pub(crate) const fn sql_unnamed() -> Message<'static> {
    Message::plain("sql.sql.unnamed", "the database named no column of the rows it answered")
}

/// A row is what a database answers, a value in each column.
pub(crate) fn sql_twice(column: &str) -> Message<'_> {
    let english = format!("a row has two columns `{column}`");
    Message::new("sql.sql.twice", english)
        .public("column", column)
}

/// A row is what a database answers, a value in each column.
pub(crate) fn sql_missing(column: &str) -> Message<'_> {
    let english = format!("a row has no column `{column}`");
    Message::new("sql.sql.missing", english)
        .public("column", column)
}

/// A row is what a database answers, a value in each column.
pub(crate) fn sql_taken(column: &str) -> Message<'_> {
    let english = format!("the column `{column}` of a row was read twice");
    Message::new("sql.sql.taken", english)
        .public("column", column)
}

/// A row is what a database answers, a value in each column. NULL is how a database writes that there is no value.
pub(crate) fn sql_null(column: &str) -> Message<'_> {
    let english = format!("the column `{column}` of a row holds NULL, and is read as a value");
    Message::new("sql.sql.null", english)
        .public("column", column)
}

/// A row is what a database answers, a value in each column. What was wanted is one of the messages under `wanted`, or one of the application's own.
pub(crate) fn sql_mistyped<'m>(column: &'m str, wanted: &'m dyn Says) -> Message<'m> {
    let english = format!("the column `{column}` of a row holds no {wanted}");
    Message::new("sql.sql.mistyped", english)
        .public("column", column)
        .public("wanted", wanted.said())
}

/// A row is what a database answers, a value in each column.
pub(crate) const fn sql_no_row() -> Message<'static> {
    Message::plain("sql.sql.no_row", "the statement answered no row, and one was asked for")
}

/// A row is what a database answers, a value in each column.
pub(crate) fn sql_rows(found: impl Into<Whole>) -> Message<'static> {
    let found: Whole = found.into();
    let english = format!("the statement answered {found} rows, and one at most was asked for");
    Message::new("sql.sql.rows", english)
        .public("found", found)
}

/// A statement is what the application asks its database, and a parameter, written $1, stands in it for a value. The reason is a message of the store's.
pub(crate) fn sql_store(reason: &dyn Says) -> Message<'_> {
    let english = format!("the database did not run the statement: {reason}");
    Message::new("sql.sql.store", english)
        .public("reason", reason.said())
}

/// It ends a message that says a column "holds no" this.
pub(crate) const fn wanted_value() -> Message<'static> {
    Message::plain("sql.wanted.value", "a value")
}

/// It ends a message that says a column "holds no" this.
pub(crate) const fn wanted_integer() -> Message<'static> {
    Message::plain("sql.wanted.integer", "an integer")
}

/// It ends a message that says a column "holds no" this. The type is one of the language the application is written in.
pub(crate) fn wanted_fits_a(type_: &str) -> Message<'_> {
    let english = format!("an integer that fits a {type_}");
    Message::new("sql.wanted.fits_a", english)
        .public("type", type_)
}

/// It ends a message that says a column "holds no" this. The type is one of the language the application is written in.
pub(crate) fn wanted_fits_an(type_: &str) -> Message<'_> {
    let english = format!("an integer that fits an {type_}");
    Message::new("sql.wanted.fits_an", english)
        .public("type", type_)
}

/// It ends a message that says a column "holds no" this.
pub(crate) const fn wanted_truth() -> Message<'static> {
    Message::plain("sql.wanted.truth", "1 or 0")
}

/// It ends a message that says a column "holds no" this.
pub(crate) const fn wanted_text() -> Message<'static> {
    Message::plain("sql.wanted.text", "text")
}

/// It ends a message that says a column "holds no" this.
pub(crate) const fn wanted_bytes() -> Message<'static> {
    Message::plain("sql.wanted.bytes", "bytes")
}

/// A cursor is a text a client sends back to be answered the next page.
pub(crate) const fn cursor_long() -> Message<'static> {
    Message::plain("sql.cursor.long", "the cursor is longer than a cursor is")
}

/// A cursor is a text a client sends back to be answered the next page.
pub(crate) const fn cursor_unreadable() -> Message<'static> {
    Message::plain("sql.cursor.unreadable", "the cursor is not one that was handed out")
}

/// A cursor is a text a client sends back to be answered the next page.
pub(crate) const fn cursor_forged() -> Message<'static> {
    Message::plain("sql.cursor.forged", "the cursor was changed, or was made for another query")
}

/// A cursor is a text a client sends back to be answered the next page.
pub(crate) const fn cursor_unfit() -> Message<'static> {
    Message::plain("sql.cursor.unfit", "the cursor's values are not those the query is ordered by")
}

/// A factory makes rows for a test.
pub(crate) fn seed_twice(column: &str) -> Message<'_> {
    let english = format!("the factory is given two columns `{column}`");
    Message::new("sql.seed.twice", english)
        .public("column", column)
}

/// A factory makes rows for a test.
pub(crate) fn seed_unknown(column: &str) -> Message<'_> {
    let english = format!("a value is set for `{column}`, and the factory has no such column");
    Message::new("sql.seed.unknown", english)
        .public("column", column)
}

/// A factory makes rows for a test. The reason is a message of its own.
pub(crate) fn seed_random(reason: &dyn Says) -> Message<'_> {
    let english = format!("the rows were not made: {reason}");
    Message::new("sql.seed.random", english)
        .public("reason", reason.said())
}

/// A factory makes rows for a test. The reason is one of the messages under `sql`.
pub(crate) fn seed_sql(reason: &dyn Says) -> Message<'_> {
    let english = format!("the rows were not kept: {reason}");
    Message::new("sql.seed.sql", english)
        .public("reason", reason.said())
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn set_version(most: impl Into<Whole>, version: impl Into<Whole>) -> Message<'static> {
    let most: Whole = most.into();
    let version: Whole = version.into();
    let english = format!("a migration's version is from 1 to {most}, and {version} is not");
    Message::new("sql.set.version", english)
        .public("most", most)
        .public("version", version)
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn set_twice(version: impl Into<Whole>) -> Message<'static> {
    let version: Whole = version.into();
    let english = format!("two migrations have the version {version}");
    Message::new("sql.set.twice", english)
        .public("version", version)
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn set_file(file: &str) -> Message<'_> {
    let english = format!("the file {file} is not named for a version and a name, as 0001_notes.sql is");
    Message::new("sql.set.file", english)
        .public("file", file)
}

/// A migration is a change to how the database is laid out, and each runs once, in order. A history is the name one list of migrations is kept under.
pub(crate) fn set_history(history: &str) -> Message<'_> {
    let english = format!("the application has a list of migrations of the history {history} already");
    Message::new("sql.set.history", english)
        .public("history", history)
}

/// A migration is a change to how the database is laid out, and each runs once, in order. `lunarlight_sql_migrations` is the name of a table, and the reason a message of the store's.
pub(crate) fn migration_layout(reason: &dyn Says) -> Message<'_> {
    let english = format!("the table lunarlight_sql_migrations could not be made: {reason}");
    Message::new("sql.migration.layout", english)
        .public("reason", reason.said())
}

/// A migration is a change to how the database is laid out, and each runs once, in order. A lease lets one runner of the migrations work at a time. The reason is a message of the store's.
pub(crate) fn migration_unreached(reason: &dyn Says) -> Message<'_> {
    let english = format!("the record of the migrations, or their lease, could not be read or written: {reason}");
    Message::new("sql.migration.unreached", english)
        .public("reason", reason.said())
}

/// A migration is a change to how the database is laid out, and each runs once, in order. `lunarlight_sql_migrations` is the name of a table.
pub(crate) const fn migration_foreign() -> Message<'static> {
    Message::plain("sql.migration.foreign", "the table lunarlight_sql_migrations holds a row that records no migration")
}

/// A lease lets one runner of the migrations work at a time. The holder is the name the other runner gave itself.
pub(crate) fn migration_busy(holder: &str) -> Message<'_> {
    let english = format!("the lease on these migrations is held by {holder}, and was not let go in the time given to wait");
    Message::new("sql.migration.busy", english)
        .private("holder", holder)
}

/// A lease lets one runner of the migrations work at a time.
pub(crate) const fn migration_busy_unnamed() -> Message<'static> {
    Message::plain("sql.migration.busy_unnamed", "the lease on these migrations was taken by another each time it was asked for, in the time given to wait")
}

/// A lease lets one runner of the migrations work at a time.
pub(crate) const fn migration_lease_foreign() -> Message<'static> {
    Message::plain("sql.migration.lease_foreign", "the lease's key holds something other than a lease")
}

/// A lease lets one runner of the migrations work at a time.
pub(crate) const fn migration_lease_lost() -> Message<'static> {
    Message::plain("sql.migration.lease_lost", "the lease on these migrations was taken over while they ran; those that ran are recorded")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn migration_changed(version: impl Into<Whole>, name: &str) -> Message<'_> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", was changed after it ran; add a migration in place of changing one that ran");
    Message::new("sql.migration.changed", english)
        .public("version", version)
        .private("name", name)
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn migration_unlisted(version: impl Into<Whole>, name: &str) -> Message<'_> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", ran, and this program does not list it; run the program that does");
    Message::new("sql.migration.unlisted", english)
        .public("version", version)
        .private("name", name)
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn migration_out_of_order(version: impl Into<Whole>, name: &str) -> Message<'_> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", has not run, and one after it has; give it a version after the last that ran, or tell the runner to run migrations out of order");
    Message::new("sql.migration.out_of_order", english)
        .public("version", version)
        .private("name", name)
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn migration_unfinished(version: impl Into<Whole>, name: &str) -> Message<'_> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", was begun and is not recorded as done; another runner may still be running it, and where none is, look at what it left, and repair it as undone or done");
    Message::new("sql.migration.unfinished", english)
        .public("version", version)
        .private("name", name)
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn migration_moved(version: impl Into<Whole>, name: &str) -> Message<'_> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", ran to its end while its record was let go of, as a repair does, so nothing records that it ran; take back what it changed before the migrations run again");
    Message::new("sql.migration.moved", english)
        .public("version", version)
        .private("name", name)
}

/// A migration is a change to how the database is laid out, and each runs once, in order. A transaction is a group of changes that are all kept, or none.
pub(crate) fn migration_control(version: impl Into<Whole>, name: &str) -> Message<'_> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", begins or ends a transaction; each migration runs in the one its runner gives it");
    Message::new("sql.migration.control", english)
        .public("version", version)
        .private("name", name)
}

/// A migration is a change to how the database is laid out, and each runs once, in order. The reason is a message of the store's.
pub(crate) fn migration_failed_undone<'m>(version: impl Into<Whole>, name: &'m str, reason: &'m dyn Says) -> Message<'m> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", failed, and nothing of it was kept: {reason}");
    Message::new("sql.migration.failed_undone", english)
        .public("version", version)
        .private("name", name)
        .public("reason", reason.said())
}

/// A migration is a change to how the database is laid out, and each runs once, in order. The reason is a message of the store's.
pub(crate) fn migration_failed_begun<'m>(version: impl Into<Whole>, name: &'m str, reason: &'m dyn Says) -> Message<'m> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", failed, and what it changed before may be kept; it is recorded as begun: {reason}");
    Message::new("sql.migration.failed_begun", english)
        .public("version", version)
        .private("name", name)
        .public("reason", reason.said())
}

/// A migration is a change to how the database is laid out, and each runs once, in order. The reason is the store's message of why it failed, and the read the store's message of why the record of the migrations could not be read after.
pub(crate) fn migration_failed_unknown<'m>(version: impl Into<Whole>, name: &'m str, reason: &'m dyn Says, read: &'m dyn Says) -> Message<'m> {
    let version: Whole = version.into();
    let english = format!("migration {version}, \"{name}\", failed: {reason}; whether it was kept is not known, as the record of the migrations could not be read after: {read}");
    Message::new("sql.migration.failed_unknown", english)
        .public("version", version)
        .private("name", name)
        .public("reason", reason.said())
        .public("read", read.said())
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
pub(crate) fn migration_missing(version: impl Into<Whole>) -> Message<'static> {
    let version: Whole = version.into();
    let english = format!("the list has no migration {version}");
    Message::new("sql.migration.missing", english)
        .public("version", version)
}

/// A statement is what the application asks its database, and a parameter, written $1, stands in it for a value.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unagreed() -> Sentence<'static> {
    Sentence::plain("sql.explained.unagreed", "Nothing was done: the application and its database do not agree.")
}

/// A factory makes rows for a test.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unseeded() -> Sentence<'static> {
    Sentence::plain("sql.explained.unseeded", "No row was made, and none was kept.")
}

/// A cursor is a text a client sends back to be answered the next page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unpaged() -> Sentence<'static> {
    Sentence::plain("sql.explained.unpaged", "No page was read.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unmigrated() -> Sentence<'static> {
    Sentence::plain("sql.explained.unmigrated", "The application does not start, so it serves nothing.")
}

/// A statement is what the application asks its database, and a parameter, written $1, stands in it for a value.
#[cfg(feature = "problem")]
pub(crate) const fn explained_values_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.values.what", "A statement and the values given for it do not agree.")
}

/// A statement is what the application asks its database, and a parameter, written $1, stands in it for a value.
#[cfg(feature = "problem")]
pub(crate) const fn explained_values_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.values.todo", "Give one value for each parameter the statement names, in its order.")
}

/// A row is what a database answers, a value in each column.
#[cfg(feature = "problem")]
pub(crate) const fn explained_row_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.row.what", "A row is not what the application reads it as.")
}

/// A row is what a database answers, a value in each column.
#[cfg(feature = "problem")]
pub(crate) const fn explained_row_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.row.todo", "Read each row as the columns the statement selects, each as the type it holds.")
}

/// A row is what a database answers, a value in each column.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unnamed_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.unnamed.what", "The database named no column of the rows it answered.")
}

/// A row is what a database answers, a value in each column.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unnamed_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.unnamed.todo", "Read the rows by the order of their columns, or have the answer name them.")
}

/// A row is what a database answers, a value in each column.
#[cfg(feature = "problem")]
pub(crate) const fn explained_twice_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.twice.what", "A statement answers two columns of one name, and a row is read by it.")
}

/// A row is what a database answers, a value in each column. `AS` is the word that names a column.
#[cfg(feature = "problem")]
pub(crate) const fn explained_twice_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.twice.todo", "Give one of the two columns another name with `AS`.")
}

/// A row is what a database answers, a value in each column.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rows_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.rows.what", "A statement answered another number of rows than the application asked for.")
}

/// A row is what a database answers, a value in each column.
#[cfg(feature = "problem")]
pub(crate) const fn explained_rows_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.rows.todo", "Ask for as many rows as the statement can answer, as the detail says.")
}

/// A cursor is a text a client sends back to be answered the next page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cursor_foreign() -> Sentence<'static> {
    Sentence::plain("sql.explained.cursor.foreign", "The cursor a page was asked for by is not one the application handed out.")
}

/// A cursor is a text a client sends back to be answered the next page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cursor_unfit() -> Sentence<'static> {
    Sentence::plain("sql.explained.cursor.unfit", "The cursor a page was asked for by is of another order of the rows.")
}

/// A cursor is a text a client sends back to be answered the next page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_cursor_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.cursor.todo", "Ask for the first page, and page on by the cursor each answer carries.")
}

/// A factory makes rows for a test.
#[cfg(feature = "problem")]
pub(crate) const fn explained_factory_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.factory.what", "A factory's columns are not those its rows are made of.")
}

/// A factory makes rows for a test.
#[cfg(feature = "problem")]
pub(crate) const fn explained_factory_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.factory.todo", "Give the factory each column once, and set values for columns it has.")
}

/// A factory makes rows for a test.
#[cfg(feature = "problem")]
pub(crate) const fn explained_random_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.random.what", "The source of random bytes gave none for a factory's rows.")
}

/// A factory makes rows for a test. A seeded source gives the same bytes each time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_random_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.random.todo", "Hand the factory a source that has bytes: a seeded one, in a test.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_list_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.list.what", "The program's list of migrations is not one.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_list_version() -> Sentence<'static> {
    Sentence::plain("sql.explained.list.version", "Give each migration a version from 1 up.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_list_twice() -> Sentence<'static> {
    Sentence::plain("sql.explained.list.twice", "Give each migration a version of its own.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_list_file() -> Sentence<'static> {
    Sentence::plain("sql.explained.list.file", "Name each migration's file for its version and its name, as `0001_notes.sql`.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order. A history is the name one list of migrations is kept under.
#[cfg(feature = "problem")]
pub(crate) const fn explained_history_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.history.what", "The program gives the application two lists of migrations of one history.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order. A history is the name one list of migrations is kept under.
#[cfg(feature = "problem")]
pub(crate) const fn explained_history_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.history.todo", "Give each list of migrations a history of its own.")
}

/// A lease lets one runner of the migrations work at a time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_busy_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.busy.what", "Another runner held the migrations' lease for longer than this one waits.")
}

/// A lease lets one runner of the migrations work at a time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_busy_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.busy.todo", "Start it again once the other has finished, or give it more patience.")
}

/// A lease lets one runner of the migrations work at a time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lease_foreign_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.lease_foreign.what", "The migrations' lease is kept where something else is.")
}

/// A lease lets one runner of the migrations work at a time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lease_foreign_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.lease_foreign.todo", "Keep the leases under a key of their own.")
}

/// A lease lets one runner of the migrations work at a time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lease_lost_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.lease_lost.what", "The migrations' lease was taken over while they ran.")
}

/// A lease lets one runner of the migrations work at a time.
#[cfg(feature = "problem")]
pub(crate) const fn explained_lease_lost_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.lease_lost.todo", "Start it again, each lease living longer than the longest migration runs.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_failed_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.failed.what", "A migration failed.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_failed_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.failed.todo", "Mend it as the detail says, repair it where it is begun, and start again.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfinished_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.unfinished.what", "A migration was begun and is not recorded as done: it stopped halfway, or another runner is still running it.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_unfinished_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.unfinished.todo", "Make sure no runner is still running it, then look at what it left, and repair it as undone or done.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_moved_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.moved.what", "A migration ran, and its record was let go of while it did.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_moved_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.moved.todo", "Take back what it changed before the migrations run again, and repair a migration only once no runner runs it.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.foreign.what", "The record of the migrations that ran holds a row that is not one.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_foreign_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.foreign.todo", "Check that this is the right database, and give the program one of its own.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_others_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.others.what", "The migrations that ran are not the program's.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_others_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.others.todo", "Run the program whose migrations ran, or mend the list as the detail says.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order. A transaction is a group of changes that are all kept, or none.
#[cfg(feature = "problem")]
pub(crate) const fn explained_control_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.control.what", "A migration begins or ends a transaction of its own.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order. A transaction is a group of changes that are all kept, or none.
#[cfg(feature = "problem")]
pub(crate) const fn explained_control_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.control.todo", "Take out its own transaction's statements: it runs in its runner's.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_what() -> Sentence<'static> {
    Sentence::plain("sql.explained.missing.what", "A repair names a migration the program does not list.")
}

/// A migration is a change to how the database is laid out, and each runs once, in order.
#[cfg(feature = "problem")]
pub(crate) const fn explained_missing_todo() -> Sentence<'static> {
    Sentence::plain("sql.explained.missing.todo", "Name the version of a migration the program lists.")
}
