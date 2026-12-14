//! A glob, read once and matched against paths.

use std::fmt;
use std::str::{Chars, FromStr};

use crate::Error;

/// The most bytes of a glob that are read, unless the caller's [`Limits`]
/// say otherwise: the longest path Linux takes. A glob is written by a
/// person, in a configuration, and one this long is not naming paths any
/// more.
pub const MOST_BYTES: usize = 4096;

/// The largest product of two globs' lengths, each in bytes and one more,
/// that [`Glob::overlaps`] works out, unless the caller's [`Limits`] say
/// otherwise: that of two globs of [`MOST_BYTES`] each, so that any two
/// globs the reader's own limits take are compared exactly.
pub const MOST_PRODUCT: usize = 16_785_409;

/// The most bytes a named slot takes of a path, unless the caller's
/// [`Limits`] say otherwise: the longest name most file systems give a file,
/// as a slot is part of one segment. The predicate a caller asks of a slot
/// is asked of every text it may take, so the bound keeps that to a number
/// for each character of the path.
pub const MOST_SLOT: usize = 255;

/// What stands for any run of characters within one segment.
const STAR: char = '*';
/// What stands for any one character of a segment.
const ONE: char = '?';
/// The segment that stands for any number of segments.
const DEEP: &str = "**";
/// What parts the segments of a path.
const SLASH: char = '/';
/// What opens a class, with [`Options::classes`].
const OPEN: char = '[';
/// What closes a class.
const CLOSE: char = ']';
/// What takes the next character as itself, with [`Options::escapes`].
const ESCAPE: char = '\\';
/// What opens a named slot, with [`Options::slots`].
const SLOT_OPEN: char = '{';
/// What closes a named slot.
const SLOT_CLOSE: char = '}';
/// What parts a slot's name from its form: `{name:word}`.
const FORM: char = ':';
/// The form of a slot that is a word.
const WORD: &str = "word";

/// How long a glob may be, and how long two may be that are compared.
///
/// Matching takes time in proportion to the glob's length times the
/// path's, so the bound on a glob's length is what bounds it: a caller
/// whose globs are written by its own users, and longer than a path can
/// be, raises it, as far as `usize::MAX`, which takes any glob in memory.
///
/// Comparing two globs ([`Glob::overlaps`]) takes time in proportion to
/// the product of their lengths, and memory in proportion to one of them,
/// so it has a bound of its own, on that product: past it, the two are
/// said to overlap without being compared. That is the cautious answer for
/// a caller that keeps rules apart by it, which then refuses the two as it
/// refuses two that do overlap. Two globs read with different limits are
/// held to the lower bound of the two.
///
/// A named slot ([`Options::slots`]) takes no more than its own bound of a
/// path: what the caller's predicate is asked of is a text the slot may take,
/// so a path is matched in time that grows with the bound as well.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    product: usize,
    slot: usize,
}

impl Limits {
    /// The reader's own limits: a glob of at most [`MOST_BYTES`], compared
    /// with another where the product of their lengths, each one more, is
    /// at most [`MOST_PRODUCT`], whose named slots take at most
    /// [`MOST_SLOT`] bytes each.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: MOST_BYTES,
            product: MOST_PRODUCT,
            slot: MOST_SLOT,
        }
    }

    /// The same limits, reading a glob of at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, comparing two globs where the product of their
    /// lengths in bytes, each one more, is at most `product`.
    #[must_use]
    pub const fn product(mut self, product: usize) -> Self {
        self.product = product;
        self
    }

    /// The same limits, a named slot taking at most `bytes` bytes of a
    /// path.
    #[must_use]
    pub const fn slot(mut self, bytes: usize) -> Self {
        self.slot = bytes;
        self
    }

    /// The most bytes of a glob.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most bytes of a path a named slot takes.
    #[must_use]
    pub const fn most_slot(self) -> usize {
        self.slot
    }

    /// The largest product of two globs' lengths, each one more, that are
    /// compared.
    #[must_use]
    pub const fn most_product(self) -> usize {
        self.product
    }
}

impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// How a glob is read. [`Options::new`] reads a path glob, whose `**`
/// segment crosses directories and which may name any path, and in which
/// `[` and `\\` stand for themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Options {
    deep: bool,
    confined: bool,
    segments: bool,
    syntax: Syntax,
    limits: Limits,
}

