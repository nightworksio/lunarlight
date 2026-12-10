//! A glob, read once and matched against paths.

use std::fmt;
use std::str::{Chars, FromStr};

use crate::Error;

/// The most bytes of a glob that are read, unless the caller's [`Limits`]
/// say otherwise: the longest path Linux takes. A glob is written by a
/// person, in a configuration, and one this long is not naming paths any
/// more.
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

/// How long a glob may be.
///
/// Matching takes time in proportion to the glob's length times the
/// path's, and comparing two globs ([`Glob::overlaps`]) to the product of
/// their lengths, so the bound on a glob's length is what bounds both. A
/// caller whose globs are written by its own users, and longer than a path
/// can be, raises it; it is never lifted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
}

impl Limits {
    /// The reader's own limits: a glob of at most [`MOST_BYTES`].
    #[must_use]
    pub const fn new() -> Self {
        Self { bytes: MOST_BYTES }
    }

    /// The same limits, reading a glob of at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The most bytes of a glob.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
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
    /// Whether `[...]` is a class.
    classes: bool,
    /// Whether `\\` takes the next character as itself.
    escapes: bool,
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
                classes: false,
                escapes: false,
                strict: false,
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
    /// would hold nothing, is [`Error::Backward`]. Each is a typo more often
    /// than a meaning, and a configuration that holds one is better told
    /// when it is read. It says nothing where classes are not read. Off by
    /// default, so that a glob written for `fnmatch`, as GitLab's ownership
    /// files are, is read as `fnmatch` reads it.
    #[must_use]
    pub const fn strict(mut self, strict: bool) -> Self {
        self.syntax.strict = strict;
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
            without(&[(0, LAST)], &members)
        } else {
            members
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
            start = cut_high.saturating_add(1);
            if start > high {
                break;
            }
        }
        if start <= high && start >= low {
            left.push((start, high));
        }
    }
    left
}

/// Whether two sets of ranges, each in order as [`normal`] writes them,
/// share a value.
fn meet(one: &[(u32, u32)], other: &[(u32, u32)]) -> bool {
    let (mut at, mut on) = (0, 0);
    while let (Some(&(low, high)), Some(&(other_low, other_high))) = (one.get(at), other.get(on)) {
        if low <= other_high && other_low <= high {
            return true;
        }
        if high < other_high {
            at = at.saturating_add(1);
        } else {
            on = on.saturating_add(1);
        }
    }
    false
}

