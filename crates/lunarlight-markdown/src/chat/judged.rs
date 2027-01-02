//! Testkit's oracle of whether a message is inert, as the crate's own unit
//! tests ask it.
//!
//! Cargo builds the crate a second time for its unit tests, and the
//! `Profile` and `Message` there are other types than those the oracle's
//! `check` takes. So the oracle is told the message as its text and the
//! profile as the plain values of a `Reading`, with the crate's own reading
//! of a character reference and of a target's escapes.

use lunarlight_testkit::inert::{Escaping, Reading, judge, judge_literal};

use super::{Escape, Links, Message, Profile, starts_a_reference};

/// What a target of `profile`'s kind reads of what it wrote.
fn reading<'a>(profile: &Profile<'a>) -> Reading<'a> {
    Reading {
        escape: match profile.escape() {
            Escape::Backslash => Escaping::Backslash,
            Escape::Entities => Escaping::Entities,
            Escape::Neutral => Escaping::Neutral,
        },
        shown_links: profile.links() == Links::Shown,
        html: profile.writes_html(),
        sigils: profile.broken_sigils(),
        targets_as_written: profile.keeps_targets_as_written(),
        mention_prefixes: profile.mention_prefixes(),
        references: starts_a_reference,
        unescaped: crate::unescaped,
    }
}

/// Whether `message`, written for `profile`, is inert, as testkit's
/// `inert::check` judges it.
pub(crate) fn check(message: &Message, profile: &Profile) -> Result<(), String> {
    judge(message.body(), message.html(), &reading(profile))
}

/// Whether `message`, a text `profile` wrote literally, reads as nothing but
/// its letters, as testkit's `inert::check_literal` judges it.
pub(crate) fn check_literal(message: &Message, profile: &Profile) -> Result<(), String> {
    judge_literal(message.body(), message.html(), &reading(profile))
}