/// What a glob's characters may say beyond its wildcards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Syntax {
    classes: Classes,
    /// Whether `\\` takes the next character as itself.
    escapes: bool,
    /// Whether `{name}` is a named slot.
    slots: bool,
}

/// How a glob's classes are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Classes {
    /// Whether `[...]` is a class.
    read: bool,
    /// Whether a class written wrongly is refused.
    strict: bool,
}

impl Options {
    /// A path glob: `**` as a whole segment crosses directories, and the
    /// glob may name a path outside its root.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            deep: true,
            confined: false,
            segments: true,
            syntax: Syntax {
                classes: Classes {
                    read: false,
                    strict: false,
                },
                escapes: false,
                slots: false,
            },
            limits: Limits::new(),
        }
    }

    /// Whether a segment that is `**` alone stands for any number of
    /// segments. Without it, `**` is a `*` like any other run of stars, and
    /// a path matches only where it has as many segments as the glob: what
    /// a pattern over a claim such as `org/repo` wants, where `org/*` must
    /// never take `org/a/b`.
    #[must_use]
    pub const fn deep(mut self, deep: bool) -> Self {
        self.deep = deep;
        self
    }

    /// Whether the glob is read over paths, parted into segments by `/`, or
    /// over a name, in which `/` is a character like any other: a branch
    /// such as `review/1`, an environment, a version. Over a name, `*`, `?`
    /// and a class take a `/`, `**` is a `*`, [`Glob::base`] is what the
    /// glob spells before its first wildcard, and [`Glob::depth`] is
    /// `None`. On by default.
    #[must_use]
    pub const fn segments(mut self, segments: bool) -> Self {
        self.segments = segments;
        self
    }

    /// Whether a class that is written wrongly is refused rather than read
    /// as a reader of `fnmatch` reads it: a `[` its segment never closes,
    /// which would stand for itself, `[]` and `[!]` among them, is
    /// [`Error::Unclosed`], and a range whose end is below its start, which
    /// would hold nothing, is [`Error::Backward`]. Where slots are read, a
    /// slot written with a form other than `word`, such as `{to:wrod}`,
    /// which would stand for itself, is [`Error::UnknownForm`]. Each is a
    /// typo more often than a meaning, and a configuration that holds one
    /// is better told when it is read. It says nothing of classes or slots
    /// where they are not read. Off by default, so that a glob written for
    /// `fnmatch`, as GitLab's ownership files are, is read as `fnmatch`
    /// reads it.
    #[must_use]
    pub const fn strict(mut self, strict: bool) -> Self {
        self.syntax.classes.strict = strict;
        self
    }

    /// How long a glob may be: [`Limits::new`] unless given.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// Whether the glob is kept below its root: it is refused where it
    /// names a path that leaves it, as [`stays_below`] says, and it matches
    /// no path that leaves it, whatever its wildcards would take.
    #[must_use]
    pub const fn confined(mut self, confined: bool) -> Self {
        self.confined = confined;
        self
    }

    /// Whether `[...]` is a class: any one character of a segment that is
    /// among its members, or, where `!` or `^` opens it, any one that is
    /// not. A member is a character or a range such as `a-z`; a `]` right
    /// after the opening, or after its `!` or `^`, is a member, and so is a
    /// `-` first or last. A range is by Unicode scalar value, and one whose
    /// end is below its start holds nothing, unless the glob is read
    /// [`strict`](Self::strict)ly. Over paths, a class never takes a `/`,
    /// negated or not, and ends within its segment: a `[` that its segment
    /// never closes stands for itself. Off by default, so that a glob
    /// means the same to every reader that does not ask for classes, and a
    /// name with brackets in it is matched as it is written.
    #[must_use]
    pub const fn classes(mut self, classes: bool) -> Self {
        self.syntax.classes.read = classes;
        self
    }

    /// Whether a `\` takes the character after it as itself, so that
    /// `\*` is a star and `\[` a bracket, inside a class too. A `\` that
    /// ends its segment escapes nothing and stands for itself: a `/` is
    /// always a separator. Off by default, so that `\` is a character like
    /// any other. A [`confined`](Self::confined) glob refuses every `\`,
    /// as a path that stays below its root holds none.
    #[must_use]
    pub const fn escapes(mut self, escapes: bool) -> Self {
        self.syntax.escapes = escapes;
        self
    }

    /// Whether `{name}` is a named slot: any run of characters within one
    /// segment, as a `*` is, which the caller names, so that a match says
    /// what it took by that name and a predicate the caller gives is asked
    /// whether the slot may take it ([`Glob::captures_with`]): a `{locale}`
    /// that takes only a language the caller has, as in
    /// `lang/{locale}/*.php`.
    ///
    /// A name is one or more ASCII letters, digits and `_`, and a `{` that
    /// opens no such name and its `}` stands for itself, so a choice such
    /// as `{a,b}` is never read. Two slots may have one name, and each is
    /// asked of on its own. A slot takes at most [`Limits::most_slot`]
    /// bytes. With [`escapes`](Self::escapes), `\{` is a brace. Off by
    /// default, so that a glob means the same to every reader that does not
    /// ask for slots, and a name with braces in it is matched as it is
    /// written.
    ///
    /// `{name:word}` is a word: the whole run of one or more characters up
    /// to white space, a `/` over paths, or the end, never part of one, as
    /// a version in a title is, `{to:word}` in `* to {to:word}`. Whether it
    /// may end where it does is told by the character after it alone, so
    /// it costs what a `*` costs, however long the path: it is never asked
    /// of a predicate, and takes any number of bytes.
    #[must_use]
    pub const fn slots(mut self, slots: bool) -> Self {
        self.syntax.slots = slots;
        self
    }
}

