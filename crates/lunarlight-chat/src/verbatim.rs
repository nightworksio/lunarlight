//! A post's words as they stand, for a target that reads no markup of this
//! crate's choosing.
//!
//! An Apprise API that is told no format passes a notice on untouched, so a
//! backslash this crate wrote before a mark would be read by whoever the
//! notice reaches. A target reached at [an address](Target::apprise_at) is
//! therefore sent the text, the link and the footer as the caller wrote
//! them, and where its limits cut a text, every byte of it is in one part
//! or the next.

use lunarlight_lines::graphemes_within;
use lunarlight_markdown::chat::{Message, Part, Profile, longest};

use crate::error::{Error, Kind};
use crate::target::{Target, Way};
use crate::vendor::Vendor;

impl Target {
    /// Whether it is sent a post's words as they stand: an Apprise API at
    /// the address the caller gave.
    pub(crate) const fn verbatim(&self) -> bool {
        matches!(
            (&self.way, self.vendor),
            (Way::Webhook { .. }, Vendor::Apprise)
        )
    }

    /// `markdown` in the markup `profile` writes, or as it stands where the
    /// target is sent it so.
    ///
    /// # Errors
    ///
    /// As [`Profile::convert`].
    pub(crate) fn converted(
        &self,
        profile: &Profile<'_>,
        markdown: &str,
    ) -> Result<Message, lunarlight_markdown::Error> {
        if self.verbatim() {
            Ok(as_it_stands(markdown))
        } else {
            profile.convert(markdown)
        }
    }
}

/// `text` as a message that says it and nothing else.
pub(crate) fn as_it_stands(text: &str) -> Message {
    Message::from_parts(text.to_owned(), None)
}

/// `text` cut into parts `fits` holds for, one at least, that together are
/// `text`. Each holds as much as it may, and where more follows it ends
/// after its last line end, else after its last white space, else after a
/// grapheme.
///
/// # Errors
///
/// [`Kind::TooNarrow`] of `vendor` where a part has no room for a grapheme.
pub(crate) fn cut(
    text: &str,
    vendor: Vendor,
    fits: impl Fn(&Message, Part) -> bool,
) -> Result<Vec<Message>, Error> {
    let mut parts = Vec::new();
    let mut left = text;
    while !left.is_empty() {
        let part = if parts.is_empty() {
            Part::First
        } else {
            Part::Later
        };
        let held = |count: usize| graphemes_within(left, count, |_| 1);
        // A text has no more graphemes than bytes, and one asked for more
        // than it has is given whole.
        let count = longest(left.len(), &|count| fits(&as_it_stands(held(count)), part));
        let piece = held(count);
        if piece.is_empty() {
            return Err(Error::of(Kind::TooNarrow, vendor));
        }
        let (piece, rest) = if piece.len() == left.len() {
            (left, "")
        } else {
            left.split_at_checked(ended(piece)).unwrap_or((left, ""))
        };
        parts.push(as_it_stands(piece));
        left = rest;
    }
    if parts.is_empty() {
        parts.push(as_it_stands(""));
    }
    Ok(parts)
}

/// Where `piece`, which more follows, is best ended: after its last line
/// end, else after its last white space, else where it ends.
fn ended(piece: &str) -> usize {
    let after = |found: fn(char) -> bool| {
        piece
            .char_indices()
            .rev()
            .find(|(_, each)| found(*each))
            .map(|(at, each)| at.saturating_add(each.len_utf8()))
    };
    after(|each| each == '\n')
        .or_else(|| after(char::is_whitespace))
        .unwrap_or(piece.len())
}

#[cfg(test)]
mod tests;
