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
//!
//! A plain message of Laravel is written the same way, segment by segment:
//! the condition a segment begins with, the `|` between two and each `:name`
//! are the source's own bytes.
//!
//! A text whose placeholders none of these reads is written around the
//! ranges its caller says to keep.

use std::iter::repeat_n;
use std::ops::Range;

use crate::laravel::{Choice, Condition, space};
use crate::markup::tagged;
use crate::name::{is_bidi, is_space};
use crate::placeholder::laravel_names;
use crate::tree::{Part, Select, Text};
use crate::{Message, MessageError, Span, Syntax, messages};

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
    /// A range to keep starts before the one before it ends, ends before it
    /// starts or past the text, or starts or ends within a character.
    KeepOutOfPlace,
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
            Self::KeepOutOfPlace => "keep_out_of_place",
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

impl PseudoError {
    fn message(&self) -> lunarlight_said::Message<'_> {
        match self {
            Self::ShareOutOfBounds => messages::pseudo_share_out_of_bounds(Pseudo::MOST_SHARE),
            Self::BracketTooLong => messages::pseudo_bracket_too_long(Pseudo::MOST_BRACKET_BYTES),
            Self::BracketCharacter => messages::pseudo_bracket_character(Pseudo::BRACKET_REFUSED),
            Self::Unreadable(errors) => match errors.first() {
                Some(first) => first.message(),
                None => messages::unreadable(),
            },
            Self::PseudoTooLong => messages::pseudo_too_long(Message::MOST_BYTES),
            Self::KeepOutOfPlace => messages::pseudo_keep_out_of_place(),
        }
    }
}

lunarlight_said::says!(PseudoError);

impl std::error::Error for PseudoError {}

impl Pseudo {
    /// The most a text is lengthened by, in 100: three times as long.
    pub const MOST_SHARE: u16 = 200;

    /// The longest bracket, in bytes of UTF-8.
    pub const MOST_BRACKET_BYTES: usize = 16;

    /// What a text is lengthened with.
    pub const FILLER: char = '~';

