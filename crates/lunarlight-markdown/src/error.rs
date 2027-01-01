//! Why a document, or its front matter, was refused, and where.

use std::fmt;

use lunarlight_lines::{Ends, Place, Reason, Refusal, on_line};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong. None of them holds a part of the document, as no
/// [`Reason`] does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The parser refused the document. Only MDX can be refused: a JSX tag
    /// or an expression that is never closed, a closing tag that closes
    /// another element than the one that is open, or an import or export
    /// that goes on to the end. [`Error::rule`] names the parser's rule.
    /// An element still open where a heading ends is refused here before
    /// the parser sees it, because the parser stops the process on that one.
    /// Where the parser panics on a text no guard knows, on a target where
    /// a panic unwinds, the text is refused as this at its start, with no
    /// rule.
    Syntax,
    /// A JSX element starts on one side of a link's bracket and ends on the
    /// other, as in `[<X>a](b)</X>`. The parser stops the process on this
    /// rather than refuse it, so it is looked for before the parser runs.
    /// Beside such an element, a JSX tag whose attribute value holds a
    /// bracket, a backtick or a brace is refused too, and with GitHub's
    /// additions one whose value ends in an address with a bracket straight
    /// after the tag: whether the two cross cannot be told then without the
    /// parse that would stop the process. So is a document in which a link
    /// may lead by a backtick, a brace or a `<`, in its destination, its
    /// title or its label, where its block holds a `<`, as what those start
    /// may hide a tag.
    /// So is an element across any `](` of an image that holds more than
    /// one, since which of them ends its description is not told either.
    Crossing,
    /// A list item starts where a fenced code block or an HTML block of an
    /// item before it is still open, and the two items are of different
    /// kinds of list, one ordered and one not, as in `1. ~~~` over `-`.
    /// The parser stops the process on this rather than read it. Two
    /// items of one kind of list are read. [`Error::at`] is the first line
    /// that starts a list item where a block may be open, which is the
    /// item itself where the document has one such line.
    OpenBlock,
    /// What may be a link whose text starts with a `^` and an image, as in
    /// `[^![a](b)](c)`, is in an image's description, which is read as text
    /// alone. With GitHub's additions the parser stops the process on such
    /// a link, and whether it is one cannot be told there. Every other such
    /// link is read.
    UnclearLink,
    /// Something is begun and not written whole, and the parser stops the
    /// process on it. In MDX it is a character reference with no `;` at the
    /// end of an attribute's value between quotes, as in `<a b="?c&d">`.
    /// Without MDX it is the opening mark of a `CDATA` section that breaks
    /// off, as in `<![CDA`, with no backslash before it.
    Unfinished,
    /// A line of `=` or `-` that may underline nothing, because a
    /// definition or another such line is straight before it, is followed
    /// by lines of text that end at an underline of their own, as in
    /// `[a]: b` over `---`, a line of text and `---`. The parser stops the
    /// process on these lines rather than read them. A blank line after
    /// the first underline makes them Markdown the parser reads.
    LooseUnderline,
    /// A line may open a block quote, a list item or a footnote's
    /// definition straight after a row of a table, and starts with what the
    /// parser may read on past its end for: a `<`, a `{` after spaces in
    /// MDX, or, on the last line of a text with no line end after it, a
    /// fence or a thematic break too short to be one, as in `a` over `-|`
    /// over `><`. In MDX, a line after a row that starts a tag or an
    /// expression it does not close is one too, where it or a line it is
    /// read on into may leave the table's containers. The parser takes such
    /// a line for a row of the table, within the container, and stops the
    /// process on what it built. A blank line after the table makes it
    /// Markdown the parser reads.
    UnendedTable,
    /// What may be the title or the label of a link or an image has a space
    /// or a tab before one of its line ends, which the parser stops the
    /// process on, and whether it is one cannot be told without that parse: it is
    /// in an image's description, which is read as text alone, or after
    /// one of two brackets that may each end it, or in square brackets
    /// around more than 999 bytes, which are a label only without the
    /// blank. Every other such title and label is read. With GitHub's
    /// additions, what may be an image's title or label over more than one
    /// line with an email address in it is refused too, as the parser stops
    /// on that as well. [`Error::at`] is the bracket before the title or the
    /// label, or the one that opens the label of more than 999 bytes.
    UnclearTitle,
    /// The front matter is not written in its language: YAML between `---`
    /// lines, TOML between `+++` lines.
    FrontMatter,
    /// YAML front matter holds what `lunarlight-yaml` refuses to read or to
    /// change, for the reason it names: a tag where tags are not taken, a
    /// merge key, a key written twice or one that is no scalar, a value
    /// reached through an anchor or an alias where one is set, and the
    /// others of [`lunarlight_yaml::Kind`]. Readers of YAML disagree on what
    /// such a text says, so a field read from it could be another reader's
    /// other field. Its name is the one `lunarlight-yaml` gives it. Only the
    /// `parse` feature reads front matter, so only it has this kind.
    #[cfg(feature = "parse")]
    Yaml(lunarlight_yaml::Kind),
    /// No field of the front matter has the path a caller asked for. In
    /// YAML, the path names no scalar: a key or an index that is not there,
    /// a step into a scalar, or a list or a mapping.
    NoField,
    /// The value cannot be written in the front matter so that it reads
    /// back as itself, with every other field as it was.
    Unwritable,
    /// The text is longer than the caller allows.
    TooLarge {
        /// The most bytes the caller allows.
        limit: usize,
    },
    /// The document, or the front matter, nests deeper than the caller
    /// allows.
    TooDeep {
        /// The deepest the caller allows.
        limit: usize,
    },
    /// The document has more lines than the parser reads in time: by
    /// default 10,240, and more where the caller allows more bytes than by
    /// default. A line that opens more than one list item or block quote
    /// counts once for each.
    TooManyLines {
        /// The most lines that are read.
        limit: usize,
    },
    /// A paragraph or a table of the document, or all of them together, has
    /// more marks for its length than the parser reads in time: brackets
    /// that open, asterisks, underscores, tildes, backticks, `<`s, line
    /// ends, runs of what may follow an address, and the `|`s and rows of a
    /// table. By default a paragraph of 64 KiB may have 512, and all tables
    /// together 6,144 `|`s and rows, and more where the caller allows more
    /// bytes than by default. An MDX document with more than 2,048
    /// tags open at once is refused as this too.
    TooManyMarks,
    /// A piece of a text that is never cut is longer than one part of it
    /// may be: a grapheme, a link, or a code block's fences with one
    /// grapheme between them. Cutting it would split a character or a
    /// link, or put a part past its limit, so the text is refused instead,
    /// unless the profile cuts as a last resort.
    TooNarrow {
        /// The most one part may be, as the profile measures it, or nothing
        /// where the caller's own test said what fits.
        limit: Option<usize>,
    },
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects. A
    /// refusal of YAML front matter is named as `lunarlight-yaml` names it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Crossing => "crossing",
            Self::OpenBlock => "open_block",
            Self::LooseUnderline => "loose_underline",
            Self::UnendedTable => "unended_table",
            Self::UnclearTitle => "unclear_title",
            Self::UnclearLink => "unclear_link",
            Self::Unfinished => "unfinished",
            Self::FrontMatter => "front_matter",
            #[cfg(feature = "parse")]
            Self::Yaml(kind) => kind.name(),
            Self::NoField => "no_field",
            Self::Unwritable => "unwritable",
            Self::TooLarge { .. } => "too_large",
            Self::TooDeep { .. } => "too_deep",
            Self::TooManyLines { .. } => "too_many_lines",
            Self::TooManyMarks => "too_many_marks",
            Self::TooNarrow { .. } => "too_narrow",
        }
    }
}

