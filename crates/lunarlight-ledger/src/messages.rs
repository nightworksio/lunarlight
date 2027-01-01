//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::Sentence;

/// A scheduled job is work a program runs at set times, and the table is where it keeps which it ran.
pub(crate) const fn error_layout() -> Sentence<'static> {
    Sentence::plain("ledger.error.layout", "the table of the scheduled jobs could not be made")
}

/// A scheduled job is work a program runs at set times, and the table is where it keeps which it ran.
pub(crate) const fn error_store() -> Sentence<'static> {
    Sentence::plain("ledger.error.store", "the table of the scheduled jobs could not be read or written")
}

/// A scheduled job is work a program runs at set times, and the table is where it keeps which it ran.
pub(crate) const fn error_row() -> Sentence<'static> {
    Sentence::plain("ledger.error.row", "the table of the scheduled jobs holds a row of no job")
}

/// A wake is a time a job is asked to run at, beside those of its schedule. The ledger is the table that keeps them.
pub(crate) const fn error_full() -> Sentence<'static> {
    Sentence::plain("ledger.error.full", "the job has as many wakes as the ledger holds of one")
}

/// A scheduled job is work a program runs at set times, and the table is where it keeps which it ran.
#[cfg(feature = "problem")]
pub(crate) const fn explained_layout_what() -> Sentence<'static> {
    Sentence::plain("ledger.explained.layout.what", "The tables of the scheduled jobs could not be made.")
}

/// A scheduled job is work a program runs at set times, and the table is where it keeps which it ran. To claim a run is to take it, so that no other process runs it too.
#[cfg(feature = "problem")]
pub(crate) const fn explained_layout_means() -> Sentence<'static> {
    Sentence::plain("ledger.explained.layout.means", "No job is claimed until they are, so none runs on its schedule.")
}

/// The detail is the database's own account of what went wrong.
#[cfg(feature = "problem")]
pub(crate) const fn explained_layout_todo() -> Sentence<'static> {
    Sentence::plain("ledger.explained.layout.todo", "Let the program make tables in its database, as the detail says what it refused, then start it again.")
}

/// A scheduled job is work a program runs at set times, and the table is where it keeps which it ran.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_what() -> Sentence<'static> {
    Sentence::plain("ledger.explained.store.what", "The tables of the scheduled jobs could not be read or written.")
}

/// A scheduled job is work a program runs at set times, and the table is where it keeps which it ran. To claim a run is to take it, so that no other process runs it too. A wake is a time a job is asked to run at, beside those of its schedule.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_means() -> Sentence<'static> {
    Sentence::plain("ledger.explained.store.means", "No run was claimed, so a job that is due stays due; a wake that was asked for may not be kept.")
}

/// The database is the one the program keeps its jobs in.
#[cfg(feature = "problem")]
pub(crate) const fn explained_store_todo() -> Sentence<'static> {
    Sentence::plain("ledger.explained.store.todo", "Check that the database answers, then try again.")
}

/// A scheduled job is work a program runs at set times, and the table is where it keeps which it ran.
#[cfg(feature = "problem")]
pub(crate) const fn explained_row_what() -> Sentence<'static> {
    Sentence::plain("ledger.explained.row.what", "The table of the scheduled jobs holds a row with no time in it.")
}

/// The row is one of the table a program keeps in it which jobs it ran.
#[cfg(feature = "problem")]
pub(crate) const fn explained_row_means() -> Sentence<'static> {
    Sentence::plain("ledger.explained.row.means", "The job it names does not run, and every other job does.")
}

/// `lunarlight_cron` is the name of a table, and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_row_todo() -> Sentence<'static> {
    Sentence::plain("ledger.explained.row.todo", "Take the job's row out of `lunarlight_cron`: the job is then written in anew, and runs from its next time on.")
}

/// A wake is a time a job is asked to run at, beside those of its schedule.
#[cfg(feature = "problem")]
pub(crate) const fn explained_full_what() -> Sentence<'static> {
    Sentence::plain("ledger.explained.full.what", "The job waits for as many wakes as are kept of one.")
}

/// A wake is a time a job is asked to run at, beside those of its schedule.
#[cfg(feature = "problem")]
pub(crate) const fn explained_full_means() -> Sentence<'static> {
    Sentence::plain("ledger.explained.full.means", "It is not woken for this time, and the wakes it has stay as they are.")
}

/// A wake is a time a job is asked to run at, beside those of its schedule.
#[cfg(feature = "problem")]
pub(crate) const fn explained_full_todo() -> Sentence<'static> {
    Sentence::plain("ledger.explained.full.todo", "Keep the times in a table of your own, and wake the job for the soonest of them alone.")
}