    /// The characters a bracket may not hold, because MF1, MF2 or Laravel
    /// gives them a meaning in text or at its start, or because they write
    /// a tag.
    pub const BRACKET_REFUSED: &str = "{}#'\\|.<>:";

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
        self.write_keeping(text, syntax, &[])
    }

    /// `text`, a message in `syntax`, written as [`write`] writes it but for
    /// the characters of its texts within the ranges of its bytes to `keep`:
    /// what its caller found that neither MF1 nor MF2 reads, as an entity
    /// of HTML or a placeholder of another syntax inside the text.
    ///
    /// - What is kept is written as it is read, with the escapes of the
    ///   syntax, and is not lengthened for.
    /// - A character is kept where a range holds the byte the source writes
    ///   it at: after the `\` that escapes it in MF2, and the first of two
    ///   apostrophes in MF1. A range may reach over arguments and markup,
    ///   which are written as they are in any case.
    ///
    /// Two ranges may touch, and an empty one keeps nothing.
    ///
    /// ```
    /// use lunarlight_messageformat::{Pseudo, PseudoPreset, Syntax};
    ///
    /// let pseudo = Pseudo::preset(PseudoPreset::Expanded);
    /// let text = "Hi &amp; {name}";
    /// let written = pseudo.write_keeping(text, Syntax::One, &[3..8])?;
    /// assert_eq!(written, "[Ĥí~ &amp; {name}]");
    /// # Ok::<(), lunarlight_messageformat::PseudoError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A message [`Message::parse`] refuses; then a range that is out of
    /// order, past the end of the text or within one of its characters; and
    /// then a message that would be written longer than
    /// [`Message::MOST_BYTES`].
    ///
    /// [`write`]: Self::write
    pub fn write_keeping(
        &self,
        text: &str,
        syntax: Syntax,
        keep: &[Range<usize>],
    ) -> Result<String, PseudoError> {
        let message = Message::parse(text, syntax).map_err(PseudoError::Unreadable)?;
        placed(text, keep)?;
        let mut writer = Writer {
            options: self,
            syntax,
            source: text,
            keep,
            written: String::new(),
            at: 0,
        };
        writer.message(message.pattern());
        bounded(writer.written)
    }

    /// `text`, a plain message of Laravel, written as a pseudo-localised
    /// one: what `__` and `trans_choice` take, read as
    /// [`Choice`](crate::laravel::Choice) reads it.
    ///
    /// - Each segment is written by itself, as each text of [`write`] is:
    ///   accented, lengthened and with its tags as they are. The `|`
    ///   between two segments and the condition one begins with, as `{0}`
    ///   and `[2,*]`, are the source's bytes.
    /// - A placeholder, the `:name` that
    ///   [`placeholder::laravel`](crate::placeholder::laravel) reads, is
    ///   written as it is and is not lengthened for, in whatever case the
    ///   name is written. A colon it reads no placeholder at, as that of
    ///   `10:30` and `Note:done`, is text.
    /// - The brackets go around what each segment says, within the white
    ///   space it begins and ends with, which Laravel trims. A segment
    ///   without a condition that would begin with one in its brackets, as
    ///   `5` in `[` and `]`, is written without them.
    /// - A bracket is left out where it would make another placeholder of
    ///   the one next to it: the opening one that ends with a letter, a
    ///   digit or `_` before a segment that begins with a placeholder, and
    ///   the closing one that begins so after a segment that ends with a
    ///   placeholder or a colon.
    ///
    /// What is written has the segments, the conditions and the
    /// placeholders of its source, no more and no fewer, and written again
    /// it has the same accents, and is lengthened and bracketed once more.
    ///
    /// # Errors
    ///
    /// A message longer than [`Message::MOST_BYTES`], or one that would be
    /// written longer.
    ///
    /// [`write`]: Self::write
    pub fn laravel(&self, text: &str) -> Result<String, PseudoError> {
        self.laravel_keeping(text, &[])
    }

    /// `text`, a plain message of Laravel, written as [`laravel`] writes it
    /// but for the ranges of its bytes to `keep`: what its caller found that
    /// Laravel does not read, as an entity of HTML or a placeholder of
    /// another syntax inside a segment.
    ///
    /// What is kept of what a segment says is written as it is, and is not
    /// lengthened for. The brackets go where [`laravel`] puts them. A range
    /// may reach over a condition or a `|`, which are written as they are in
    /// any case.
    ///
    /// Two ranges may touch, and an empty one keeps nothing.
    ///
    /// ```
    /// use lunarlight_messageformat::{Pseudo, PseudoPreset};
    ///
    /// let pseudo = Pseudo::preset(PseudoPreset::Expanded);
    /// let written = pseudo.laravel_keeping("Hi %s, :name", &[3..5])?;
    /// assert_eq!(written, "[Ĥí %s,~~ :name]");
    /// # Ok::<(), lunarlight_messageformat::PseudoError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A message longer than [`Message::MOST_BYTES`]; then a range that is
    /// out of order, past the end of the text or within one of its
    /// characters; and then a message that would be written longer.
    ///
    /// [`laravel`]: Self::laravel
    pub fn laravel_keeping(
        &self,
        text: &str,
        keep: &[Range<usize>],
    ) -> Result<String, PseudoError> {
        if text.len() > Message::MOST_BYTES {
            return Err(PseudoError::PseudoTooLong);
        }
        placed(text, keep)?;
        let mut written = String::new();
        for segment in Choice::parse(text).segments() {
            // A segment starts after the `|` that ends the one before it.
            if segment.span.start > 0 {
                written.push('|');
            }
            let condition = text.get(segment.span.start..segment.text.start);
            written.push_str(condition.unwrap_or_default());
            let said = text.get(segment.text.clone()).unwrap_or_default();
            let bare = segment.condition == Condition::Bare;
            let within = within(keep, segment.text.clone());
            written.push_str(&self.segment(said, bare, &within));
        }
        bounded(written)
    }

    /// `text`, in a syntax neither [`write`] nor [`laravel`] reads, written
    /// as a pseudo-localised one around the ranges of its bytes to `keep`:
    /// the placeholders its caller found, as i18next's `{{name}}` or
    /// Android's `%1$s`.
    ///
    /// - What is kept is written as it is, is not lengthened for and is not
    ///   read, so a `<` or `>` in it neither begins nor ends a tag.
    /// - The rest is one text, accented and lengthened once however many
    ///   ranges are in it, with its tags as they are. A tag may have ranges
    ///   within it, as `<a href="{{url}}">` has.
    /// - The brackets go around the whole of it.
    ///
    /// Two ranges may touch, and an empty one keeps nothing.
    ///
    /// ```
    /// use lunarlight_messageformat::{Pseudo, PseudoPreset};
    ///
    /// let pseudo = Pseudo::preset(PseudoPreset::Expanded);
    /// let text = "Hello {{name}}!";
    /// let found = text.match_indices("{{name}}");
    /// let keep: Vec<_> = found.map(|(at, name)| at..at + name.len()).collect();
    /// let written = pseudo.keeping(text, &keep)?;
    /// assert_eq!(written, "[Ĥéļļö {{name}}!~~~]");
    /// # Ok::<(), lunarlight_messageformat::PseudoError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// A text longer than [`Message::MOST_BYTES`]; then a range that is out
    /// of order, past the end of the text or within one of its characters;
    /// and then a text that would be written longer than that.
    ///
    /// [`write`]: Self::write
    /// [`laravel`]: Self::laravel
    pub fn keeping(&self, text: &str, keep: &[Range<usize>]) -> Result<String, PseudoError> {
        if text.len() > Message::MOST_BYTES {
            return Err(PseudoError::PseudoTooLong);
        }
        // What is between two ranges, as the texts of a pattern are between
        // its values.
        let mut between = Vec::new();
        let mut at = 0;
        for range in keep {
            // No text is where a range is out of order, past the end or
            // within a character.
            let (Some(before), Some(_)) = (text.get(at..range.start), text.get(range.clone()))
            else {
                return Err(PseudoError::KeepOutOfPlace);
            };
            between.push(said(before, at));
            at = range.end;
        }
        between.push(said(text.get(at..).unwrap_or_default(), at));
        let tags = tagged(&between).into_iter().map(|(part, tag)| {
            let start = between.get(part).map_or(0, |part| span(part).start);
            start.saturating_add(tag.start)..start.saturating_add(tag.end)
        });
        let kept: Vec<_> = keep.iter().cloned().chain(tags).collect();
        let body = lengthened(self, text, kept);
        bounded(format!("{}{body}{}", self.open, self.close))
    }

    /// What a segment of Laravel says, as it is written, but for the ranges
    /// of its bytes to `keep`. `bare` is whether it begins with no
    /// condition, so that what it is written as may not begin with one
    /// either.
    fn segment(&self, text: &str, bare: bool, keep: &[Range<usize>]) -> String {
        let rest = text.trim_start_matches(space);
        let said = rest.trim_end_matches(space);
        // Both are ends of `text`.
        let before = text.len().saturating_sub(rest.len());
        let lead = text.get(..before).unwrap_or_default();
        let tail = rest.get(said.len()..).unwrap_or_default();
        let part = self::said(said, 0);
        let tags = tagged(std::slice::from_ref(&part));
        let names: Vec<_> = laravel_names(said).collect();
        // A letter, a digit or `_` before a colon makes text of a
        // placeholder, and one after a name or a colon makes another of it.
        let joins = |character: char| character.is_alphanumeric() || character == '_';
        let first = names.first().is_some_and(|name| name.start == 0);
        let last = names.last().is_some_and(|name| name.end == said.len());
        let open = if first && self.open.ends_with(joins) {
            ""
        } else {
            self.open.as_str()
        };
        let close = if (last || said.ends_with(':')) && self.close.starts_with(joins) {
            ""
        } else {
            self.close.as_str()
        };
        // What is kept of the segment that lies in what it says.
        let kept = keep.iter().map(|kept| {
            let start = kept.start.saturating_sub(before).min(said.len());
            start..kept.end.saturating_sub(before).min(said.len())
        });
        let kept: Vec<_> = tags
            .into_iter()
            .map(|(_, tag)| tag)
            .chain(names)
            .chain(kept)
            .collect();
        let body = lengthened(self, said, kept);
        let within = format!("{lead}{open}{body}{close}{tail}");
        let conditional = |text: &str| {
            let read = Choice::parse(text);
            let first = read.segments().first();
            first.is_some_and(|first| first.condition != Condition::Bare)
        };
        if bare && conditional(&within) {
            return format!("{lead}{body}{tail}");
        }
        within
    }
}

