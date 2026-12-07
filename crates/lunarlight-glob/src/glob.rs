//! A glob, read once and matched against paths.

use std::fmt;
use std::str::{Chars, FromStr};

use crate::Error;

/// The most bytes of a glob that are read: the longest path Linux takes. A
/// glob is written by a person, in a configuration, and one this long is not
/// naming paths any more.
pub const MOST_BYTES: usize = 4096;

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

/// How a glob is read. [`Options::new`] reads a path glob, whose `**`
/// segment crosses directories and which may name any path, and in which
/// `[` and `\\` stand for themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Options {
    deep: bool,
    confined: bool,
    syntax: Syntax,
}

/// What a glob's characters may say beyond its wildcards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct Syntax {
    /// Whether `[...]` is a class.
    classes: bool,
    /// Whether `\\` takes the next character as itself.
    escapes: bool,
}

impl Options {
    /// A path glob: `**` as a whole segment crosses directories, and the
    /// glob may name a path outside its root.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            deep: true,
            confined: false,
            syntax: Syntax {
                classes: false,
                escapes: false,
            },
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
    /// end is below its start holds nothing. A class never takes a `/`,
    /// negated or not, and ends within its segment: a `[` that its segment
    /// never closes stands for itself. Off by default, so that a glob
    /// means the same to every reader that does not ask for classes, and a
    /// name with brackets in it is matched as it is written.
    #[must_use]
    pub const fn classes(mut self, classes: bool) -> Self {
        self.syntax.classes = classes;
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
    /// Any one character but `/`.
    One,
    /// Any run of characters without `/`, none included.
    Star,
    /// Nothing, or a leap past the tokens before the place it names. A
    /// `**/` before more of the glob is this leap, then [`Token::Rest`] and
    /// a `/`: no segment at all, or any run of them, each with the `/`
    /// after it.
    Skip(usize),
    /// Anything at all, `/` included: `**` as the last segment, and the
    /// segments of a `**/`.
    Rest,
    /// Any one character but `/` that the class of this place in
    /// [`Glob`]'s classes takes.
    Class(usize),
}

/// A class, `[a-z]` or `[!.]`: the characters it is written with, each a
/// range, and whether it takes those or every other.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Class {
    negated: bool,
    ranges: Vec<(char, char)>,
}

impl Class {
    /// Whether it takes `character`, which is never a `/`.
    fn takes(&self, character: char) -> bool {
        let member = self
            .ranges
            .iter()
            .any(|&(low, high)| (low..=high).contains(&character));
        character != SLASH && member != self.negated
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

/// The tokens of one segment, read as `options` say, added to `tokens`,
/// each class added to `classes`.
fn segment(text: &str, options: Options, tokens: &mut Vec<Token>, classes: &mut Vec<Class>) {
    let mut characters = text.chars();
    while let Some(written) = characters.next() {
        let token = match written {
            STAR => Token::Star,
            ONE => Token::One,
            ESCAPE if options.syntax.escapes => Token::Char(characters.next().unwrap_or(ESCAPE)),
            OPEN if options.syntax.classes => {
                match Class::read(characters.clone(), options.syntax.escapes) {
                    Some((class, after)) => {
                        characters = after;
                        classes.push(class);
                        Token::Class(classes.len().saturating_sub(1))
                    }
                    None => Token::Char(OPEN),
                }
            }
            other => Token::Char(other),
        };
        // A run of stars is one star: both take the same runs.
        if !(token == Token::Star && tokens.last() == Some(&Token::Star)) {
            tokens.push(token);
        }
    }
}

/// A pattern over paths: `*` stands for any run of characters within one
/// segment, `?` for any one character of a segment, and a segment that is
/// `**` alone for any number of segments.
///
/// A path is matched whole, as it is written: segments are parted by `/`,
/// case counts, and nothing is normalised, so `./a` is not `a`. Every
/// other character, `[`, `]`, `\`, `!` and `{` among them, stands for
/// itself, unless [`Options::classes`] reads `[...]` as a class or
/// [`Options::escapes`] reads `\` as an escape. A leading `.` is a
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
/// A glob holds at most [`MOST_BYTES`]. Matching never backtracks: it walks
/// the path once, keeping every place in the glob the path so far can have
/// reached, so it takes time in proportion to the glob's length times the
/// path's, whatever the glob holds: a class is asked about each of its
/// members, and its members are part of the glob's length. A run of `**`
/// segments costs no more than one.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Glob {
    written: String,
    tokens: Vec<Token>,
    /// The classes its [`Token::Class`]es name, in the order written.
    classes: Vec<Class>,
    /// Its leading segments that hold no wildcard, as the characters they
    /// stand for.
    base: String,
    /// How many segments a path it matches has, where that is fixed.
    depth: Option<usize>,
    confined: bool,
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
    /// [`Error::TooLong`] where it is longer than [`MOST_BYTES`], and, where
    /// it is [`confined`](Options::confined), the reason it leaves its root.
    pub fn with(text: &str, options: Options) -> Result<Self, Error> {
        if text.len() > MOST_BYTES {
            return Err(Error::TooLong { length: text.len() });
        }
        if options.confined {
            stays_below(text)?;
        }
        let segments: Vec<&str> = text.split(SLASH).collect();
        let last = segments.len().saturating_sub(1);
        let mut tokens = Vec::with_capacity(text.len());
        let mut classes = Vec::new();
        let mut literal = Vec::new();
        let mut wild = false;
        let mut deep = false;
        let mut directories = false;
        for (at, written) in segments.iter().enumerate() {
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
            segment(written, options, &mut tokens, &mut classes);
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
            classes,
            base: literal.join("/"),
            depth: (!deep).then_some(segments.len()),
            confined: options.confined,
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
    /// [`stays_below`] says, so `*/x` never takes `../x`.
    #[must_use]
    pub fn matches(&self, path: &str) -> bool {
        if self.confined && stays_below(path).is_err() {
            return false;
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
                    Token::One => (false, character != SLASH),
                    Token::Class(at) => (
                        false,
                        self.classes
                            .get(at)
                            .is_some_and(|class| class.takes(character)),
                    ),
                    Token::Star => (character != SLASH, false),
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
                Token::Star | Token::Rest => None,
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

#[cfg(test)]
mod tests;
