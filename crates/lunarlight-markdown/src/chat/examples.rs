//! Example profiles, one of each kind of markup, for the tests and the
//! fuzz targets. None of them is any target's own: each is what a caller
//! might describe for a target of its kind.

use super::{Escape, Fences, Heading, Links, Profile};

/// A Markdown dialect: backslashes, links in angle brackets after their
/// text, headings of up to three hashes, labelled fences.
pub(crate) fn backslash() -> Profile {
    Profile::new(Escape::Backslash, Links::Bracketed)
        .heading(Heading::Hashes(3))
        .emphasis("*")
        .strong("**")
        .strike("~~")
        .fences(Fences::Labelled)
}

/// A markup whose links and mentions are written in angle brackets:
/// entities, piped links, strong text for a heading, bare fences, a bullet
/// that is no list marker, and no sigil in text.
pub(crate) fn piped() -> Profile {
    Profile::new(Escape::Entities, Links::Piped)
        .heading(Heading::Wrapped("*".to_owned()))
        .emphasis("_")
        .strong("*")
        .strike("~")
        .fences(Fences::Bare)
        .bullet("\u{2022} ")
        .sigils(&[])
}

/// Plain text, which a target shows as it is but for its mentions, tags and
/// addresses.
pub(crate) fn plain() -> Profile {
    Profile::new(Escape::Neutral, Links::Spelled)
}

/// Plain text with HTML beside it, on a target that reads a link to
/// `https://mention.example/` as a mention.
pub(crate) fn html() -> Profile {
    plain().html().mentions("https://mention.example/")
}

/// A Markdown dialect that shows each link's target as the link's text:
/// backslashes, strong text for a heading, no struck text and no fences.
pub(crate) fn shown() -> Profile {
    Profile::new(Escape::Backslash, Links::Shown)
        .heading(Heading::Wrapped("**".to_owned()))
        .emphasis("_")
        .strong("**")
}

/// Every example.
pub(crate) fn all() -> [Profile; 5] {
    [backslash(), piped(), plain(), html(), shown()]
}

/// A step of xorshift, for the tests that try many texts: the same texts on
/// every run, so a failure names a text that fails again.
pub(crate) fn next(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed >> 16
}
