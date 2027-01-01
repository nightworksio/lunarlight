//! What a claim file says.

use std::fmt;
use std::time::Duration;

use lunarlight_said::Message;

use crate::fence::decimal;
use crate::messages;

/// The first line of every claim file, which tells one from anything else
/// kept at its name, and its version from a later one.
const MARK: &str = "lunarlight-claim 1";

/// What stands for the presence of a holder no host can be asked after.
const NOBODY: &str = "-";

/// A claim that is held.
const HELD: &str = "held";

/// A claim its holder let go of.
const FREE: &str = "free";

/// The most bytes a claim file holds.
pub const MOST_RECORD_BYTES: usize = 1024;

/// The most bytes the name of a holder holds.
pub const MOST_HOLDER_BYTES: usize = 256;

/// The most bytes the name of a presence holds.
pub const MOST_PRESENCE_BYTES: usize = 512;

/// What a claim file says: who holds the claim, how to ask after them, how
/// long they may be silent, and how often they were heard.
///
/// It is text, a value to a line, so whoever looks for what holds up a job
/// reads it with no program:
///
/// ```
/// use lunarlight_claim::Record;
///
/// let written = "lunarlight-claim 1\n\
///     state held\n\
///     beat 12\n\
///     lifetime-ms 30000\n\
///     presence web-1/3f9a\n\
///     holder the nightly import\n";
/// let record = Record::read(written.as_bytes())?;
/// assert_eq!(record.holder(), "the nightly import");
/// assert_eq!(record.to_string(), written);
/// # Ok::<(), lunarlight_claim::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    free: bool,
    beat: u64,
    lifetime_ms: u64,
    presence: Option<String>,
    holder: String,
}

impl Record {
    /// What `holder` writes as it takes a claim: it renews within
    /// `lifetime`, and `presence` is how its host is asked after it.
    pub(crate) fn taken(holder: &str, lifetime_ms: u64, presence: Option<&str>) -> Self {
        Self {
            free: false,
            beat: 0,
            lifetime_ms,
            presence: presence.map(str::to_owned),
            holder: holder.to_owned(),
        }
    }

    /// The same, heard once more.
    pub(crate) fn renewed(&self) -> Self {
        Self {
            // No holder renews `u64::MAX` times; past it, the beat stays.
            beat: self.beat.saturating_add(1),
            ..self.clone()
        }
    }

    /// The same, let go of.
    pub(crate) fn released(&self) -> Self {
        Self {
            free: true,
            ..self.clone()
        }
    }

    /// Whether it is by the holder `other` is by, however often either was
    /// heard.
    pub(crate) fn is_of(&self, other: &Self) -> bool {
        let beat = other.beat;
        Self {
            beat,
            ..self.clone()
        } == *other
    }