impl Kind {
    /// What it says, as a message, for a reader that says it within one of its
    /// own.
    #[must_use]
    pub fn message(self) -> Message<'static> {
        match self {
            Self::Syntax => messages::kind_syntax(),
            Self::Crossing => messages::kind_crossing(),
            Self::OpenBlock => messages::kind_open_block(),
            Self::LooseUnderline => messages::kind_loose_underline(),
            Self::UnendedTable => messages::kind_unended_table(),
            Self::UnclearTitle => messages::kind_unclear_title(),
            Self::UnclearLink => messages::kind_unclear_link(),
            Self::Unfinished => messages::kind_unfinished(),
            Self::FrontMatter => messages::kind_front_matter(),
            #[cfg(feature = "parse")]
            Self::Yaml(kind) => kind.message(),
            Self::NoField => messages::kind_no_field(),
            Self::Unwritable => messages::kind_unwritable(),
            Self::TooLarge { limit } => lunarlight_said::refused::text_too_long(limit).into(),
            Self::TooDeep { limit } => lunarlight_said::refused::too_deep(limit).into(),
            Self::TooManyLines { limit } => messages::kind_too_many_lines(limit),
            Self::TooManyMarks => messages::kind_too_many_marks(),
            Self::TooNarrow { limit: Some(limit) } => messages::kind_too_narrow(limit),
            Self::TooNarrow { limit: None } => messages::kind_too_narrow_unfit(),
        }
    }
}

