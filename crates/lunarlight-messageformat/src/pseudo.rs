//! Pseudo-localisation: a message written so that what an interface does
//! wrong with a translation shows before there is one.
//!
//! Accented letters show the text that never went through the catalog,
//! longer text shows where a layout clips, and brackets show where a
//! sentence was put together from pieces or cut short. The message that is
//! written is one of the syntax it was read in, with every argument, key,
//! option and markup as its source writes it, byte for byte: only the
//! [`Text`](crate::Text) of a pattern is written anew, from what the reader
//! read it as, with the escapes its syntax asks for. A tag in a text, such
//! as `<b>`, is markup too, and is written as it was read.

use std::fmt;
use std::iter::repeat_n;
use std::ops::Range;

use crate::markup::tagged;
use crate::name::{is_bidi, is_space};
use crate::tree::{Part, Select};
use crate::{Message, MessageError, Span, Syntax};

/// The white space that text is not lengthened for, so that the filler is
/// written before what a text ends in of it.
const BLANK: [char; 4] = [' ', '\t', '\n', '\r'];

/// How a message is written as a pseudo-localised one.
///
/// ```
/// use lunarlight_messageformat::{Pseudo, PseudoPreset, Syntax};
///
/// let pseudo = Pseudo::preset(PseudoPreset::Expanded);
/// let written = pseudo.write("Hello {name}!", Syntax::One)?;
/// assert_eq!(written, "[Ĥéļļö~~ {name}!~]");
/// # Ok::<(), lunarlight_messageformat::PseudoError>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Pseudo {
    accents: bool,
    share: u16,
    open: String,
    close: String,
}

/// Options that go together, by a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum PseudoPreset {
    /// Accented letters alone, so that the text reads as it did and is as
    /// long.
    Accented,
    /// `[` and `]` alone, so that the text is the source's and only its
    /// ends show.
    Bracketed,
    /// Accented letters, text longer by 40 in 100, and `[` and `]`.
    Expanded,
}

impl PseudoPreset {
    /// Every preset.
    pub const ALL: [Self; 3] = [Self::Accented, Self::Bracketed, Self::Expanded];

    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Accented => "accented",
            Self::Bracketed => "bracketed",
            Self::Expanded => "expanded",
        }
    }
}

lunarlight_named::named!(PseudoPreset);

/// Why a message is not written as a pseudo-localised one.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PseudoError {
    /// The share to lengthen by is over [`Pseudo::MOST_SHARE`].
    ShareOutOfBounds,
    /// A bracket is longer than [`Pseudo::MOST_BRACKET_BYTES`].
    BracketTooLong,
    /// A bracket holds a character of [`Pseudo::BRACKET_REFUSED`], or a
    /// control character.
    BracketCharacter,
    /// The message cannot be read: every error [`Message::parse`] gives.
    Unreadable(Vec<MessageError>),
    /// What would be written is longer than [`Message::MOST_BYTES`], so it
    /// would not be read back.
    PseudoTooLong,
}

impl PseudoError {
    /// Why, in `snake_case`, the same in every language. That of a message
    /// that cannot be read is the kind of its first error.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::ShareOutOfBounds => "share_out_of_bounds",
            Self::BracketTooLong => "bracket_too_long",
            Self::BracketCharacter => "bracket_character",
            Self::Unreadable(errors) => errors.first().map_or("syntax_error", MessageError::kind),
            Self::PseudoTooLong => "pseudo_too_long",
        }
    }

    /// What is wrong with a message that cannot be read, and nothing for
    /// every other reason.
    #[must_use]
    pub fn errors(&self) -> &[MessageError] {
        match self {
            Self::Unreadable(errors) => errors,
            _ => &[],
        }
    }
}

impl fmt::Display for PseudoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ShareOutOfBounds => write!(
                f,
                "the text is lengthened by {} in 100 at most",
                Pseudo::MOST_SHARE
            ),
            Self::BracketTooLong => write!(
                f,
                "a bracket is {} bytes at most",
                Pseudo::MOST_BRACKET_BYTES
            ),
            Self::BracketCharacter => write!(
                f,
                "a bracket holds no control character and none of {}",
                Pseudo::BRACKET_REFUSED
            ),
            Self::Unreadable(errors) => match errors.first() {
                Some(first) => first.fmt(f),
                None => f.write_str("the message cannot be read"),
            },
            Self::PseudoTooLong => write!(
                f,
                "the pseudo-localised message is longer than {} bytes",
                Message::MOST_BYTES
            ),
        }
    }
}

impl std::error::Error for PseudoError {}

impl Pseudo {
    /// The most a text is lengthened by, in 100: three times as long.
    pub const MOST_SHARE: u16 = 200;

    /// The longest bracket, in bytes of UTF-8.
    pub const MOST_BRACKET_BYTES: usize = 16;

    /// What a text is lengthened with.
    pub const FILLER: char = '~';

    /// The characters a bracket may not hold, because MF1 or MF2 gives
    /// them a meaning in text or at its start, or because they write a tag.
    pub const BRACKET_REFUSED: &str = "{}#'\\|.<>";