    /// Reads what a claim file holds.
    ///
    /// # Errors
    ///
    /// [`Error::TooLong`] past [`MOST_RECORD_BYTES`], before any of it is
    /// read, [`Error::NotAClaim`] where the first line is not a claim's,
    /// and [`Error::Malformed`] where a value is not there, or not as this
    /// crate writes it.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MOST_RECORD_BYTES {
            return Err(Error::TooLong);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| Error::NotAClaim)?;
        let rest = text
            .strip_prefix(MARK)
            .and_then(|rest| rest.strip_prefix('\n'))
            .ok_or(Error::NotAClaim)?;
        let mut lines = Lines(rest);
        let free = lines.take("state", |state| match state {
            HELD => Some(false),
            FREE => Some(true),
            _ => None,
        })?;
        let beat = lines.take("beat", decimal)?;
        let lifetime_ms = lines.take("lifetime-ms", |text| {
            decimal(text).filter(|lifetime| *lifetime > 0)
        })?;
        let presence = lines.take("presence", |name| match name {
            NOBODY => Some(None),
            name => is_presence(name).then(|| Some(name.to_owned())),
        })?;
        let holder = lines.take("holder", |name| is_holder(name).then(|| name.to_owned()))?;
        if !lines.0.is_empty() {
            return Err(Error::Malformed { value: "end" });
        }
        Ok(Self {
            free,
            beat,
            lifetime_ms,
            presence,
            holder,
        })
    }

    /// Whether `bytes`, which are no record, are what is left of one: nothing,
    /// or the beginning of a claim's file, cut anywhere, with the NULs after it
    /// that a disk fills a file with whose bytes it lost. Anything else is
    /// another's file.
    pub(crate) fn is_cut(mut bytes: &[u8]) -> bool {
        while let Some(rest) = bytes.strip_suffix(b"\0") {
            bytes = rest;
        }
        let begins = MARK.as_bytes();
        begins.starts_with(bytes)
            || bytes
                .strip_prefix(begins)
                .is_some_and(|rest| rest.starts_with(b"\n"))
    }

    /// Whether its holder let it go.
    #[must_use]
    pub const fn is_free(&self) -> bool {
        self.free
    }

    /// How often its holder renewed it.
    #[must_use]
    pub const fn beat(&self) -> u64 {
        self.beat
    }

    /// How long its holder may go without renewing it.
    #[must_use]
    pub const fn lifetime(&self) -> Duration {
        Duration::from_millis(self.lifetime_ms)
    }

    /// How its host is asked whether its holder lives, where it can be.
    #[must_use]
    pub fn presence(&self) -> Option<&str> {
        self.presence.as_deref()
    }

    /// Who holds it, or held it last, in the holder's own words.
    #[must_use]
    pub fn holder(&self) -> &str {
        &self.holder
    }
}

impl fmt::Display for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let state = if self.free { FREE } else { HELD };
        writeln!(f, "{MARK}")?;
        writeln!(f, "state {state}")?;
        writeln!(f, "beat {}", self.beat)?;
        writeln!(f, "lifetime-ms {}", self.lifetime_ms)?;
        writeln!(f, "presence {}", self.presence().unwrap_or(NOBODY))?;
        writeln!(f, "holder {}", self.holder)
    }
}

/// The lines not read yet, each a value after its name and a space.
struct Lines<'t>(&'t str);

impl Lines<'_> {
    /// The value called `name`, which is on the next line, as `read` reads
    /// it.
    fn take<T>(
        &mut self,
        name: &'static str,
        read: impl FnOnce(&str) -> Option<T>,
    ) -> Result<T, Error> {
        let (line, rest) = self
            .0
            .split_once('\n')
            .ok_or(Error::Malformed { value: name })?;
        self.0 = rest;
        line.strip_prefix(name)
            .and_then(|value| value.strip_prefix(' '))
            .and_then(read)
            .ok_or(Error::Malformed { value: name })
    }
}

/// Whether `name` is one a holder goes by: a text of one line, and not a
/// long one.
pub(crate) fn is_holder(name: &str) -> bool {
    is_line(name, MOST_HOLDER_BYTES)
}

/// Whether `name` is one a host is asked by.
pub(crate) fn is_presence(name: &str) -> bool {
    name != NOBODY && is_line(name, MOST_PRESENCE_BYTES)
}

fn is_line(text: &str, most: usize) -> bool {
    !text.is_empty() && text.len() <= most && !text.chars().any(char::is_control)
}

/// Why the bytes of a file are not a claim.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// There are more than [`MOST_RECORD_BYTES`].
    TooLong,
    /// The first line is not the one every claim begins with, or the bytes
    /// are no text.
    NotAClaim,
    /// A value is not there, or not as a claim has it.
    Malformed {
        /// The value's name, or `end` where the file goes on after the last.
        value: &'static str,
    },
}

impl Error {
    /// Its kind, in `snake_case`: `too_long`, `not_a_claim` or `malformed`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::NotAClaim => "not_a_claim",
            Self::Malformed { .. } => "malformed",
        }
    }
}

impl Error {
    fn message(&self) -> Message<'static> {
        match self {
            Self::TooLong => messages::record_too_long(MOST_RECORD_BYTES),
            Self::NotAClaim => messages::record_not_a_claim(),
            Self::Malformed { value } => messages::record_malformed(value),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
