//! What a Matrix inbox takes for a command, where its caller says more of
//! it than its prefix.

use super::matrix::{MOST_TRANSACTION_BYTES, Own};
use super::{Inbox, MOST_PREFIX_BYTES, Taking, user_id};
use crate::error::{Error, Kind};
use crate::vendor::Vendor;

/// How a Matrix inbox reads commands: how long its prefix may be, how long
/// a transaction it reads, and whether a command may have a blank before
/// its prefix.
///
/// ```
/// use lunarlight_chat::{CommandRules, Inbox};
///
/// let rules = CommandRules::new()
///     .transaction_bytes(1024 * 1024)
///     .after_blanks();
/// let inbox = Inbox::matrix_with("!deploy", "@bot:example.org", rules)?;
/// assert_eq!(inbox.most_bytes(), 1024 * 1024);
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CommandRules {
    prefix: usize,
    transaction: usize,
    blanks: bool,
}

impl CommandRules {
    /// A prefix of at most [`MOST_PREFIX_BYTES`] and a transaction of at
    /// most [`MOST_TRANSACTION_BYTES`], a command beginning with its prefix.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            prefix: MOST_PREFIX_BYTES,
            transaction: MOST_TRANSACTION_BYTES,
            blanks: false,
        }
    }

    /// The same, for a prefix of at most `bytes`, counted in UTF-8: one
    /// past ASCII is as long as its bytes are.
    #[must_use]
    pub const fn prefix_bytes(self, bytes: usize) -> Self {
        Self {
            prefix: bytes,
            ..self
        }
    }

    /// The same, reading a transaction of at most `bytes`, which is then
    /// what [`Inbox::most_bytes`] answers.
    ///
    /// A homeserver sends a transaction that is refused again as it was, and
    /// nothing after it until it is taken, so one longer than `bytes` stops
    /// every command for good. A caller sets less where its homeserver
    /// sends less, and more at the cost of the memory it takes.
    #[must_use]
    pub const fn transaction_bytes(self, bytes: usize) -> Self {
        Self {
            transaction: bytes,
            ..self
        }
    }

    /// The same, taking a command whose prefix has white space before it, as
    /// a message typed or pasted in haste has: any Unicode calls white space,
    /// a blank, a line end, a tab or a no-break space. Without this a
    /// command begins with its prefix. White space of any of these kinds
    /// stands between the prefix and the word after it, with this and
    /// without.
    #[must_use]
    pub const fn after_blanks(self) -> Self {
        Self {
            blanks: true,
            ..self
        }
    }

    /// The most bytes of a transaction.
    pub(super) const fn most_transaction(self) -> usize {
        self.transaction
    }

    /// The word a command begins with under these rules.
    pub(super) const fn word(self, prefix: &str) -> Word<'_> {
        Word {
            prefix,
            blanks: self.blanks,
        }
    }
}

impl Default for CommandRules {
    fn default() -> Self {
        Self::new()
    }
}

/// The word a command begins with, and what may stand before it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Word<'a> {
    prefix: &'a str,
    blanks: bool,
}

impl<'a> Word<'a> {
    /// The word itself.
    pub(super) const fn prefix(self) -> &'a str {
        self.prefix
    }

    /// What follows the word in `body`, where that is a command: nothing,
    /// or white space and the rest.
    pub(super) fn rest(self, body: &str) -> Option<&str> {
        let body = if self.blanks { body.trim_start() } else { body };
        body.strip_prefix(self.prefix)
            .filter(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
    }
}

impl Inbox {
    /// The messages a homeserver pushes that begin with the word `prefix`,
    /// from anyone but the service's own user `own`, as
    /// [`matrix`](Self::matrix) takes them, read as `rules` say.
    ///
    /// # Errors
    ///
    /// As [`matrix`](Self::matrix), a prefix held to the length of `rules`.
    pub fn matrix_with(prefix: &str, own: &str, rules: CommandRules) -> Result<Self, Error> {
        let inbox = Self::matrix_of(prefix, Own::Id(own.to_owned()), rules)?;
        if !user_id(own) {
            return Err(Error::of(Kind::BadId, Vendor::Matrix));
        }
        Ok(inbox)
    }

    /// The Matrix messages that begin with the word `prefix`, from anyone
    /// but `own`, read as `rules` say.
    pub(super) fn matrix_of(prefix: &str, own: Own, rules: CommandRules) -> Result<Self, Error> {
        let word = (1..=rules.prefix).contains(&prefix.len())
            && !prefix
                .chars()
                .any(|letter| letter.is_whitespace() || letter.is_control());
        if !word {
            return Err(Error::of(Kind::BadCommand, Vendor::Matrix));
        }
        let prefix = prefix.to_owned();
        Ok(Self {
            taking: Taking::Matrix { prefix, own, rules },
            key: None,
        })
    }
}

#[cfg(test)]
mod tests;
