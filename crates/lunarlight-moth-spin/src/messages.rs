//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-check messages --write`, and never by hand: a test
//! fails where the two differ.

use lunarlight_said::Message;

/// It ends a message that says a setting "is not" this. An option is what follows the question mark of an address.
pub(crate) const fn expects_database() -> Message<'static> {
    Message::plain("moth_spin.expects.database", "a database's address, such as postgres://app@db/app or sqlite:default, with no options after a SQLite one")
}