impl Default for Options {
    fn default() -> Self {
        Self::new()
    }
}

/// One step of a glob, which a path is walked through a character at a
/// time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Token {
    /// The character itself.
    Char(char),
    /// Any one character but `/`, or any at all over a name.
    One,
    /// Any run of characters without `/`, none included, or any run at all
    /// over a name.
    Star,
    /// Nothing, or a leap past the tokens before the place it names. A
    /// `**/` before more of the glob is this leap, then [`Token::Rest`] and
    /// a `/`: no segment at all, or any run of them, each with the `/`
    /// after it.
    Skip(usize),
    /// Anything at all, `/` included: `**` as the last segment, and the
    /// segments of a `**/`.
    Rest,
    /// Any one character, but `/` over paths, that the class of this place in
    /// [`Glob`]'s classes takes.
    Class(usize),
    /// A run of characters, as [`Token::Star`] takes it, named by the slot
    /// of this place in [`Glob`]'s slots.
    Slot(usize),
    /// A word: the whole run of one or more characters up to white space,
    /// a `/` over paths, or the end, named by the slot of this place in
    /// [`Glob`]'s slots.
    Word(usize),
}

/// Whether a word takes `character`: anything but white space, and over
/// paths, but a `/`.
fn in_word(character: char, segments: bool) -> bool {
    !(character.is_whitespace() || (segments && character == SLASH))
}

/// A class, `[a-z]` or `[!.]`: the characters it is written with, each a
/// range, and whether it takes those or every other.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Class {
    negated: bool,
    ranges: Vec<(char, char)>,
}

impl Class {
    /// Whether it takes `character`: never a `/` where the glob is read
    /// over segments.
    fn takes(&self, character: char, segments: bool) -> bool {
        let member = self
            .ranges
            .iter()
            .any(|&(low, high)| (low..=high).contains(&character));
        !(segments && character == SLASH) && member != self.negated
    }

    /// The characters it takes, as ranges of scalar values in order, none
    /// touching another: [`Class::takes`] as a set.
    fn set(&self, segments: bool) -> Vec<(u32, u32)> {
        let members = normal(
            self.ranges
                .iter()
                .map(|&(low, high)| (u32::from(low), u32::from(high))),
        );
        let taken = if self.negated {
            without(&ANY, &members)
        } else {
            // A range written across the surrogates, `[\u{D7FF}-\u{E000}]`,
            // holds no more than the characters on either side of them: a
            // path is text, and holds no surrogate.
            without(&members, &[SURROGATES])
        };
        if segments {
            without(&taken, &[SLASH_RANGE])
        } else {
            taken
        }
    }