lunarlight_said::says!(Kind);

/// A line ends at `\n`, `\r\n` or `\r`, as Markdown's lines do.
impl Reason for Kind {
    const ENDS: Ends = Ends::All;

    fn name(self) -> &'static str {
        Self::name(self)
    }
}

/// Why a text was refused, and where: a reader's [`Refusal`], and the
/// parser's rule where the parser refused it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Error {
    refusal: Refusal<Kind>,
    rule: Option<Box<str>>,
}

impl Error {
    /// The error of `kind` at byte `at` of `text`.
    #[cfg(any(feature = "parse", feature = "html"))]
    pub(crate) fn new(kind: Kind, text: &str, at: usize) -> Self {
        Self {
            refusal: Refusal::new(kind, text, at),
            rule: None,
        }
    }

    /// The error the parser gave for `text`, with the name of its rule.
    ///
    /// The parser's own sentence is left out: it quotes the document, a
    /// tag's name for one.
    #[cfg(feature = "parse")]
    pub(crate) fn parser(text: &str, message: &markdown::message::Message) -> Self {
        let at = message.place.as_deref().map_or(0, |place| match place {
            markdown::message::Place::Position(position) => position.start.offset,
            markdown::message::Place::Point(point) => point.offset,
        });
        Self {
            rule: Some(message.rule_id.as_str().into()),
            ..Self::new(Kind::Syntax, text, at)
        }
    }

    /// This error, of a text read in place of a part of `text`, at byte
    /// `at` of `text`, where that part is. Its kind and its rule stay.
    #[cfg(feature = "parse")]
    pub(crate) fn moved(self, text: &str, at: usize) -> Self {
        Self {
            rule: self.rule,
            ..Self::new(self.refusal.reason(), text, at)
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.refusal.reason()
    }

    /// What is wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        self.refusal.kind()
    }

    /// Where it is, in bytes from the start of the text: the start of the
    /// part that is wrong, or where the text passes a limit.
    #[must_use]
    pub const fn at(&self) -> usize {
        self.refusal.at()
    }

    /// The line [`at`](Self::at) is on, counted from one. A line ends at
    /// `\n`, `\r\n` or `\r`, as Markdown's lines do.
    #[must_use]
    pub const fn line(&self) -> usize {
        self.refusal.line()
    }

    /// The byte and its line, as one [`Place`].
    #[must_use]
    pub const fn place(&self) -> Place {
        self.refusal.place()
    }

    /// The name of the parser's rule a [`Kind::Syntax`] error breaks, such
    /// as `end-tag-mismatch`. The names are the parser's, and none of them
    /// quotes the document.
    #[must_use]
    pub fn rule(&self) -> Option<&str> {
        self.rule.as_deref()
    }
}

impl Error {
    /// `line 3: `, the kind's sentence, and the parser's rule after it.
    fn message(&self) -> Message<'static> {
        let placed = on_line(self.line(), &self.reason().message()).into_owned();
        match &self.rule {
            Some(rule) => messages::part_rule(&placed, rule).into_owned(),
            None => placed,
        }
    }
}

lunarlight_said::says!(Error);

/// The kind, the byte, the line and the rule, each a field of its own, as a
/// log reads them.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.refusal.reason())
            .field("at", &self.refusal.at())
            .field("line", &self.refusal.line())
            .field("rule", &self.rule)
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests;
