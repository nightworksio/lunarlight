//! How much of a request's body is asked of the host at once.

use lunarlight_moth::Taken;

/// The most of a body that is asked of the host at once.
pub(crate) const PART: u64 = 1 << 16;

/// How many bytes to ask the host for next, where `taken` reads any more:
/// a part at a time, and no more than it reads in all, which is one byte
/// past the application's limit at most (`App::taken`).
pub(crate) fn asked(taken: &Taken) -> Option<u64> {
    let wanted = taken.wanted()?;
    Some(u64::try_from(wanted).map_or(PART, |wanted| wanted.min(PART)))
}

#[cfg(test)]
mod tests;