    /// What `a` to `z` are written as, in that order.
    pub const LOWER: &str = "áƀçðéƒĝĥíĵķļɱñöþǫŕšţüṽŵẋýž";

    /// What `A` to `Z` are written as, in that order.
    pub const UPPER: &str = "ÅƁÇÐÉƑĜĤÎĴĶĻṀÑÖÞǪŔŠŢÛṼŴẊÝŽ";

    /// Options of the caller's own: whether letters are accented, the
    /// `share` in 100 each text is lengthened by, and what is written
    /// before and after all a message says. An empty bracket writes none.
    ///
    /// # Errors
    ///
    /// A share over [`MOST_SHARE`](Self::MOST_SHARE), and then, of `open`
    /// first, a bracket longer than
    /// [`MOST_BRACKET_BYTES`](Self::MOST_BRACKET_BYTES) or with a character
    /// of [`BRACKET_REFUSED`](Self::BRACKET_REFUSED) or a control character.
    pub fn new(accents: bool, share: u16, open: &str, close: &str) -> Result<Self, PseudoError> {
        if share > Self::MOST_SHARE {
            return Err(PseudoError::ShareOutOfBounds);
        }
        for bracket in [open, close] {
            if bracket.len() > Self::MOST_BRACKET_BYTES {
                return Err(PseudoError::BracketTooLong);
            }
            if bracket.chars().any(refused) {
                return Err(PseudoError::BracketCharacter);
            }
        }
        Ok(Self {
            accents,
            share,
            open: open.to_owned(),
            close: close.to_owned(),
        })
    }

    /// The options a preset names.
    #[must_use]
    pub fn preset(preset: PseudoPreset) -> Self {
        let (accents, share, open, close) = match preset {
            PseudoPreset::Accented => (true, 0, "", ""),
            PseudoPreset::Bracketed => (false, 0, "[", "]"),
            PseudoPreset::Expanded => (true, 40, "[", "]"),
        };
        Self {
            accents,
            share,
            open: open.to_owned(),
            close: close.to_owned(),
        }
    }

    /// Whether letters are accented.
    #[must_use]
    pub fn accents(&self) -> bool {
        self.accents
    }

    /// The share in 100 each text is lengthened by.
    #[must_use]
    pub fn share(&self) -> u16 {
        self.share
    }

    /// What is written before all a message says.
    #[must_use]
    pub fn open(&self) -> &str {
        &self.open
    }

    /// What is written after all a message says.
    #[must_use]
    pub fn close(&self) -> &str {
        &self.close
    }

    /// `text`, a message in `syntax`, written as a pseudo-localised message
    /// in the same syntax.
    ///
    /// - Each text of a pattern has its `a` to `z` and `A` to `Z` written
    ///   as [`LOWER`](Self::LOWER) and [`UPPER`](Self::UPPER) write them.
    ///   Every other character stays, so text in another script is as it
    ///   was, and is lengthened and bracketed like any other.
    /// - A tag in the text, such as `<b>` or `<a href="{url}">`, is written
    ///   as it is from its `<` to its `>`, as [`Message::compare`] finds
    ///   it, and is none of the characters below.
    /// - Each text is lengthened by itself, so that every variant grows:
    ///   for its characters that are no space, tab, line feed or carriage
    ///   return, [`FILLER`](Self::FILLER) is written the share of their
    ///   number times, rounded up, after the last of them.
    /// - The brackets go around all that is said at once: the whole
    ///   pattern, and in a `.match` of MF2 the pattern of each variant.
    ///
    /// What is written reads back as a message with the same arguments,
    /// variants and markup, and the texts above. Written again, it has the
    /// same accents, and is lengthened and bracketed once more.
    ///
    /// # Errors
    ///
    /// A message [`Message::parse`] refuses, and one that would be written
    /// longer than [`Message::MOST_BYTES`].
    pub fn write(&self, text: &str, syntax: Syntax) -> Result<String, PseudoError> {
        let message = Message::parse(text, syntax).map_err(PseudoError::Unreadable)?;
        let mut writer = Writer {
            options: self,
            syntax,
            source: text,
            written: String::new(),
            at: 0,
        };
        writer.message(message.pattern());
        if writer.written.len() > Message::MOST_BYTES {
            return Err(PseudoError::PseudoTooLong);
        }
        Ok(writer.written)
    }
}

/// Whether a bracket may not hold it.
fn refused(character: char) -> bool {
    character.is_control() || Pseudo::BRACKET_REFUSED.contains(character)
}

/// The letter as it is accented, and every other character as it is.
fn accented(character: char) -> char {
    let (letters, table) = match character {
        'a'..='z' => ('a'..='z', Pseudo::LOWER),
        'A'..='Z' => ('A'..='Z', Pseudo::UPPER),
        _ => return character,
    };
    let mut written = letters.zip(table.chars());
    written
        .find(|(letter, _)| *letter == character)
        .map_or(character, |(_, accented)| accented)
}

