//! How much of a request's body is asked of the host at once.

use lunarlight_moth::{Taken, Unread};

/// The most of a body that is asked of the host at once.
pub(crate) const MOST_PART: u64 = 1 << 16;

/// How many bytes to ask the host for next, where `taken` reads any more:
/// a part at a time, and no more than it reads in all, which is one byte
/// past the application's limit at most (`App::taken`).
pub(crate) fn asked(taken: &Taken) -> Option<u64> {
    let wanted = taken.wanted()?;
    Some(u64::try_from(wanted).map_or(MOST_PART, |wanted| wanted.min(MOST_PART)))
}

/// `part` of a body, where it holds any of it: a stream may say it is ready
/// and hand over nothing.
pub(crate) fn any(part: Vec<u8>) -> Option<Vec<u8>> {
    (!part.is_empty()).then_some(part)
}

/// What became of a body that is `unread`, as a line of the log says it.
pub(crate) const fn went(unread: Unread) -> &'static str {
    match unread {
        Unread::Late => "did not arrive in time",
        _ => "broke off",
    }
}

#[cfg(test)]
mod tests;
