//! What a target's markup is, as the caller describes it, and a message
//! written in it.

use lunarlight_lines::Measure;

use super::lenient::Written;
use crate::{Error, Limits};

/// What [`Profile::chunk`] does with a piece it never cuts, a grapheme or
/// a link with what is written around it, where that piece is longer than
/// a part may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum LastResort {
    /// The text is refused as [`Kind::TooNarrow`](crate::Kind::TooNarrow),
    /// so that a caller that would rather not send a text cut where it
    /// reads badly is told, and can send it some other way.
    #[default]
    Refuse,
    /// The piece is cut after all, for a caller that has to send the text
    /// whatever it looks like. The first of these that fits is taken: the
    /// piece written without the elements open around it, as a paragraph
    /// of its own, its marks, quote, list item and fence left out for that
    /// piece alone; a link written as its text, a space and its target,
    /// as plain text the profile escapes and cut as text is, its target as
    /// encoded as a link's, never decoded; a grapheme cut between its
    /// characters. A character that no part holds even then is a part of
    /// its own: the one way a part is longer than the profile allows.
    Cut,
}

impl LastResort {
    /// Every last resort, in the order they are declared.
    pub const ALL: [Self; 2] = [Self::Refuse, Self::Cut];

    /// Its name, in `snake_case`, the same in every language: what a
    /// vector and a setting name it by.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refuse => "refuse",
            Self::Cut => "cut",
        }
    }
}

/// How text is escaped, and inline code written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escape {
    /// Every ASCII punctuation mark but `@` behind a backslash, as a
    /// Markdown dialect reads it. An `@` is broken from what follows
    /// instead, as every sigil is, because some readers show the backslash
    /// before it. Inline code is fenced in backticks where the profile
    /// fences code, and escaped as text where it does not.
    Backslash,
    /// `&`, `<` and `>` written as entities, as a markup whose links and
    /// mentions are written in angle brackets reads them: in text and in a
    /// link's target alike, since such a reader decodes entities in both.
    /// Inline code is fenced in one backtick where it holds none.
    Entities,
    /// Nothing escaped and nothing fenced, for a target that shows text as
    /// it is: only its sigils are broken from what follows.
    Neutral,
}

/// How a link is written. Each of them shows the link's target: a message
/// never leads anywhere its reader cannot see before following it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Links {
    /// Its text, then its target in parentheses and angle brackets:
    /// `text (<url>)`. A link whose text is its target is `<url>`.
    Bracketed,
    /// Its target and its text in angle brackets, split by a pipe:
    /// `<url|text>`. A link whose text is its target is `<url>`, as an
    /// address written bare in the text is.
    Piped,
    /// Its text, then its target spelled out in parentheses:
    /// `text (url)`. A link whose text is its target is `url`, kept apart
    /// from what follows it by a space, so that a reader that finds
    /// addresses in text does not take the next word into it.
    Spelled,
    /// Its text, then in parentheses its target linked under its own
    /// target: `text ([url](url))`. A link whose text is its target is
    /// `[url](url)`. Where text is escaped with backslashes, so is the
    /// target shown as the link's text, so that what the reader sees is
    /// the target the link opens and no mark in it is read as emphasis.
    Shown,
}

/// How a heading is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heading<'a> {
    /// As plain text, on a line of its own.
    Bare,
    /// Behind as many `#` as its level, at most this many.
    Hashes(u8),
    /// Between two of this mark, as a target with no headings writes
    /// strong text.
    Wrapped(&'a str),
}

/// How a code block is fenced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fences {
    /// Not at all: its text is escaped as any other text is.
    None,
    /// In three backticks.
    Bare,
    /// In three backticks, naming its language after the first three where
    /// the Markdown names one that is a language's name.
    Labelled,
}

/// A message in a target's markup: its body, and, for a target that reads
/// HTML beside a plain body, the HTML.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Message {
    pub(crate) body: String,
    pub(crate) html: Option<String>,
}

impl Message {
    /// The body, in the target's markup.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    /// The HTML beside the body, where the profile writes HTML.
    #[must_use]
    pub fn html(&self) -> Option<&str> {
        self.html.as_deref()
    }

    /// The body and the HTML, for a caller that keeps them.
    #[must_use]
    pub fn into_parts(self) -> (String, Option<String>) {
        (self.body, self.html)
    }