/// Whether each range of `keep` is in its place in `text`: after the one
/// before it, within the text and at the edges of its characters.
fn placed(text: &str, keep: &[Range<usize>]) -> Result<(), PseudoError> {
    let mut at = 0;
    for range in keep {
        // No text is where a range is out of order, past the end or within
        // a character.
        if text.get(at..range.start).is_none() || text.get(range.clone()).is_none() {
            return Err(PseudoError::KeepOutOfPlace);
        }
        at = range.end;
    }
    Ok(())
}

/// The ranges of `keep`, which are in order, that lie in `part` of the
/// text, cut to it and from its start.
fn within(keep: &[Range<usize>], part: Range<usize>) -> Vec<Range<usize>> {
    let first = keep.partition_point(|kept| kept.end <= part.start);
    let rest = keep.get(first..).unwrap_or_default();
    let inside = rest.iter().take_while(|kept| kept.start < part.end);
    let cut = |kept: &Range<usize>| {
        let start = kept.start.max(part.start).saturating_sub(part.start);
        start..kept.end.min(part.end).saturating_sub(part.start)
    };
    inside.map(cut).collect()
}

/// The bytes of `text`, a text a pattern holds, whose characters the source
/// writes within the ranges of `keep`, where `written` is what the source
/// writes `text` as, with its escapes: each character at the first byte of
/// `written` from the one before that holds it. The ranges are in order, so
/// they are read beside the characters, once.
fn kept_in(text: &str, written: &str, keep: &[Range<usize>]) -> Vec<Range<usize>> {
    let mut source = written.char_indices();
    let mut ranges = keep.iter().peekable();
    let mut kept = Vec::new();
    for (at, character) in text.char_indices() {
        let Some((place, _)) = source.find(|(_, written)| *written == character) else {
            break;
        };
        while ranges.next_if(|range| range.end <= place).is_some() {}
        if ranges.peek().is_some_and(|range| range.contains(&place)) {
            kept.push(at..at.saturating_add(character.len_utf8()));
        }
    }
    kept
}