    /// The class `characters` hold after its `[`, up to its `]`, and the
    /// characters after it; `None` where it never closes.
    fn read(mut characters: Chars<'_>, escapes: bool) -> Option<(Self, Chars<'_>)> {
        let mut ahead = characters.clone();
        let negated = matches!(ahead.next(), Some('!' | '^'));
        if negated {
            characters = ahead;
        }
        let mut ranges = Vec::new();
        let mut first = true;
        loop {
            let written = characters.next()?;
            if written == CLOSE && !first {
                return Some((Self { negated, ranges }, characters));
            }
            first = false;
            let low = escaped(written, &mut characters, escapes)?;
            let mut ahead = characters.clone();
            let high = match (ahead.next(), ahead.next()) {
                (Some('-'), Some(end)) if end != CLOSE => {
                    let high = escaped(end, &mut ahead, escapes)?;
                    characters = ahead;
                    high
                }
                _ => low,
            };
            ranges.push((low, high));
        }
    }
}

/// The character `written` stands for in a class: where it is an escape,
/// the one after it, which `characters` give; `None` where there is none.
fn escaped(written: char, characters: &mut Chars<'_>, escapes: bool) -> Option<char> {
    if escapes && written == ESCAPE {
        characters.next()
    } else {
        Some(written)
    }
}

/// The largest Unicode scalar value.
const LAST: u32 = 0x0010_FFFF;
/// The code points that are no character, which no text holds: the halves
/// of a pair in UTF-16.
const SURROGATES: (u32, u32) = (0xD800, 0xDFFF);
/// Every character, as ranges of scalar values: every code point but the
/// surrogates, so that a wildcard and a negated class meet another only
/// where a path can.
const ANY: [(u32, u32); 2] = [(0, 0xD7FF), (0xE000, LAST)];
/// A `/`, as a range of scalar values.
const SLASH_RANGE: (u32, u32) = (SLASH as u32, SLASH as u32);

/// `ranges` in order, each joined with any it touches, and none whose end
/// is below its start: those hold nothing.
fn normal(ranges: impl Iterator<Item = (u32, u32)>) -> Vec<(u32, u32)> {
    let mut sorted: Vec<(u32, u32)> = ranges.filter(|(low, high)| low <= high).collect();
    sorted.sort_unstable();
    let mut joined: Vec<(u32, u32)> = Vec::with_capacity(sorted.len());
    for (low, high) in sorted {
        match joined.last_mut() {
            Some(last) if low <= last.1.saturating_add(1) => last.1 = last.1.max(high),
            _ => joined.push((low, high)),
        }
    }
    joined
}

/// The values of `from` that are not in `taken`, both in order as
/// [`normal`] writes them.
fn without(from: &[(u32, u32)], taken: &[(u32, u32)]) -> Vec<(u32, u32)> {
    let mut left = Vec::with_capacity(from.len().saturating_add(taken.len()));
    for &(low, high) in from {
        let mut start = low;
        for &(cut_low, cut_high) in taken {
            if cut_high < start || cut_low > high {
                continue;
            }
            if cut_low > start {
                left.push((start, cut_low.saturating_sub(1)));
            }
            // Once `start` is past `high`, every cut after this one begins
            // past it too, as `taken` is in order and none of its ranges
            // touches another: those cuts are passed over above.
            start = cut_high.saturating_add(1);
        }
        if start <= high {
            left.push((start, high));
        }
    }
    left
}

/// The classes and the names of the slots of a glob, each named by its
/// place among them.
#[derive(Default)]
struct Parts {
    classes: Vec<Class>,
    slots: Vec<String>,
}

/// What the characters after a slot's `{` hold.
enum Slot<'c> {
    /// A slot of `name`, a word where `word`, and the characters after its
    /// `}`.
    Read {
        name: String,
        word: bool,
        after: Chars<'c>,
    },
    /// A name and a form other than `word`: `{to:wrod}`.
    Unknown,
    /// No name and its `}`, or no form: the `{` stands for itself.
    Itself,
}

/// Whether a slot's name or form may hold `character`: an ASCII letter, a
/// digit or `_`.
const fn named(character: char) -> bool {
    character.is_ascii_alphanumeric() || character == '_'
}

