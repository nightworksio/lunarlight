//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

/// It ends a message that says a setting "is not" this. A network is a range of addresses, and the list names whose word the server takes.
pub(crate) const fn expects_networks() -> Message<'static> {
    Message::plain("moth_tokio.expects.networks", "a list of addresses and networks, such as 10.0.0.0/8, 192.0.2.1, and none that is every address")
}

/// It ends a message that says a setting "is not" this. The two names are headers of a request, and are not translated.
pub(crate) const fn expects_header() -> Message<'static> {
    Message::plain("moth_tokio.expects.header", "Forwarded or X-Forwarded-For")
}

/// It ends a message that says a setting "is not" this. An option is what follows the question mark of an address.
#[cfg(feature = "host")]
pub(crate) const fn database_expects() -> Message<'static> {
    Message::plain("moth_tokio.database.expects", "a database's address, such as postgres://app@db/app, sqlite:data/app.db or sqlite::memory:, with no options after a SQLite one")
}