/// What was written, where it is no longer than a message that is read.
fn bounded(written: String) -> Result<String, PseudoError> {
    if written.len() > Message::MOST_BYTES {
        return Err(PseudoError::PseudoTooLong);
    }
    Ok(written)
}

/// `text`, which starts `at` a byte of its source, as a part of a pattern.
fn said(text: &str, at: usize) -> Part {
    Part::Text(Text {
        text: text.to_owned(),
        span: at..at.saturating_add(text.len()),
    })
}

/// A text accented and lengthened, but for what of it is `kept`: the tags
/// and names in it, in any order. The filler is after the last character it
/// is written for, so before the white space, the tag and the name a text
/// ends in.
fn lengthened(options: &Pseudo, text: &str, mut kept: Vec<Range<usize>>) -> String {
    // The text and what is kept of it are read side by side, so that a text
    // of nothing but names takes no more time than its length asks.
    kept.sort_unstable_by_key(|kept| kept.start);
    let mut kept = kept.into_iter().peekable();
    let mut until = 0;
    let characters: Vec<(char, bool)> = text
        .char_indices()
        .map(|(at, next)| {
            while let Some(kept) = kept.next_if(|kept| kept.start <= at) {
                until = until.max(kept.end);
            }
            (next, at < until)
        })
        .collect();
    let said = |(next, kept): &(char, bool)| !kept && !BLANK.contains(next);
    let counted = characters.iter().filter(|next| said(next)).count();
    let last = characters.iter().rposition(said);
    let filler = counted
        .saturating_mul(usize::from(options.share))
        .div_ceil(100);
    let mut plain = String::new();
    for (at, (next, kept)) in characters.into_iter().enumerate() {
        let kept = kept || !options.accents;
        plain.push(if kept { next } else { accented(next) });
        if last == Some(at) {
            plain.extend(repeat_n(Pseudo::FILLER, filler));
        }
    }
    plain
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

/// The patterns of a message that are each all it says at once, and where
/// they are in `source`. A `.match` of MF2 says one of its variants, so each
/// is one; an MF1 message says its own pattern with one variant of each
/// choice in it, so that is the one there is.
fn spoken<'a>(pattern: &'a [Part], source: &str, syntax: Syntax) -> Vec<(&'a [Part], Span)> {
    // `empty` is where a pattern is that has no part to tell it by.
    let placed = |pattern: &'a [Part], empty: usize| {
        let start = pattern.first().map_or(empty, |part| span(part).start);
        let end = pattern.last().map_or(empty, |part| span(part).end);
        (pattern, start..end)
    };
    if let (Syntax::Two, [Part::Select(select)]) = (syntax, pattern) {
        let variants = select.variants.iter();
        // A variant ends with the `}}` of its pattern.
        return variants
            .map(|variant| placed(&variant.pattern, variant.span.end.saturating_sub(2)))
            .collect();
    }
    // A pattern in `{{` and `}}` ends the message, with at most white space
    // after it; any other is the whole of the text.
    let blank = |next| is_space(next) || is_bidi(next);
    let end = source.trim_end_matches(blank).len();
    vec![placed(pattern, end.saturating_sub(2))]
}