    /// A message of `body` and `html`, for a caller that cuts or changes one
    /// it was given and keeps the rest of it.
    #[must_use]
    pub const fn from_parts(body: String, html: Option<String>) -> Self {
        Self { body, html }
    }

    /// The length of the message as `measure` counts it: its body and its
    /// HTML together, as a target that holds both in one message limits
    /// them.
    #[must_use]
    pub fn size(&self, measure: Measure) -> usize {
        measure
            .count(&self.body)
            .saturating_add(self.html.as_deref().map_or(0, |html| measure.count(html)))
    }
}

/// Which part of a cut text a message is to be, for a test of whether it
/// fits: a first message may share its room with something else, or have
/// more of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// The first part.
    First,
    /// Any part after the first.
    Later,
}

/// The marks a target writes around emphasis, strong and struck text. A
/// mark the target has none of is `None`, and the text is written without
/// one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Marks<'a> {
    pub(crate) emphasis: Option<&'a str>,
    pub(crate) strong: Option<&'a str>,
    pub(crate) strike: Option<&'a str>,
}

/// The markup a target reads, as its caller describes it, and how long one
/// message on it may be.
///
/// Whatever the Markdown says, a message written for a profile mentions no
/// one and leads nowhere it does not show: raw HTML is shown as its text, a
/// link to anything but the web or mail keeps only its text, every link
/// shows its target, a target is percent-encoded past anything that could
/// end it, its `&` is written so that the target reads no entity into it,
/// and a sigil, such as `@`, is broken from what follows by a
/// zero-width space. Each of those holds for a profile whose description
/// matches its target: the marks, the bullet and the symbols are written as
/// they are given, never escaped. A profile changed from a target's own is
/// held to it by [`held_to`](Self::held_to), which refuses any of them
/// that could write a mention or a link.
///
/// Every part of a profile is borrowed and every setting is a `const fn`,
/// so a profile known when the program is written is a constant, and one
/// read from a configuration borrows the text it was read from.
///
/// ```
/// use lunarlight_markdown::chat::{Escape, Fences, Heading, Links, Profile};
/// use lunarlight_lines::Measure;
///
/// let profile = Profile::new(Escape::Backslash, Links::Bracketed)
///     .heading(Heading::Hashes(3))
///     .emphasis("*")
///     .strong("**")
///     .fences(Fences::Labelled)
///     .length(Measure::Chars, 2000);
/// let message = profile.convert("Hi **@everyone**, see [the notes](https://example.org/n).")?;
/// assert_eq!(
///     message.body(),
///     "Hi **@\u{200B}everyone**\\, see the notes (<https://example.org/n>)\\."
/// );
/// # Ok::<(), lunarlight_markdown::Error>(())
/// ```
///
/// A profile as a constant:
///
/// ```
/// use lunarlight_markdown::chat::{Escape, Heading, Links, Profile};
/// use lunarlight_lines::Measure;
///
/// const PLAIN: Profile = Profile::new(Escape::Neutral, Links::Spelled)
///     .heading(Heading::Wrapped("*"))
///     .mentions(&["https://chat.example/@"])
///     .length(Measure::Utf16, 500);
/// assert_eq!(PLAIN.convert("# Hi")?.body(), "*Hi*");
/// # Ok::<(), lunarlight_markdown::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile<'a> {
    pub(crate) escape: Escape,
    pub(crate) links: Links,
    pub(crate) heading: Heading<'a>,
    pub(crate) marks: Marks<'a>,
    pub(crate) fences: Fences,
    pub(crate) bullet: &'a str,
    pub(crate) done: &'a str,
    pub(crate) todo: &'a str,
    pub(crate) rule: &'a str,
    pub(crate) html: bool,
    pub(crate) sigils: &'a [char],
    pub(crate) mentions: &'a [&'a str],
    pub(crate) measure: Measure,
    pub(crate) first: usize,
    pub(crate) rest: usize,
    pub(crate) last: LastResort,
    pub(crate) as_written: bool,
    pub(crate) limits: Limits,
}

/// The characters that start a mention or a tag where a target reads them
/// in text: `@`, its full-width and small forms, which some targets read as
/// `@`, and `#`.
const SIGILS: [char; 4] = ['@', '\u{FF20}', '\u{FE6B}', '#'];

