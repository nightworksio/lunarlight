//! Markdown written in the markup a chat target reads, and cut into
//! messages that each fit it.
//!
//! A target is described by its caller as a [`Profile`]: how it escapes
//! text, how it writes a link, a heading, emphasis and code, whether it
//! reads HTML beside a plain body, which characters start a mention on it,
//! and how long one message may be. [`Profile::convert`] writes Markdown
//! in that markup, [`Profile::literal`] writes a text that is to be shown
//! as it is, and [`Profile::chunk`] cuts a long text into messages, each
//! measured as it is written, or, with [`Profile::chunk_fitting`], as the
//! caller's own test measures it. A piece it never cuts, a grapheme or a
//! link, that no part holds is refused, or cut after all where the
//! profile's [`LastResort`] says so.
//!
//! A caller that has to send something whatever the text holds writes it
//! with [`Profile::convert_or_literal`] or cuts it with
//! [`Profile::chunk_or_literal`]: Markdown that is refused is written as
//! its text, as `literal` writes it, and the [`Written`] says why.
//!
//! What is written is inert, whoever wrote the Markdown: it mentions no
//! one and leads nowhere it does not show. Raw HTML is shown as its text, a
//! link to anything but the web or mail keeps only its text, an image is a
//! link to it, every link shows its target, a target is percent-encoded
//! past anything that could end it and its `&` written so that the target
//! reads no entity into it, every sigil is broken from what follows by a
//! zero-width space, and code cannot close its own fence.
//!
//! That holds for a profile that describes its target. A caller that
//! changes how a target's profile writes holds the one it changed to the
//! target's with [`Profile::held_to`], which refuses a mark, a bullet or
//! a rule that could write a mention or a link of its own.
//!
//! With the `testing` feature, which is off by default, `inert` judges
//! whether a message a profile wrote is inert, for a caller's tests and
//! fuzz targets.
//!
//! The Markdown is read as [`parse`](crate::parse) reads it, within the
//! profile's [`Limits`](crate::Limits), as `CommonMark` with GitHub's
//! struck text and task lists. A table is left out, as it is not a chat's.
//! A bare address is a link where links are written
//! [`Piped`](Links::Piped), and the text it is elsewhere.

mod body;
mod chunk;
pub(crate) mod escape;
mod events;
#[cfg(test)]
pub(crate) mod examples;
mod held;
mod html;
#[cfg(any(test, feature = "testing"))]
pub mod inert;
mod lenient;
mod profile;

pub use chunk::longest;
pub use escape::starts_a_reference;
pub use held::Fault;
pub use lenient::Written;
/// How a target counts the length of a message, as `lunarlight-lines`
/// counts a text's, so a caller names it from the crate it configures.
pub use lunarlight_lines::Measure;
pub use profile::{Escape, Fences, Heading, LastResort, Links, Message, Part, Profile};

use escape::{backslashed, entities, neutralised};
use events::Event;

/// `events` as a message for `profile`: its body, and its HTML where the
/// profile writes HTML.
fn write<'e>(profile: &Profile, events: impl Iterator<Item = &'e Event> + Clone) -> Message {
    let html = profile.html.then(|| html::write(profile, events.clone()));
    Message {
        body: body::write(profile, events),
        html,
    }
}

/// `text` shown as it is for `profile`.
fn literal(profile: &Profile, text: &str) -> Message {
    let sigils = profile.sigils;
    let body = match profile.escape {
        Escape::Backslash => backslashed(text, sigils),
        Escape::Entities => entities(&neutralised(text, sigils)),
        Escape::Neutral => neutralised(text, sigils),
    };
    let html = profile
        .html
        .then(|| escape::html(&neutralised(text, sigils)));
    Message { body, html }
}

#[cfg(test)]
mod tests;