/// The slot `characters` hold after its `{`, up to its `}`.
fn slot(mut characters: Chars<'_>) -> Slot<'_> {
    let mut name = String::new();
    loop {
        match characters.next() {
            Some(SLOT_CLOSE) if !name.is_empty() => {
                return Slot::Read {
                    name,
                    word: false,
                    after: characters,
                };
            }
            Some(FORM) if !name.is_empty() => return form(name, characters),
            Some(character) if named(character) => name.push(character),
            _ => return Slot::Itself,
        }
    }
}

/// The slot of `name` whose form `characters` hold after its `:`, up to its
/// `}`.
fn form(name: String, mut characters: Chars<'_>) -> Slot<'_> {
    let mut written = String::new();
    loop {
        match characters.next() {
            Some(SLOT_CLOSE) if written == WORD => {
                return Slot::Read {
                    name,
                    word: true,
                    after: characters,
                };
            }
            Some(SLOT_CLOSE) if !written.is_empty() => return Slot::Unknown,
            Some(character) if named(character) => written.push(character),
            _ => return Slot::Itself,
        }
    }
}

/// The tokens of one segment, which starts `offset` bytes into its glob,
/// read as `options` say, added to `tokens`, each class and slot added to
/// `parts`.
///
/// # Errors
///
/// Where `options` are strict, [`Error::Unclosed`] for a class that never
/// closes, [`Error::Backward`] for a range whose end is below its start,
/// and [`Error::UnknownForm`] for a slot of a form other than `word`.
fn segment(
    text: &str,
    offset: usize,
    options: Options,
    tokens: &mut Vec<Token>,
    parts: &mut Parts,
) -> Result<(), Error> {
    let mut characters = text.chars();
    while let Some(written) = characters.next() {
        let token = match written {
            STAR => Token::Star,
            ONE => Token::One,
            ESCAPE if options.syntax.escapes => Token::Char(characters.next().unwrap_or(ESCAPE)),
            OPEN if options.syntax.classes.read => {
                match Class::read(characters.clone(), options.syntax.escapes) {
                    Some((class, after)) => {
                        let backward = class.ranges.iter().any(|(low, high)| low > high);
                        if options.syntax.classes.strict && backward {
                            return Err(Error::Backward);
                        }
                        characters = after;
                        parts.classes.push(class);
                        Token::Class(parts.classes.len().saturating_sub(1))
                    }
                    None if options.syntax.classes.strict => return Err(Error::Unclosed),
                    None => Token::Char(OPEN),
                }
            }
            SLOT_OPEN if options.syntax.slots => match slot(characters.clone()) {
                Slot::Read { name, word, after } => {
                    characters = after;
                    parts.slots.push(name);
                    let at = parts.slots.len().saturating_sub(1);
                    if word {
                        Token::Word(at)
                    } else {
                        Token::Slot(at)
                    }
                }
                Slot::Unknown if options.syntax.classes.strict => {
                    // Where its `{` is in the glob: what of the segment is
                    // read, but the `{`.
                    let read = text.len().saturating_sub(characters.as_str().len());
                    return Err(Error::UnknownForm {
                        at: offset.saturating_add(read.saturating_sub(1)),
                    });
                }
                Slot::Unknown | Slot::Itself => Token::Char(SLOT_OPEN),
            },
            other => Token::Char(other),
        };
        // A run of stars is one star: both take the same runs.
        if !(token == Token::Star && tokens.last() == Some(&Token::Star)) {
            tokens.push(token);
        }
    }
    Ok(())
}

/// A pattern over paths: `*` stands for any run of characters within one
/// segment, `?` for any one character of a segment, and a segment that is
/// `**` alone for any number of segments.
///
/// A path is matched whole, as it is written: segments are parted by `/`,
/// case counts, and nothing is normalised, so `./a` is not `a`. Every
/// other character, `[`, `]`, `\`, `!` and `{` among them, stands for
/// itself, unless [`Options::classes`] reads `[...]` as a class,
/// [`Options::escapes`] reads `\` as an escape or [`Options::slots`] reads
/// `{name}` as a named slot. A leading `.` is a
/// character like any other, so `*` and a class take `.env`.
///
/// `**` is a deep segment only where it is a whole segment, and only with
/// [`Options::deep`], which is on by default, as gitignore reads it:
///
/// - `**/b`, first, is `b` in any directory, the root included;
/// - `a/**/b`, between, is `a/b`, `a/x/b`, `a/x/y/b`;
/// - `a/**`, last, is everything below `a`, and not `a` itself;
/// - `**` alone is every path.
///
/// Any other run of stars, `a**` or `***`, is one `*`.
///
/// A glob holds at most [`MOST_BYTES`], unless its [`Limits`] say
/// otherwise. Matching never backtracks: it walks
/// the path once, keeping every place in the glob the path so far can have
/// reached, so it takes time in proportion to the glob's length times the
/// path's, whatever the glob holds: a class is asked about each of its
/// members, and its members are part of the glob's length. A run of `**`
/// segments costs no more than one. A named slot keeps a place for each
/// byte it may have started at, so it costs as many times more as
/// [`Limits::most_slot`] says; a word, `{name:word}`, costs what a `*`
/// costs.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Glob {
    written: String,
    tokens: Vec<Token>,
    /// The classes its [`Token::Class`]es name, in the order written.
    classes: Vec<Class>,
    /// The names of its slots, which its [`Token::Slot`]s name, in the
    /// order written.
    slots: Vec<String>,
    /// The most bytes of a path a slot takes.
    slot: usize,
    /// Its leading segments that hold no wildcard, as the characters they
    /// stand for.
    base: String,
    /// How many segments a path it matches has, where that is fixed.
    depth: Option<usize>,
    confined: bool,
    /// Whether it is read over segments, so that no wildcard takes a `/`.
    segments: bool,
    /// The largest product of its length and another's, each one more,
    /// that [`Glob::overlaps`] works out.
    product: usize,
}

impl Glob {
    /// The path glob `text`, read with [`Options::new`].
    ///
    /// # Errors
    ///
    /// [`Error::TooLong`] where it is longer than [`MOST_BYTES`].
    pub fn new(text: &str) -> Result<Self, Error> {
        Self::with(text, Options::new())
    }

    /// The glob `text`, read as `options` say.
    ///
    /// # Errors
    ///
    /// [`Error::TooLong`] where it is longer than its [`Limits`] take,
    /// where it is [`confined`](Options::confined), the reason it leaves
    /// its root, and where it is [`strict`](Options::strict), a class that
    /// is written wrongly or a slot of a form other than `word`.
    pub fn with(text: &str, options: Options) -> Result<Self, Error> {
        let most = options.limits.most_bytes();
        if text.len() > most {
            return Err(Error::TooLong {
                length: text.len(),
                most,
            });
        }
        if options.confined {
            stays_below(text)?;
        }
        if !options.segments {
            return Self::over_a_name(text, options);
        }
        let segments: Vec<&str> = text.split(SLASH).collect();
        let last = segments.len().saturating_sub(1);
        let mut tokens = Vec::with_capacity(text.len());
        let mut parts = Parts::default();
        let mut literal = Vec::new();
        let mut wild = false;
        let mut deep = false;
        let mut directories = false;
        // Where the next segment starts in the glob, in bytes.
        let mut start = 0_usize;
        for (at, written) in segments.iter().enumerate() {
            let offset = start;
            start = start.saturating_add(written.len()).saturating_add(1);
            // The `/` before this segment, unless the `**/` before it took it.
            if at > 0 && !directories {
                tokens.push(Token::Char(SLASH));
            }
            directories = options.deep && *written == DEEP && at != last;
            if directories {
                deep = true;
                wild = true;
                let past = tokens.len().saturating_add(3);
                tokens.extend([Token::Skip(past), Token::Rest, Token::Char(SLASH)]);
                continue;
            }
            if options.deep && *written == DEEP {
                deep = true;
                wild = true;
                tokens.push(Token::Rest);
                continue;
            }
            let from = tokens.len();
            segment(written, offset, options, &mut tokens, &mut parts)?;
            let read = tokens.get(from..).unwrap_or_default();
            let characters = read.iter().map_while(|token| match *token {
                Token::Char(character) => Some(character),
                _ => None,
            });
            let spelt: String = characters.collect();
            wild = wild || spelt.chars().count() != read.len();
            if !wild {
                literal.push(spelt);
            }
        }
        Ok(Self {
            written: text.to_owned(),
            tokens,
            classes: parts.classes,
            slots: parts.slots,
            slot: options.limits.most_slot(),
            base: literal.join("/"),
            depth: (!deep).then_some(segments.len()),
            confined: options.confined,
            segments: true,
            product: options.limits.most_product(),
        })
    }

    /// The glob `text` read over a name, in which `/` is a character like
    /// any other and `**` is a `*`.
    fn over_a_name(text: &str, options: Options) -> Result<Self, Error> {
        let mut tokens = Vec::with_capacity(text.len());
        let mut parts = Parts::default();
        segment(text, 0, options, &mut tokens, &mut parts)?;
        let base = tokens
            .iter()
            .map_while(|token| match *token {
                Token::Char(character) => Some(character),
                _ => None,
            })
            .collect();
        Ok(Self {
            written: text.to_owned(),
            tokens,
            classes: parts.classes,
            slots: parts.slots,
            slot: options.limits.most_slot(),
            base,
            depth: None,
            confined: options.confined,
            segments: false,
            product: options.limits.most_product(),
        })
    }

    /// The glob, as it is written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.written
    }

    /// Whether it holds no wildcard, so that it matches one path alone: the
    /// path written as the glob is, or, with [`Options::escapes`], as its
    /// characters spell it once each escape is read.
    #[must_use]
    pub fn is_literal(&self) -> bool {
        self.tokens
            .iter()
            .all(|token| matches!(token, Token::Char(_)))
    }

    /// How many characters every path it matches holds as the glob writes
    /// them: each character that stands for itself, an escaped one as the
    /// character it escapes, and each `/` that parts two segments, but the
    /// `/` after a deep `**`, which a path may not hold. A wildcard and a
    /// class count none.
    ///
    /// Beside [`Glob::is_literal`], it says how narrow a glob is, for a
    /// caller that orders globs from the most to the least narrow:
    /// `src/*.rs` holds seven, and `*.rs` three.
    #[must_use]
    pub fn literal_characters(&self) -> usize {
        let leaped: Vec<usize> = self
            .tokens
            .iter()
            .filter_map(|token| match *token {
                Token::Skip(past) => Some(past.saturating_sub(1)),
                _ => None,
            })
            .collect();
        self.tokens
            .iter()
            .enumerate()
            .filter(|(at, token)| matches!(token, Token::Char(_)) && !leaped.contains(at))
            .count()
    }

    /// Whether a path matches both this glob and `other`: worked out exactly,
    /// by walking the two globs side by side over every character either
    /// could take, so it takes time in proportion to the product of their
    /// lengths, memory in proportion to the length of `other`, and never
    /// tries a path.
    ///
    /// It judges by what each glob's wildcards and classes take: two
    /// [`confined`](Options::confined) globs that would share only a path
    /// that leaves their root are said to overlap, a named slot is a `*`,
    /// whatever a predicate would refuse and however long its text, so is a
    /// word, whatever follows it, and a glob read over a name is compared
    /// with one read over segments as each reads a `/`.
    ///
    /// Where the product of their lengths in bytes, each one more, is past
    /// the lower of their [`Limits::most_product`], they are said to
    /// overlap without being compared: the cautious answer, which a caller
    /// that keeps rules apart refuses as it refuses an overlap.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        let product = self
            .written
            .len()
            .saturating_add(1)
            .saturating_mul(other.written.len().saturating_add(1));
        product > self.product.min(other.product) || self.meets(other)
    }

    /// The directory every path it matches is in or is: its segments before
    /// the first that holds a wildcard, `src` of `src/**/*.rs`, and the
    /// whole glob where it holds none. Empty where its first segment holds
    /// one. A class is a wildcard, and an escape is the character it
    /// escapes, so `a\\*b/*` has the base `a*b`. A walk that looks for its
    /// paths starts here.
    #[must_use]
    pub fn base(&self) -> &str {
        &self.base
    }

    /// How many segments every path it matches has, or `None` where a deep
    /// `**` lets a path have any number. A walk that looks for its paths
    /// goes no deeper.
    #[must_use]
    pub const fn depth(&self) -> Option<usize> {
        self.depth
    }

    /// Whether the whole of `path` matches it.
    ///
    /// A confined glob matches no path that leaves its root, as
    /// [`stays_below`] says, so `*/x` never takes `../x`. A named slot
    /// takes any text a `*` would, of at most [`Limits::most_slot`] bytes,
    /// and a word the whole run up to white space, a `/` or the end.
    #[must_use]
    pub fn matches(&self, path: &str) -> bool {
        if self.confined && stays_below(path).is_err() {
            return false;
        }
        // A slot's bound is kept by where it started, and a word's end by
        // the character after it, which only the walk that captures holds.
        if !self.slots.is_empty() {
            return self.captures(path).is_some();
        }
        // Every place in the glob the path so far can have reached. The
        // place past the last token is the end.
        let mut reached = vec![false; self.tokens.len().saturating_add(1)];
        let mut next = reached.clone();
        if let Some(start) = reached.first_mut() {
            *start = true;
        }
        self.skip_empty(&mut reached);
        for character in path.chars() {
            next.fill(false);
            let places = reached.iter().zip(&self.tokens).enumerate();
            for (at, (_, token)) in places.filter(|(_, (here, _))| **here) {
                let after = at.saturating_add(1);
                let (stay, on) = match *token {
                    Token::Char(wanted) => (false, wanted == character),
                    Token::One => (false, !self.segments || character != SLASH),
                    Token::Class(at) => (
                        false,
                        self.classes
                            .get(at)
                            .is_some_and(|class| class.takes(character, self.segments)),
                    ),
                    Token::Star | Token::Slot(_) | Token::Word(_) => {
                        (!self.segments || character != SLASH, false)
                    }
                    Token::Skip(_) => (false, false),
                    Token::Rest => (true, false),
                };
                for (place, taken) in [(at, stay), (after, on)] {
                    if let (true, Some(cell)) = (taken, next.get_mut(place)) {
                        *cell = true;
                    }
                }
            }
            self.skip_empty(&mut next);
            if !next.contains(&true) {
                return false;
            }
            std::mem::swap(&mut reached, &mut next);
        }
        reached.last().copied().unwrap_or_default()
    }

    /// Adds to `reached` every place past a token that may take nothing.
    /// Each such token leads only to places after it, so one pass from the
    /// first place to the last finds them all.
    fn skip_empty(&self, reached: &mut [bool]) {
        for (at, token) in self.tokens.iter().enumerate() {
            if reached.get(at) != Some(&true) {
                continue;
            }
            let leap = match *token {
                Token::Skip(past) => Some(past),
                Token::Star | Token::Rest | Token::Slot(_) | Token::Word(_) => None,
                Token::Char(_) | Token::One | Token::Class(_) => continue,
            };
            for place in [Some(at.saturating_add(1)), leap].into_iter().flatten() {
                if let Some(cell) = reached.get_mut(place) {
                    *cell = true;
                }
            }
        }
    }
}