/// The tokens of one segment, read as `options` say, added to `tokens`,
/// each class added to `classes`.
///
/// # Errors
///
/// Where `options` are strict, [`Error::Unclosed`] for a class that never
/// closes and [`Error::Backward`] for a range whose end is below its start.
fn segment(
    text: &str,
    options: Options,
    tokens: &mut Vec<Token>,
    classes: &mut Vec<Class>,
) -> Result<(), Error> {
    let mut characters = text.chars();
    while let Some(written) = characters.next() {
        let token = match written {
            STAR => Token::Star,
            ONE => Token::One,
            ESCAPE if options.syntax.escapes => Token::Char(characters.next().unwrap_or(ESCAPE)),
            OPEN if options.syntax.classes => {
                match Class::read(characters.clone(), options.syntax.escapes) {
                    Some((class, after)) => {
                        let backward = class.ranges.iter().any(|(low, high)| low > high);
                        if options.syntax.strict && backward {
                            return Err(Error::Backward);
                        }
                        characters = after;
                        classes.push(class);
                        Token::Class(classes.len().saturating_sub(1))
                    }
                    None if options.syntax.strict => return Err(Error::Unclosed),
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
    Ok(())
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
/// A glob holds at most [`MOST_BYTES`], unless its [`Limits`] say
/// otherwise. Matching never backtracks: it walks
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
    /// Whether it is read over segments, so that no wildcard takes a `/`.
    segments: bool,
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
    /// is written wrongly.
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
            segment(written, options, &mut tokens, &mut classes)?;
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
            segments: true,
        })
    }

    /// The glob `text` read over a name, in which `/` is a character like
    /// any other and `**` is a `*`.
    fn over_a_name(text: &str, options: Options) -> Result<Self, Error> {
        let mut tokens = Vec::with_capacity(text.len());
        let mut classes = Vec::new();
        segment(text, options, &mut tokens, &mut classes)?;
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
            classes,
            base,
            depth: None,
            confined: options.confined,
            segments: false,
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
    /// lengths and never tries a path.
    ///
    /// It judges by what each glob's wildcards and classes take: two
    /// [`confined`](Options::confined) globs that would share only a path
    /// that leaves their root are said to overlap, and a glob read over a
    /// name is compared with one read over segments as each reads a `/`.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        let (ours, theirs) = (self.sets(), other.sets());
        let width = other.tokens.len().saturating_add(1);
        let places = self.tokens.len().saturating_add(1).saturating_mul(width);
        let mut seen = vec![false; places];
        let mut ahead: Vec<(usize, usize)> = vec![(0, 0)];
        let last = (self.tokens.len(), other.tokens.len());
        while let Some((at, on)) = ahead.pop() {
            let place = at.saturating_mul(width).saturating_add(on);
            match seen.get_mut(place) {
                Some(cell) if !*cell => *cell = true,
                _ => continue,
            }
            if (at, on) == last {
                return true;
            }
            // A token that may take nothing is passed over, by either glob
            // alone.
            ahead.extend(self.empty(at).map(|next| (next, on)));
            ahead.extend(other.empty(on).map(|next| (at, next)));
            let (Some(token), Some(theirs_token)) = (self.tokens.get(at), other.tokens.get(on))
            else {
                continue;
            };
            let (Some(set), Some(their_set)) = (ours.get(at), theirs.get(on)) else {
                continue;
            };
            if meet(set, their_set) {
                ahead.push((after(*token, at), after(*theirs_token, on)));
            }
        }
        false
    }

    /// The characters each token takes, as ranges of scalar values in
    /// order: none for a token that takes nothing.
    fn sets(&self) -> Vec<Vec<(u32, u32)>> {
        let any = || vec![(0, LAST)];
        let wild = || {
            if self.segments {
                without(&any(), &[SLASH_RANGE])
            } else {
                any()
            }
        };
        self.tokens
            .iter()
            .map(|token| match *token {
                Token::Char(character) => vec![(u32::from(character), u32::from(character))],
                Token::One | Token::Star => wild(),
                Token::Rest => any(),
                Token::Skip(_) => Vec::new(),
                Token::Class(at) => self
                    .classes
                    .get(at)
                    .map(|class| class.set(self.segments))
                    .unwrap_or_default(),
            })
            .collect()
    }

    /// The places a path at the place `at` reaches without taking a
    /// character: past a token that may take nothing.
    fn empty(&self, at: usize) -> impl Iterator<Item = usize> {
        let (next, leap) = match self.tokens.get(at) {
            Some(Token::Star | Token::Rest) => (Some(at.saturating_add(1)), None),
            Some(Token::Skip(past)) => (Some(at.saturating_add(1)), Some(*past)),
            _ => (None, None),
        };
        next.into_iter().chain(leap)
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
                    Token::One => (false, !self.segments || character != SLASH),
                    Token::Class(at) => (
                        false,
                        self.classes
                            .get(at)
                            .is_some_and(|class| class.takes(character, self.segments)),
                    ),
                    Token::Star => (!self.segments || character != SLASH, false),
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

/// The place a token at `at` leads to once it takes a character: itself,
/// for a token that takes any run, and the next place otherwise.
const fn after(token: Token, at: usize) -> usize {
    match token {
        Token::Star | Token::Rest => at,
        Token::Char(_) | Token::One | Token::Class(_) | Token::Skip(_) => at.saturating_add(1),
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