impl<'a> Profile<'a> {
    /// A target that escapes as `escape` says and writes links as `links`
    /// says, with no marks, headings as plain text, code unfenced, `- `
    /// before a list item, `☑` and `☐` for a task done and to do, `───`
    /// for a rule, every sigil broken, no limit on a message's length, and
    /// a text refused where a piece that is never cut is longer than a part.
    #[must_use]
    pub const fn new(escape: Escape, links: Links) -> Self {
        Self {
            escape,
            links,
            heading: Heading::Bare,
            marks: Marks {
                emphasis: None,
                strong: None,
                strike: None,
            },
            fences: Fences::None,
            bullet: "- ",
            done: "\u{2611}",
            todo: "\u{2610}",
            rule: "\u{2500}\u{2500}\u{2500}",
            html: false,
            sigils: &SIGILS,
            mentions: &[],
            measure: Measure::Chars,
            first: usize::MAX,
            rest: usize::MAX,
            last: LastResort::Refuse,
            as_written: false,
            limits: Limits::new(),
        }
    }

    /// With headings written as `heading` says.
    #[must_use]
    pub const fn heading(self, heading: Heading<'a>) -> Self {
        Self { heading, ..self }
    }

    /// With emphasis between two of `mark`.
    #[must_use]
    pub const fn emphasis(self, mark: &'a str) -> Self {
        let marks = Marks {
            emphasis: Some(mark),
            ..self.marks
        };
        Self { marks, ..self }
    }

    /// With strong text between two of `mark`.
    #[must_use]
    pub const fn strong(self, mark: &'a str) -> Self {
        let marks = Marks {
            strong: Some(mark),
            ..self.marks
        };
        Self { marks, ..self }
    }

    /// With struck text between two of `mark`.
    #[must_use]
    pub const fn strike(self, mark: &'a str) -> Self {
        let marks = Marks {
            strike: Some(mark),
            ..self.marks
        };
        Self { marks, ..self }
    }

    /// With code blocks fenced as `fences` says.
    #[must_use]
    pub const fn fences(self, fences: Fences) -> Self {
        Self { fences, ..self }
    }

    /// With `bullet` before a list item that has no number, space and all:
    /// `"- "`, or `"• "` where a `-` is not read as a list.
    #[must_use]
    pub const fn bullet(self, bullet: &'a str) -> Self {
        Self { bullet, ..self }
    }

    /// With `done` and `todo` before a task done and a task to do.
    #[must_use]
    pub const fn tasks(self, done: &'a str, todo: &'a str) -> Self {
        Self { done, todo, ..self }
    }

    /// With `rule` on a line of its own for a thematic break.
    #[must_use]
    pub const fn rule(self, rule: &'a str) -> Self {
        Self { rule, ..self }
    }

    /// With HTML written beside the body, for a target that shows the HTML
    /// and keeps the body for a reader that cannot. The HTML holds only
    /// paragraphs, headings, emphasis, strong and struck text, code, lists,
    /// quotes, rules, line breaks and links.
    #[must_use]
    pub const fn html(self) -> Self {
        Self { html: true, ..self }
    }

    /// With only `sigils` broken from what follows. Every one of `@`, its
    /// full-width and small forms and `#` unless set: a target that reads
    /// no mention in text, because its mentions are written in markup that
    /// is escaped, can set none.
    #[must_use]
    pub const fn sigils(self, sigils: &'a [char]) -> Self {
        Self { sigils, ..self }
    }