impl Message {
    /// Where in `text`, a message in `syntax`, each pattern is that is all
    /// it says at once: what somebody may put something around, before a
    /// range and after it, and have a message that says that too.
    ///
    /// A message of MF1 is one, choices and all, and so is one of MF2 but
    /// for its declarations and its `{{` and `}}`. A `.match` of MF2 says one
    /// of its variants, and has a range for the pattern of each. The segments
    /// of a plain message of Laravel are [`Choice`]'s.
    ///
    /// ```
    /// use lunarlight_messageformat::{Message, Syntax};
    ///
    /// let text = ".input {$n :number} .match $n one {{One}} * {{Many}}";
    /// let said = Message::said_in(text, Syntax::Two).unwrap();
    /// let said: Vec<_> = said.into_iter().map(|said| &text[said]).collect();
    /// assert_eq!(said, ["One", "Many"]);
    /// ```
    ///
    /// # Errors
    ///
    /// Every error [`parse`](Self::parse) gives of a message that cannot be
    /// read.
    pub fn said_in(text: &str, syntax: Syntax) -> Result<Vec<Span>, Vec<MessageError>> {
        let message = Self::parse(text, syntax)?;
        let spoken = spoken(message.pattern(), text, syntax);
        Ok(spoken.into_iter().map(|(_, span)| span).collect())
    }
}

/// The source, and what is written of it so far: all of it before `at`.
struct Writer<'a> {
    options: &'a Pseudo,
    syntax: Syntax,
    source: &'a str,
    /// The ranges of the source's bytes whose characters are kept.
    keep: &'a [Range<usize>],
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

    /// The whole message, the brackets around each pattern that is all that
    /// is said at once.
    fn message(&mut self, pattern: &[Part]) {
        let options = self.options;
        for (pattern, span) in spoken(pattern, self.source, self.syntax) {
            self.keep(span.start);
            self.written.push_str(&options.open);
            self.pattern(pattern, false);
            self.keep(span.end);
            self.written.push_str(&options.close);
        }
        self.keep(self.source.len());
    }

    /// The texts of a pattern, and of the variants in it. `hash` is whether
    /// `#` is the number there.
    fn pattern(&mut self, pattern: &[Part], hash: bool) {
        let tags = tagged(pattern);
        for (at, part) in pattern.iter().enumerate() {
            match part {
                Part::Text(text) => {
                    let tags = tags.iter().filter(|(part, _)| *part == at);
                    let mut tags: Vec<_> = tags.map(|(_, tag)| tag.clone()).collect();
                    let keep = within(self.keep, text.span.clone());
                    if !keep.is_empty() {
                        let source = self.source.get(text.span.clone()).unwrap_or_default();
                        tags.extend(kept_in(&text.text, source, &keep));
                    }
                    let written = self.text(&text.text, hash, tags);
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
    /// and with the escapes of the syntax.
    fn text(&self, text: &str, hash: bool, tags: Vec<Range<usize>>) -> String {
        let plain = lengthened(self.options, text, tags);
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