/// Whether `#` is the number in the variants of this choice, as it is in
/// those of a plural of MF1, and so is no text there unless it is quoted.
/// Its first selector tells: a choice of MF1 is by text or by a number, and
/// never by both.
fn counts(select: &Select) -> bool {
    let first = select.selectors.first();
    let called = first.and_then(|selector| selector.function.as_ref());
    called.is_some_and(|function| function.name != "string")
}

/// The text as MF1 writes it: each run of `{`, `}`, and `#` where it is
/// the number, between apostrophes, and an apostrophe twice.
fn quoted(text: &str, hash: bool) -> String {
    let mut written = String::new();
    let mut within = false;
    for character in text.chars() {
        let syntax = matches!(character, '{' | '}') || (hash && character == '#');
        if character == '\'' {
            written.push('\'');
        } else if syntax != within {
            written.push('\'');
            within = syntax;
        }
        written.push(character);
    }
    if within {
        written.push('\'');
    }
    written
}

/// The text as MF2 writes it: a `\` before each `\`, `{` and `}`.
fn escaped(text: &str) -> String {
    let mut written = String::new();
    for character in text.chars() {
        if matches!(character, '\\' | '{' | '}') {
            written.push('\\');
        }
        written.push(character);
    }
    written
}

/// The source, and what is written of it so far: all of it before `at`.
struct Writer<'a> {
    options: &'a Pseudo,
    syntax: Syntax,
    source: &'a str,
    written: String,
    at: usize,
}

impl Writer<'_> {
    /// Writes the source as it is, from where it was left to `to`.
    fn keep(&mut self, to: usize) {
        let kept = self.source.get(self.at..to).unwrap_or_default();
        self.written.push_str(kept);
        self.at = to;
    }

    /// The whole message. A `.match` of MF2 says one of its variants, so
    /// each has the brackets; an MF1 message says its own pattern with one
    /// variant of each choice in it, so the brackets are its own alone.
    fn message(&mut self, pattern: &[Part]) {
        if let (Syntax::Two, [Part::Select(select)]) = (self.syntax, pattern) {
            for variant in &select.variants {
                // A variant ends with the `}}` of its pattern.
                self.said(&variant.pattern, variant.span.end.saturating_sub(2));
            }
        } else {
            // A pattern in `{{` and `}}` ends the message, with at most
            // white space after it; any other is the whole of the text.
            let blank = |next| is_space(next) || is_bidi(next);
            let end = self.source.trim_end_matches(blank).len();
            self.said(pattern, end.saturating_sub(2));
        }
        self.keep(self.source.len());
    }

    /// A pattern that is all that is said, within the brackets. `empty` is
    /// where it is when it has no part to tell that by.
    fn said(&mut self, pattern: &[Part], empty: usize) {
        let options = self.options;
        self.keep(pattern.first().map_or(empty, |part| span(part).start));
        self.written.push_str(&options.open);
        self.pattern(pattern, false);
        self.keep(pattern.last().map_or(empty, |part| span(part).end));
        self.written.push_str(&options.close);
    }

    /// The texts of a pattern, and of the variants in it. `hash` is whether
    /// `#` is the number there.
    fn pattern(&mut self, pattern: &[Part], hash: bool) {
        let tags = tagged(pattern);
        for (at, part) in pattern.iter().enumerate() {
            match part {
                Part::Text(text) => {
                    let tags = tags.iter().filter(|(part, _)| *part == at);
                    let tags: Vec<_> = tags.map(|(_, tag)| tag).collect();
                    let written = self.text(&text.text, hash, &tags);
                    self.keep(text.span.start);
                    self.written.push_str(&written);
                    self.at = text.span.end;
                }
                Part::Select(select) => {
                    let hash = counts(select);
                    for variant in &select.variants {
                        self.pattern(&variant.pattern, hash);
                    }
                }
                Part::Expression(_) | Part::Markup(_) => {}
            }
        }
    }

    /// A text as it is written: accented and lengthened but for its `tags`,
    /// and with the escapes of the syntax. The filler is after the last
    /// character it is written for, so before the white space and the tag a
    /// text ends in.
    fn text(&self, text: &str, hash: bool, tags: &[&Range<usize>]) -> String {
        let within = |at: &usize| tags.iter().any(|tag| tag.contains(at));
        let said = |(at, next): &(usize, char)| !BLANK.contains(next) && !within(at);
        let counted = text.char_indices().filter(said).count();
        let last = text.char_indices().rfind(said).map(|(at, _)| at);
        let filler = counted
            .saturating_mul(usize::from(self.options.share))
            .div_ceil(100);
        let mut plain = String::new();
        for (at, next) in text.char_indices() {
            let kept = !self.options.accents || within(&at);
            plain.push(if kept { next } else { accented(next) });
            if last == Some(at) {
                plain.extend(repeat_n(Pseudo::FILLER, filler));
            }
        }
        match self.syntax {
            Syntax::One => quoted(&plain, hash),
            Syntax::Two => escaped(&plain),
        }
    }
}

/// Where a part is.
fn span(part: &Part) -> &Span {
    match part {
        Part::Text(text) => &text.span,
        Part::Expression(expression) => &expression.span,
        Part::Markup(markup) => &markup.span,
        Part::Select(select) => &select.span,
    }
}

#[cfg(test)]
mod tests;