/// Shows the glob as it is written: a glob names paths, never a secret.
impl fmt::Debug for Glob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Glob").field(&self.written).finish()
    }
}

impl fmt::Display for Glob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.written)
    }
}

impl FromStr for Glob {
    type Err = Error;

    /// The path glob `text`, read with [`Options::new`].
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::new(text)
    }
}

/// Whether `path`, read from a directory, stays below it.
///
/// A path that stays below is relative, parted by `/`, and climbs through
/// no `..`. One that starts at the root of a file system, with `/` or `\`
/// or a drive such as `C:`, leaves, and so does one with a `..` segment,
/// even where a segment before it would take it back: `a/../b` is refused
/// rather than worked out, since what `a` is, a link among them, is the
/// file system's to say. A `\` anywhere is refused, as one file system reads
/// it as a separator and another as a character of a name. Empty and `.`
/// segments stay where they are, and are let through.
///
/// # Errors
///
/// The first of [`Error::Absolute`], [`Error::Backslash`] and
/// [`Error::Parent`] that `path` breaks, in that order.
pub fn stays_below(path: &str) -> Result<(), Error> {
    let drive = matches!(path.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic());
    if drive || path.starts_with([SLASH, '\\']) {
        return Err(Error::Absolute);
    }
    if path.contains('\\') {
        return Err(Error::Backslash);
    }
    if path.split(SLASH).any(|segment| segment == "..") {
        return Err(Error::Parent);
    }
    Ok(())
}

mod captures;
mod fill;
mod overlap;

pub use captures::{Candidate, Capture, Captures, Wildcard};
#[cfg(test)]
mod reference;
#[cfg(test)]
mod short;
#[cfg(test)]
mod tests;