    /// With a link whose target starts with any of `prefixes` kept as its
    /// text alone, in place of those set before: a target that reads such
    /// a link as a mention, rather than as a place to go, names its
    /// prefixes here. None unless set.
    ///
    /// A prefix is compared as a browser opens an address, which a target
    /// does before it reads a mention in it: with the host in any case, its
    /// port written or not, and a character percent-encoded or not. A link
    /// no browser opens is its text alone too, where a prefix is set.
    #[must_use]
    pub const fn mentions(self, prefixes: &'a [&'a str]) -> Self {
        Self {
            mentions: prefixes,
            ..self
        }
    }

    /// With a message at most `most` long, as `measure` counts it: a text
    /// that is longer is cut into parts by [`chunk`](Self::chunk).
    #[must_use]
    pub const fn length(self, measure: Measure, most: usize) -> Self {
        Self {
            measure,
            first: most,
            rest: most,
            ..self
        }
    }

    /// With the first part of a cut text at most `most` long, and every
    /// later part as [`length`](Self::length) says: for a first message
    /// that shares its room with something else, or has more of it.
    #[must_use]
    pub const fn first(self, most: usize) -> Self {
        Self {
            first: most,
            ..self
        }
    }

    /// With a piece that is never cut, where it is longer than a part may
    /// be, dealt with as `last` says.
    #[must_use]
    pub const fn last_resort(self, last: LastResort) -> Self {
        Self { last, ..self }
    }

    /// With a link shown under its own target, [`Links::Shown`] with text
    /// [`Escape::Backslash`] escapes, showing its target as it is written
    /// between the parentheses: `[https://example.org/a_b](…)` in place of
    /// `[https\:\/\/example\.org\/a\_b](…)`, for a target that shows a
    /// backslash in a link's text rather than read it.
    ///
    /// The target is percent-encoded past whatever could end the link
    /// either way, so only what the dialect could read as a mark in the
    /// text is escaped: each `*` and `~`, each run of `_` that does not
    /// stand between two letters or digits, and each `&` that could start
    /// a character reference, as in the target. What the reader sees is
    /// still where the link leads. Every other profile writes each target
    /// as it is already, and is not changed by it. Off unless set.
    #[must_use]
    pub const fn targets_as_written(self) -> Self {
        Self {
            as_written: true,
            ..self
        }
    }

    /// With `limits` on the Markdown read in place of the default ones.
    #[must_use]
    pub const fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// How its text is escaped.
    #[must_use]
    pub const fn escape(&self) -> Escape {
        self.escape
    }

    /// How its links are written.
    #[must_use]
    pub const fn links(&self) -> Links {
        self.links
    }

    /// Whether it shows a link's target as it is written, as
    /// [`targets_as_written`](Self::targets_as_written) says.
    #[must_use]
    pub const fn keeps_targets_as_written(&self) -> bool {
        self.as_written
    }

    /// Whether it writes HTML beside the body.
    #[must_use]
    pub const fn writes_html(&self) -> bool {
        self.html
    }

    /// The sigils it breaks from what follows.
    #[must_use]
    pub const fn broken_sigils(&self) -> &'a [char] {
        self.sigils
    }

    /// The prefixes of the targets of links it keeps as their text alone.
    #[must_use]
    pub const fn mention_prefixes(&self) -> &'a [&'a str] {
        self.mentions
    }

    /// How it counts a message's length.
    #[must_use]
    pub const fn measure(&self) -> Measure {
        self.measure
    }

    /// What it does with a piece that is never cut, where that piece is
    /// longer than a part may be.
    #[must_use]
    pub const fn cuts(&self) -> LastResort {
        self.last
    }

    /// Whether this profile writes `own`'s markup as safely as `own`
    /// does: for a caller that starts from a target's own profile and
    /// changes how it looks, its bullet, its task marks, its rule, its
    /// headings or its marks.
    ///
    /// It holds where the profile escapes text, writes links, shows a
    /// link's target and writes HTML as `own` does, breaks every sigil
    /// `own` breaks, keeps every link `own` keeps as a mention as its
    /// text, and fences no code where `own` fences none, since unfenced
    /// code is escaped as text is and fenced code is not. Each mark is
    /// held as well, as it is written unescaped:
    ///
    /// - a heading's wrapping mark, the emphasis, the strong and the
    ///   strike mark are none, `own`'s in that place, or one or two of
    ///   the same `*`, `_` or `~`;
    /// - the bullet, a task's marks and the rule are `own`'s in that
    ///   place, or made of spaces, `-`, `*`, `+`, `_`, `=`, `.`, `,`, `;`,
    ///   `?`, `^`, `%` and the signs outside ASCII such a mark is drawn
    ///   with: dashes, bullets, arrows, mathematical operators such as
    ///   `≈`, `§`, `¶`, `°`, `±`, `×`, `÷`, `¬`, `«` and `»`, box drawing,
    ///   shapes, dingbats, the miscellaneous symbols and the emoji, each
    ///   of which shows as itself and folds into no ASCII under any of
    ///   Unicode's normalisations; nothing unseen, no space but the one,
    ///   and no form of a letter, a digit or a mark of punctuation,
    ///   full-width, small, vertical, enclosed or struck through, as `≠`
    ///   is;
    /// - no mark that is not `own`'s holds a sigil the profile breaks.
    ///
    /// Headings of hashes hold where `own` writes hashes at least as deep,
    /// as a target that reads no headings shows the hashes, where a `#`
    /// may start a tag or a channel's name.
    ///
    /// So no mark holds `<`, `>`, `[`, `]`, `(`, `)`, `&`, `:`, `/`, `@`,
    /// `!`, `#`, `$`, `|`, a quote, a backtick or a backslash: nothing a
    /// target reads as the start or the end of a mention, a link, a
    /// reference, code or an escape.
    ///
    /// ```
    /// use lunarlight_markdown::chat::{Escape, Links, Profile, ProfileError};
    ///
    /// let own = Profile::new(Escape::Backslash, Links::Bracketed);
    /// assert_eq!(own.bullet("* ").rule("* * *").held_to(&own), Ok(()));
    /// assert_eq!(own.bullet("@everyone ").held_to(&own), Err(ProfileError::Bullet));
    /// ```
    ///
    /// # Errors
    ///
    /// The first [`ProfileError`](super::ProfileError), in the order they are
    /// declared, that the profile has.
    pub fn held_to(&self, own: &Profile) -> Result<(), super::ProfileError> {
        super::held::held_to(self, own)
    }

    /// `markdown` as one message in this markup.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`](crate::Kind::TooLarge),
    /// [`Kind::TooDeep`](crate::Kind::TooDeep),
    /// [`Kind::TooManyLines`](crate::Kind::TooManyLines) and
    /// [`Kind::TooManyMarks`](crate::Kind::TooManyMarks) for Markdown past the
    /// profile's [`Limits`], and [`Kind::OpenBlock`](crate::Kind::OpenBlock),
    /// [`Kind::LooseUnderline`](crate::Kind::LooseUnderline),
    /// [`Kind::UnclearTitle`](crate::Kind::UnclearTitle) and
    /// [`Kind::Unfinished`](crate::Kind::Unfinished) for the four shapes of
    /// Markdown that [`parse`](crate::parse) refuses.
    pub fn convert(&self, markdown: &str) -> Result<Message, Error> {
        let blocks = super::events::read(markdown, self)?;
        Ok(super::write(
            self,
            blocks.iter().flat_map(|block| &block.events),
        ))
    }

    /// `text` shown as it is in this markup: nothing in it is read as
    /// markup, a mention or a link. For a title or a name put where markup
    /// is read.
    #[must_use]
    pub fn literal(&self, text: &str) -> Message {
        super::literal(self, text)
    }

    /// `markdown` in this markup, cut into the fewest parts that each fit
    /// the profile's [`length`](Self::length) and [`first`](Self::first):
    /// between blocks where it can, then between the blocks in a list or a
    /// quote, then at a line, a word and a grapheme.
    ///
    /// A cut never splits a grapheme or a link. A mark, a quote, a list or
    /// a code block cut in two is closed at the end of one part and opened
    /// again at the start of the next, so each part reads on its own. A
    /// code block keeps its language only where every line of it fits with
    /// the language named. There is always at least one part.
    ///
    /// A grapheme or a link, with what has to be written around it, that
    /// is longer than a part may be is dealt with as the profile's
    /// [`last_resort`](Self::last_resort) says: the text is refused, or the
    /// piece is cut after all, as [`LastResort::Cut`] tells.
    ///
    /// # Errors
    ///
    /// What [`convert`](Self::convert) refuses, and, unless the profile
    /// cuts as a last resort, [`Kind::TooNarrow`](crate::Kind::TooNarrow)
    /// where a piece that is never cut is longer than a part may be. The
    /// error is at the start of the block that holds it.
    pub fn chunk(&self, markdown: &str) -> Result<Vec<Message>, Error> {
        let limit = super::chunk::narrowest(self);
        super::chunk::chunk(
            self,
            markdown,
            &|message, part| self.fits(message, part),
            Some(limit),
        )
    }

    /// `markdown` in this markup, cut as [`chunk`](Self::chunk) cuts it,
    /// into the fewest parts that `fits` holds for, in place of the
    /// profile's lengths.
    ///
    /// For a target that bounds more than the message: the request it is
    /// sent in, with the message escaped as JSON, or the mail it is written
    /// into, with its header and each body encoded. Measuring that, rather
    /// than guessing from the text how large it grows, sends a text in as
    /// few parts as the bound holds. `fits` is asked of each part as it is
    /// written, with whether it is the first, and of a piece that is never
    /// cut as both, as it may land in either. It is asked many times, as
    /// the longest part that fits is searched for, so it is to be quick and
    /// to give the same answer for the same message. It holds for a longer
    /// message only where it holds for each shorter one, as a bound does.
    ///
    /// ```
    /// use lunarlight_markdown::chat::{Escape, Links, Part, Profile};
    /// use lunarlight_lines::Measure;
    ///
    /// let profile = Profile::new(Escape::Neutral, Links::Shown);
    /// // A part fits where the request it is sent in is at most 40 bytes.
    /// let fits = |message: &lunarlight_markdown::chat::Message, _: Part| {
    ///     let request = format!(r#"{{"content":"{}"}}"#, message.body());
    ///     request.len() <= 40
    /// };
    /// let parts = profile.chunk_fitting("one two three four five six seven", fits)?;
    /// let bodies: Vec<&str> = parts.iter().map(|part| part.body()).collect();
    /// assert_eq!(bodies, ["one two three four five", "six seven"]);
    /// # Ok::<(), lunarlight_markdown::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// What [`chunk`](Self::chunk) refuses, its
    /// [`Kind::TooNarrow`](crate::Kind::TooNarrow) with no limit, as only
    /// `fits` knows what fits. Under [`LastResort::Cut`], a character that
    /// `fits` holds for in no part is a part of its own.
    pub fn chunk_fitting(
        &self,
        markdown: &str,
        fits: impl Fn(&Message, Part) -> bool,
    ) -> Result<Vec<Message>, Error> {
        super::chunk::chunk(self, markdown, &fits, None)
    }

    /// `markdown` as one message in this markup, as
    /// [`convert`](Self::convert) writes it, or, where that refuses it, the
    /// whole text shown as it is, as [`literal`](Self::literal) writes it.
    /// For a caller that has to send something whatever the text holds:
    /// [`Written::refused`] says why the text was written as itself.
    #[must_use]
    pub fn convert_or_literal(&self, markdown: &str) -> Written<Message> {
        super::lenient::convert(self, markdown)
    }

    /// `markdown` in this markup, cut as [`chunk`](Self::chunk) cuts it
    /// with a piece no part holds cut as [`LastResort::Cut`] cuts it, or,
    /// where [`convert`](Self::convert) refuses it, the whole text shown as
    /// it is and cut as text: each part [`literal`](Self::literal) of the
    /// longest run that fits, ended at a line's end, else before a word,
    /// else between graphemes, else between characters, with the spaces
    /// and line ends at its edges left out. A character no part holds is a
    /// part of its own. It never fails, and there is always at least one
    /// part; [`Written::refused`] says why the text was written as itself.
    ///
    /// ```
    /// use lunarlight_markdown::Limits;
    /// use lunarlight_markdown::chat::{Escape, Links, Profile};
    /// use lunarlight_lines::Measure;
    ///
    /// let profile = Profile::new(Escape::Neutral, Links::Spelled)
    ///     .length(Measure::Chars, 12)
    ///     .limits(Limits::default().depth(2));
    /// let written = profile.chunk_or_literal("> > > deep quote\nand more text");
    /// let parts: Vec<&str> = written.written().iter().map(|part| part.body()).collect();
    /// assert_eq!(parts, ["> > > deep", "quote", "and more", "text"]);
    /// assert_eq!(written.refused().map(|why| why.kind()), Some("too_deep"));
    /// ```
    #[must_use]
    pub fn chunk_or_literal(&self, markdown: &str) -> Written<Vec<Message>> {
        super::lenient::chunk(self, markdown, &|message, part| self.fits(message, part))
    }

    /// `markdown` cut as [`chunk_or_literal`](Self::chunk_or_literal) cuts
    /// it, into parts that `fits` holds for, in place of the profile's
    /// lengths, as [`chunk_fitting`](Self::chunk_fitting) asks it. It never
    /// fails.
    #[must_use]
    pub fn chunk_fitting_or_literal(
        &self,
        markdown: &str,
        fits: impl Fn(&Message, Part) -> bool,
    ) -> Written<Vec<Message>> {
        super::lenient::chunk(self, markdown, &fits)
    }

    /// Whether `message` fits this profile's [`length`](Self::length) as
    /// the `part` it is to be, the first part within its
    /// [`first`](Self::first): the test [`chunk`](Self::chunk) cuts by, for a
    /// caller of [`chunk_fitting`](Self::chunk_fitting) that bounds more as
    /// well.
    #[must_use]
    pub fn fits(&self, message: &Message, part: Part) -> bool {
        let most = match part {
            Part::First => self.first,
            Part::Later => self.rest,
        };
        message.size(self.measure) <= most
    }
}

#[cfg(test)]
mod tests;
