//! The profiles the chat targets write for: one of each way to escape and
//! to write a link, with and without marks, fences, HTML and sigils, as a
//! byte of the input chooses. It is no target itself: `markdown_chat` and
//! `markdown_chunk` each take it in.

use lunarlight_markdown::chat::{Escape, Fences, Heading, Links, Profile};

/// The profile `choice` names.
pub fn profile(choice: u8) -> Profile<'static> {
    let escape = [Escape::Backslash, Escape::Entities, Escape::Neutral][usize::from(choice % 3)];
    let links =
        [Links::Bracketed, Links::Piped, Links::Spelled, Links::Shown][usize::from(choice / 3 % 4)];
    let mut profile = Profile::new(escape, links);
    if choice & 16 != 0 {
        profile = profile
            .heading(Heading::Hashes(3))
            .emphasis("*")
            .strong("**")
            .strike("~~")
            .fences(Fences::Labelled);
    }
    if choice & 32 != 0 {
        profile = profile.html().mentions(&["https://mention.example/"]);
    }
    if choice & 64 != 0 {
        profile = profile
            .heading(Heading::Wrapped("*"))
            .fences(Fences::Bare)
            .bullet("\u{2022} ");
    }
    if choice & 128 != 0 {
        profile = profile.sigils(&[]);
    }
    profile
}
