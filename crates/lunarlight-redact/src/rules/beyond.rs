//! The values that go on past the line they start on, and how far each goes:
//!
//! - the lines below a key that are further from the margin than it: a block,
//!   `password: |`; a plain value that goes on, as YAML and a folded header
//!   write one; and one that starts below its key;
//! - a string that no quote closes on its line, to the quote that does;
//! - a here-document, `password = <<EOT`, to the line that begins with its
//!   word;
//! - a line that ends in a backslash, as a `.properties` file goes on, to the
//!   next that does not.
//!
//! Nothing else ends one, and no count of lines or bytes does: the rest of the
//! secret would be shown. The price is that what never ends hides everything
//! after it, as one stray `password: "` does up to the next quote of its kind.
//! So a string is only open where it starts the value of a key.
//!
//! Languages do not agree where some of these end: a backslash before a `'`
//! escapes it or not, `<<<` is given a word or lines, a line that ends in a
//! backslash goes on or is a path, and plain text goes on over a line that
//! reads as another key. So each line is read both ways, each with what it
//! leaves to the next, and what either of them withholds goes: to hide more
//! must not hide where another credential starts.
//!
//! What is glued to a value goes with it, `"abc"def` and `[REDACTED]def`: to
//! the next blank, and to a comma, a semicolon, a closing bracket and what ends
//! a word in a query, a tag or a command.
//!
//! It is told last, of a text whose other matches are known, and read as it is
//! written without them: what the rules took and the markers that were there
//! are one sign that is no quote, no blank and no end of a line. So a text
//! redacted again reads as it was read.

use std::cell::Cell;
use std::ops::Range;

use super::{Carried, Rules, Span, lines, within};
use crate::fields::opener::{Ending, Form, Here, Site, command_in, here_end, here_in, last_here};
use crate::fields::{Fields, Opener, is_word};
use crate::scan::{self, Around, Quote, is_apart, is_space};

/// What stands in a line for each byte that is gone from it.
const GONE: u8 = 0;

/// What a sentence ends with, the string that all of it is in, or an empty tag.
const LAST: &[u8] = b"\"'`.:!?/\\";

/// What a backslash before it says something else of: it ends a word too.
const ESCAPED: &[u8] = b"\"'nrt\\";

/// What the rules took of a text, and the keys whose value may go on past its
/// line, in order.
pub(super) struct Gathered {
    pub(super) spans: Vec<Span>,
    pub(super) openers: Vec<Opener>,
}

/// The values that go on past a line, which is all that is remembered of
/// them: a value of any length costs no more memory than one of a line.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Beyond {
    /// The key whose value is the lines further from the margin than it.
    below: Option<Below>,
    /// What ends the value that is open, whatever the margin says.
    until: Option<(usize, Until)>,
    /// Where the line that opened one goes on after what is gone: whether what
    /// is left of it may open another. None of it is of the value.
    tail: Option<Tail>,
    /// Whether an apostrophe is open where the line goes on after what is
    /// gone.
    apostrophe: bool,
    /// The key of what is hidden to the end of each line, as more than one reading of
    /// it is left.
    hidden: Option<usize>,
    /// The quote that is open as a shell reads the line, where that is hidden or
    /// goes on.
    quoting: Option<u8>,
}

impl Beyond {
    /// Whether the next line may be of a value.
    const fn is_open(&self) -> bool {
        self.below.is_some()
            || self.until.is_some()
            || self.hidden.is_some()
            || self.quoting.is_some()
    }

    /// What goes on past the line `seen`, which is not read.
    fn passed(&mut self, seen: &Seen) {
        self.below = self.below.and_then(|below| below.settled(seen));
        // What is left of the line that opened a value ends with this one.
        if seen.ends {
            self.tail = None;
            self.until.take_if(|(_, until)| {
                matches!(until, Until::Glued { .. } | Until::Rest | Until::Command)
            });
        }
    }
}

/// A value that is the lines below its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Below {
    key: usize,
    /// How far its key is from the margin. The value is further.
    indent: usize,
    /// Whether some of the value is known to be there. Of one that starts
    /// below its key, the first line says whether it is a value.
    begun: bool,
    /// Whether the header of a block is before it, so that a line that reads as
    /// a key is of it.
    block: bool,
    /// Whether it is a list as far from the margin as its key, as YAML lets
    /// one be, where that is known.
    listed: Option<bool>,
    /// Whether it is one only where nothing stands after it on its line, as
    /// after an `=`, and the line goes on after what is gone.
    alone: bool,
}

impl Below {
    /// The value once the line `seen` is read, which goes on the one that opened
    /// it where that is joined: none, where it is one only where nothing stands
    /// after it.
    fn settled(self, seen: &Seen) -> Option<Self> {
        let more = self.alone && seen.joined && seen.word > 0;
        (!more).then_some(Self {
            alone: self.alone && seen.joined && !seen.ends,
            ..self
        })
    }

    /// Where the lines of a list go on from, in a line that starts with
    /// `content` at `first`: past the dash, which is left for whoever reads the
    /// text again to know the list by.
    fn item(&self, first: usize, content: &[u8]) -> Option<usize> {
        let dash = content.starts_with(b"-") && content.get(1).copied().is_none_or(is_space);
        (self.listed.unwrap_or(!self.begun) && first == self.indent && dash)
            .then(|| first.saturating_add(1))
    }
}

/// What a value goes on to.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Until {
    Quote(Quoted),
    /// The line that is the word, as the ending says: one by custom, which no
    /// long one is.
    Word(Box<[u8]>, Ending),
    /// Nothing, as what would end it is withheld itself.
    Never,
    /// Nothing either, where the quote that the word of a here-document is
    /// between is open, and may close where what is gone ends.
    Opened(Quote),
    /// What a command is given, where the line that began it goes on.
    Command,
    /// The line that does not end in a backslash.
    Line,
    /// As `Line`, where the line it stands on ends in a backslash with no
    /// blank before it.
    Glued {
        /// Whether what the line goes on with is glued to the value too.
        rest: bool,
        /// Whether it is the word after a flag, which goes on to the next blank or
        /// quote.
        argument: bool,
        /// Whether what it ends in may be a key, which a plain value after a colon
        /// is not read for.
        keyed: bool,
    },
    /// What is glued to a value, where the line goes on after what is gone.
    Rest,
}

/// A string that a value goes on in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Quoted {
    quote: Quote,
    /// Whether it is glued to a value, so that its quotes go with it.
    glued: bool,
}

impl Quoted {
    /// The string between `quote`, which is a value of its own.
    const fn of(quote: Quote) -> Self {
        Self {
            quote,
            glued: false,
        }
    }
}

/// What of the rest of a line may open a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tail {
    Open,
    Shut,
}

/// A line as it is written without what is gone from it.
struct Seen {
    start: usize,
    /// Its bytes, and one more that is gone where its end is.
    view: Vec<u8>,
    /// As `view`, with what the rules took of it, and without the markers that were
    /// there.
    raw: Vec<u8>,
    /// Whether the end of the line before it is gone, so that it is written
    /// on that one.
    joined: bool,
    /// Whether it ends where its view does, and not where what is gone does.
    ends: bool,
    /// Where its last word starts.
    word: usize,
    /// Where the last `<<` in it starts, as [`last_here`] has it.
    last: Option<usize>,
    /// Where the backslashes start that it ends with. An odd number of them
    /// says it goes on.
    slashes: usize,
    /// Whether it is read the shorter way, where languages do not agree.
    short: bool,
    /// Whether its word up to the next blank ends as a key does before its value, as
    /// was told last, so that a word with many keys in it is read once.
    key: Cell<Verdict>,
    /// Whether that word is what names the value after it, as was told last.
    name: Cell<Verdict>,
    /// Whether what is up to the next byte that is odd in a word is a plain one, as was
    /// told last.
    plain: Cell<Verdict>,
}

/// What is told of a part of a line, and of whatever starts within it.
#[derive(Debug, Clone, Copy, Default)]
struct Verdict {
    from: usize,
    stop: usize,
    is: bool,
}

/// What `verdict` says of `from`, and where it says nothing, what `tell` does of it
/// up to a place.
fn asked(verdict: &Cell<Verdict>, from: usize, tell: impl FnOnce() -> (usize, bool)) -> bool {
    let held = verdict.get();
    if (held.from..held.stop).contains(&from) {
        return held.is;
    }
    let (stop, is) = tell();
    verdict.set(Verdict { from, stop, is });
    is
}

impl Seen {
    /// Whether the word that `from` is in ends as a key does before its value.
    fn is_key_at(&self, from: usize) -> bool {
        asked(&self.key, from, || {
            let word = word_at(&self.raw, from);
            (word.end, ends_in_key(&self.raw, word))
        })
    }

    /// Whether the word that `from` is in is what names the value after it: it ends as a
    /// key does, the sign of one follows it, or it opens a list or an object.
    fn is_name_at(&self, from: usize) -> bool {
        asked(&self.name, from, || {
            let word = word_at(&self.raw, from);
            let after = self.raw.get(word.end..).unwrap_or_default();
            let next = after.get(scan::run(after, is_space));
            let signed = next.copied().is_some_and(is_key_sign);
            let last = self.raw.get(word.clone()).and_then(<[u8]>::last);
            let opens = matches!(last, Some(b'[' | b'{'));
            (word.end, opens || signed || ends_in_key(&self.raw, word))
        })
    }

    /// Whether the word at `from` is a plain one. Whatever starts within it ends at
    /// the same byte, so one answer is for all of them; what begins with a sign is
    /// read for itself.
    fn is_plain_at(&self, from: usize) -> bool {
        asked(&self.plain, from, || {
            let rest = self.raw.get(from..).unwrap_or_default();
            let stop = from.saturating_add(scan::word_end(rest));
            (stop, scan::plain_word(rest).is_some())
        })
    }

    /// Whether it ends in a backslash that none escapes.
    fn goes_on(&self) -> bool {
        !self
            .view
            .len()
            .saturating_sub(self.slashes)
            .is_multiple_of(2)
    }

    /// What goes on past the line of a value with no blank in it, which is the
    /// line `from` there on, an `argument` where a flag is before it, and `keyed`
    /// where it may end in a key.
    fn glued(&self, from: usize, argument: bool, keyed: bool) -> Option<Until> {
        if self.word > from || (self.ends && (self.short || !self.goes_on())) {
            return None;
        }
        Some(if self.ends {
            Until::Line
        } else {
            Until::Glued {
                rest: false,
                argument,
                keyed,
            }
        })
    }

    /// How much of the line is of the value that goes on `until` something,
    /// and where what is after that starts, where it is in the line.
    fn end_of(&self, until: &Until) -> (usize, Option<usize>) {
        let all = self.view.len();
        match until {
            Until::Quote(quoted) => scan::closing(&self.view, quoted.quote)
                .map_or((all, None), |closing| (closing.start, Some(closing.end))),
            Until::Word(word, ends) => here_end(&self.view, word, *ends)
                .filter(|_| !self.joined)
                .map_or((all, None), |end| (0, Some(end))),
            Until::Never | Until::Opened(_) | Until::Command | Until::Rest => (all, None),
            // The sign that says it goes on is left, for whoever reads the
            // text again. A blank line is passed, as the one between the two
            // of a `\r\n` is.
            Until::Line | Until::Glued { .. } => {
                let blank = !self.joined && scan::run(&self.view, is_space) == all;
                if self.ends && !blank && !self.goes_on() {
                    (all, Some(all))
                } else {
                    (self.slashes, None)
                }
            }
        }
    }
}

/// What goes on past a line of the value that an opener starts.
#[derive(Default)]
struct Opened {
    below: Option<Below>,
    until: Option<Until>,
    tail: Option<Tail>,
    /// Where what follows it starts, past the string it is, where it is one
    /// that closes. Nothing follows where the rest of the line is of it.
    from: Option<usize>,
    /// Where that is, past the tag and the anchor, which may have a key in them.
    since: usize,
    /// What is in the string, where the line does not close it or not all of it
    /// is left, and what is glued to a value.
    values: Vec<Range<usize>>,
    /// How far the line was read for what is glued to it.
    glued: Option<usize>,
    /// Where what is hidden to the end of the line starts, where it can be read more
    /// ways than one.
    hidden: Option<usize>,
}

impl Opened {
    /// The same with `rest` glued to its value, which goes on to that or is
    /// `glued` to the next line.
    fn with(mut self, rest: Option<Rest>, glued: Option<Until>) -> Self {
        if let Some(rest) = rest {
            self.glued = Some(rest.end);
            self.hidden = self.hidden.or(rest.hidden);
            self.values.extend(rest.values);
            self.until = either(rest.until, glued);
            // What is in a string that goes on is none of its line.
            if matches!(self.until, Some(Until::Quote(_))) {
                self.from = None;
            }
        } else {
            self.until = glued;
        }
        self
    }
}

/// What is glued to a value.
struct Rest {
    values: Vec<Range<usize>>,
    /// How far the line was read for it.
    end: usize,
    /// What it goes on to past its line.
    until: Option<Until>,
    /// Where it starts, where it can be read more ways than one.
    hidden: Option<usize>,
}

impl Rest {
    /// The same from `from` up to the blank, or to the comma in `yaml` and in JSON, where
    /// it ends before that: what does not read backticks as a string has the value go on
    /// so far.
    fn whole(self, seen: &Seen, from: usize, yaml: bool) -> Self {
        let rest = seen.view.get(from..).unwrap_or_default();
        let length = scan::run(rest, |byte| {
            !is_space(byte) && byte != GONE && !(yaml && byte == b',')
        });
        let end = from.saturating_add(length);
        if self.hidden.is_some() || end <= self.end {
            return self;
        }
        Self {
            values: vec![trimmed(&seen.view, from..end)],
            end,
            ..self
        }
    }
}

/// What a value goes on to that is `glued` to the next line or not, where what
/// is glued to it goes on to `rest`.
fn either(rest: Option<Until>, glued: Option<Until>) -> Option<Until> {
    match (rest, glued) {
        (rest @ Some(Until::Quote(_)), _) | (rest, None) => rest,
        (
            rest,
            Some(Until::Glued {
                argument, keyed, ..
            }),
        ) => Some(Until::Glued {
            rest: rest.is_some(),
            argument,
            keyed,
        }),
        (_, glued) => glued,
    }
}

/// A part of a value that goes on, and which key that is.
type Part = (usize, Range<usize>);

impl Rules {
    /// Adds the parts of `text` that are of a value that goes on past its
    /// line.
    ///
    /// A marker of `walls`, which are in order and apart, is left as it is,
    /// and ends nothing. What is before it and after it goes, each as a marker
    /// of its own. A blank line, and one of `unread`, ends nothing either.
    pub(super) fn beyond(
        &self,
        text: &[u8],
        walls: &[Span],
        unread: &[Range<usize>],
        carried: &mut Carried,
        found: &mut Gathered,
    ) {
        let Gathered { spans, openers } = found;
        if text.is_empty() {
            return;
        }
        let gone = merged(
            spans
                .iter()
                .chain(walls)
                .map(|span| span.range.clone())
                .chain(std::iter::once(0..carried.covered))
                .collect(),
        );
        let mut gone = gone.iter().peekable();
        let mut openers = openers.iter().peekable();
        for line in lines(text) {
            let mut taken = Vec::new();
            while let Some(range) = gone.peek().filter(|range| range.start <= line.end) {
                taken.push((*range).clone());
                // It goes on in the next line, which looks at it again.
                if range.end > line.end {
                    break;
                }
                gone.next();
            }
            let breaking = line.end < text.len();
            let over = taken.last().is_some_and(|range| range.end > line.end);
            let ends = breaking && !over;
            let joined = carried.joined;
            // The last line leaves what it is itself: nothing ends it here.
            if breaking {
                carried.joined = over;
            }
            let mut here = Vec::new();
            while let Some(opener) = openers.next_if(|opener| opener.at <= line.end) {
                here.push(*opener);
            }
            // Most lines open nothing and are of nothing.
            if ends && here.is_empty() && !carried.beyond.is_open() && !carried.shorter.is_open() {
                carried.beyond = Beyond::default();
                carried.shorter = Beyond::default();
                continue;
            }
            let end = if breaking && over {
                line.end.saturating_add(1)
            } else {
                line.end
            };
            let (view, raw) = without(text, line.start..end, &taken, walls);
            let unread = within(unread, line.start);
            let mut seen = Seen {
                start: line.start,
                joined,
                ends,
                // Looked for once, and not for each key of the line. Nothing
                // stands on a line that is not read, as it goes whole.
                word: if unread {
                    0
                } else {
                    scan::back(&view, |byte| !is_space(byte))
                },
                last: last_here(&view),
                slashes: scan::back(&view, |byte| byte == b'\\'),
                short: false,
                key: Cell::default(),
                name: Cell::default(),
                plain: Cell::default(),
                view,
                raw,
            };
            for open in [&mut carried.beyond, &mut carried.shorter] {
                if unread {
                    open.passed(&seen);
                } else {
                    for (key, part) in reads(&self.fields, &seen, &here, open) {
                        let order = self.first_key().saturating_add(key);
                        let part = line.start.saturating_add(part.start)
                            ..line.start.saturating_add(part.end).min(line.end);
                        let parts = parts(text, &part, walls);
                        spans.extend(parts.into_iter().map(|part| Span::new(part, order)));
                    }
                }
                // The second of them is the shorter.
                seen.short = true;
            }
        }
        carried.pass(text);
    }
}

/// The `line` of `text` without what is `taken` of it, which is in order, and without
/// the `walls` in it alone.
fn without(
    text: &[u8],
    line: Range<usize>,
    taken: &[Range<usize>],
    walls: &[Span],
) -> (Vec<u8>, Vec<u8>) {
    let mut view = text.get(line.clone()).unwrap_or_default().to_vec();
    let mut raw = view.clone();
    let take = |bytes: &mut Vec<u8>, range: &Range<usize>| {
        let from = range.start.saturating_sub(line.start);
        let to = range.end.saturating_sub(line.start).min(bytes.len());
        bytes.get_mut(from..to).unwrap_or_default().fill(GONE);
    };
    for range in taken {
        take(&mut view, range);
    }
    let first = walls.partition_point(|wall| wall.range.end <= line.start);
    let walls = walls.get(first..).unwrap_or_default();
    for wall in walls.iter().take_while(|wall| wall.range.start < line.end) {
        take(&mut raw, &wall.range);
    }
    (view, raw)
}

/// What of the line `seen` is of a value that goes on past one, with what goes
/// on past this one left in `carried`.
fn reads(fields: &Fields, seen: &Seen, openers: &[Opener], carried: &mut Beyond) -> Vec<Part> {
    let all = seen.view.len();
    let mut parts = Vec::new();
    let mut apostrophe = std::mem::take(&mut carried.apostrophe) && seen.joined;
    // What a shell has open is told from the start of the line, or of those that
    // are hidden.
    let quote = scan::quoting(&seen.raw, carried.quoting.take(), seen.short);
    let mut hidden = carried.hidden.take().map(|key| (key, 0));
    carried.below = carried.below.and_then(|below| below.settled(seen));
    if !seen.joined {
        carried.tail = None;
    }
    // Where what may open a value starts, if anything does.
    let mut from = if carried.tail == Some(Tail::Shut) {
        shut(seen, carried, &mut parts);
        None
    } else if let Some((key, until)) = carried.until.take() {
        goes_on(seen, key, until, carried, &mut parts, &mut hidden)
    } else if let Some(below) = carried.below.filter(|_| carried.tail.is_none()) {
        carried.below = lies_below(fields, seen, below, &mut parts);
        carried.below.is_none().then_some(0)
    } else {
        Some(0)
    };
    let (mut counted, mut glued, mut since) = (0, 0, 0);
    let mut count = |to: usize| {
        let passed = seen.view.get(counted..to).unwrap_or_default();
        apostrophe ^= !passed
            .iter()
            .filter(|byte| **byte == b'\'')
            .count()
            .is_multiple_of(2);
        counted = to;
        apostrophe
    };
    for opener in openers {
        let at = opener.at.saturating_sub(seen.start);
        // What is written within a string is none of its line.
        if at >= since && from.is_none_or(|from| at < from) {
            continue;
        }
        let opened = opens(fields, seen, at, opener, count(at), glued);
        glued = opened.glued.unwrap_or(glued);
        hidden = hidden.or(opened.hidden.map(|from| (opener.key, from)));
        carried.below = opened.below.or(carried.below);
        carried.tail = opened.tail.or(carried.tail);
        if let Some(until) = opened.until {
            carried.until = Some((opener.key, until));
        }
        parts.extend(opened.values.into_iter().map(|value| (opener.key, value)));
        from = opened.from;
        since = opened.since;
    }
    let apostrophe = count(all);
    if let Some((key, from)) = hidden {
        parts.push((key, from..all));
        let slashes = all.saturating_sub(scan::back(&seen.raw, |byte| byte == b'\\'));
        if !seen.ends || quote.is_some() || !slashes.is_multiple_of(2) {
            carried.hidden = Some(key);
        }
    }
    if !seen.ends || carried.hidden.is_some() {
        carried.quoting = quote;
    }
    if seen.ends {
        carried.tail = None;
    } else {
        carried.apostrophe = apostrophe;
    }
    parts
}

/// Reads the line `seen` that goes on after what opened lines of their own: the
/// rest of a word between quotes goes, and what is after it on its line is left.
fn shut(seen: &Seen, carried: &mut Beyond, parts: &mut Vec<Part>) {
    if let Some((key, Until::Opened(quote))) = carried.until {
        let close = scan::closing(&seen.view, quote);
        if close.is_some() {
            carried.until = Some((key, Until::Never));
        }
        let end = close.map_or(seen.view.len(), |close| close.start);
        parts.push((key, 0..end));
    }
}

/// Reads the line `seen` of the value of `key` that goes on `until` something,
/// and says where what follows it starts. What can be read more ways than one is
/// `hidden`.
fn goes_on(
    seen: &Seen,
    key: usize,
    until: Until,
    carried: &mut Beyond,
    parts: &mut Vec<Part>,
    hidden: &mut Option<(usize, usize)>,
) -> Option<usize> {
    let mut hide = |from: Option<usize>| *hidden = hidden.or(from.map(|from| (key, from)));
    match until {
        Until::Glued { .. } | Until::Rest | Until::Command if !seen.joined => Some(0),
        Until::Glued {
            rest,
            argument,
            keyed,
        } => {
            let more = rest && keyed && seen.is_key_at(0);
            let rest = rest.then(|| glue(seen, 0));
            hide(more.then_some(0));
            hide(rest.as_ref().and_then(|rest| rest.hidden));
            let word = if argument {
                scan::run(&seen.view, is_word)
            } else {
                0
            };
            let on = seen.glued(0, argument && word == seen.view.len(), keyed);
            let (values, until) =
                rest.map_or_else(Default::default, |rest| (rest.values, rest.until));
            carried.until = either(until, on).map(|until| (key, until));
            parts.extend(values.into_iter().map(|value| (key, value)));
            if word > 0 {
                parts.push((key, 0..word));
            }
            Some(0)
        }
        Until::Rest => {
            let Rest {
                values,
                until,
                hidden,
                ..
            } = glue(seen, 0);
            hide(hidden);
            carried.until = until.map(|until| (key, until));
            parts.extend(values.into_iter().map(|value| (key, value)));
            Some(0)
        }
        Until::Command => {
            let site = Form::Joined.site(false, seen.ends, seen.last).within();
            let Some(opened) = given_to(seen, 0, site, true, 0) else {
                return Some(0);
            };
            hide(opened.hidden);
            carried.until = opened.until.map(|until| (key, until));
            carried.tail = opened.tail.or(carried.tail);
            parts.extend(opened.values.into_iter().map(|value| (key, value)));
            opened.from
        }
        _ => {
            let (to, after) = seen.end_of(&until);
            let Some(after) = after else {
                parts.push((key, 0..to));
                carried.until = Some((key, until));
                return None;
            };
            let Until::Quote(Quoted { glued, .. }) = until else {
                parts.push((key, 0..to));
                return Some(after);
            };
            let mut rest = glue(seen, after);
            hide(rest.hidden.map(|from| if glued { 0 } else { from }));
            if !glued {
                parts.push((key, 0..to));
            } else if let Some(first) = rest.values.first_mut() {
                *first = trimmed(&seen.view, 0..first.end);
            }
            parts.extend(rest.values.into_iter().map(|value| (key, value)));
            carried.until = rest.until.map(|until| (key, until));
            // What is in a string that is glued to a value is read for keys, as
            // it is where the line closes it.
            Some(if glued { 0 } else { after })
        }
    }
}

/// Reads the line `seen` below the key of `below`, and says what of that goes on
/// past it: nothing, where the line is none of its value.
fn lies_below(
    fields: &Fields,
    seen: &Seen,
    mut below: Below,
    parts: &mut Vec<Part>,
) -> Option<Below> {
    let first = scan::run(&seen.view, is_space);
    let content = seen.view.get(first..).unwrap_or_default();
    let item = below.item(first, content).filter(|from| {
        let item = seen.view.get(*from..).unwrap_or_default();
        let item = item.get(scan::run(item, is_space)..).unwrap_or_default();
        !seen.joined && !(seen.short && fields.is_entry(item))
    });
    let sure = below.block || (below.begun && !seen.short);
    let of_it = seen.joined
        || content.is_empty()
        || item.is_some()
        || (first > below.indent && (sure || !fields.is_entry(content)));
    if !of_it {
        return None;
    }
    below.begun |= seen.joined || !content.is_empty();
    below.listed = below.listed.or(item.map(|_| true));
    parts.push((below.key, item.unwrap_or_default()..seen.view.len()));
    Some(below)
}

/// What goes on past the line `seen` of the here-document or the here-string
/// that a value is given at `from`, or a command that is given one and that the
/// line is `within` already, where one is. What is glued to a value before it is
/// known up to `glued`.
fn given_to(seen: &Seen, from: usize, site: Site, within: bool, glued: usize) -> Option<Opened> {
    let last = seen.last.filter(|last| *last >= from);
    let within = within || command_in(seen.raw.get(from..)?).is_some();
    if within && last.is_none() && !seen.ends {
        return Some(Opened {
            until: Some(Until::Command),
            from: Some(from),
            ..Opened::default()
        });
    }
    let site = site.shorter(seen.short);
    let site = if within { site.within() } else { site };
    let here = here_in(&seen.view, from, site)?;
    let word = seen.view.get(here.word.clone()).unwrap_or_default();
    let cut = word.contains(&GONE);
    // What is left of one between quotes that something is gone from goes too,
    // and all there is of one that is open, as of a string.
    let string = here.ends.is_none().then_some(here.open).flatten();
    let left = here.quoted && (string.is_some() || cut);
    let mut opened = Opened {
        values: left.then(|| here.word.clone()).into_iter().collect(),
        hidden: here.hidden(seen),
        ..Opened::default()
    };
    let Some(ends) = here.ends else {
        // A here-string goes on as a string does, or as a word does.
        if let Some(quote) = string {
            opened.until = Some(Until::Quote(Quoted::of(quote)));
            return Some(opened);
        }
        let start = if here.quoted {
            here.after
        } else {
            here.word.start
        };
        let read = cut && start >= glued;
        opened.from = Some(here.after);
        let on = seen.glued(here.word.start, false, false);
        return Some(opened.with(read.then(|| glue(seen, start)), on));
    };
    opened.until = Some(if here.usual {
        Until::Word(word.into(), ends)
    } else {
        here.open.map_or(Until::Never, Until::Opened)
    });
    opened.tail = Some(Tail::Shut);
    // What is glued to the word may be a value that looks like one, or a key with the
    // next for its own.
    if !within {
        let rest = seen.view.get(here.after..).unwrap_or_default();
        let length = scan::run(rest, |byte| !is_space(byte) && byte != GONE);
        let end = here.after.saturating_add(length);
        opened.values.extend((length > 0).then(|| here.after..end));
        let last = seen.raw.get(here.after..end).and_then(<[u8]>::last);
        if last.copied().is_some_and(is_key_sign) {
            opened.hidden = opened.hidden.or(Some(here.after));
        }
    }
    Some(opened)
}

impl Here {
    /// Where what is hidden to the end of the line `seen` starts, where its word is
    /// handed over and can be read more ways than one, or has the next for its
    /// value.
    fn hidden(&self, seen: &Seen) -> Option<usize> {
        let string = matches!(self.ends, None | Some(Ending::Php));
        // What withholds the word of lines that names a value takes the name from it.
        let hidden = (string && !seen.is_plain_at(self.from))
            || ((string || !self.usual) && self.names_next(seen));
        hidden.then_some(self.from)
    }

    /// Whether its word in the line `seen` is what names the value after it. No Base64
    /// ends the lines of a here-document.
    fn names_next(&self, seen: &Seen) -> bool {
        let last = self.word.end.checked_sub(1);
        let signed = last
            .and_then(|last| seen.raw.get(last))
            .copied()
            .is_some_and(is_key_sign);
        seen.is_name_at(self.from) || (self.ends.is_some() && signed)
    }
}

/// Whether `byte` is the sign of a key before its value.
fn is_key_sign(byte: u8) -> bool {
    matches!(byte, b':' | b'=')
}

/// Where the word is in `text` that starts at `from` and ends before a blank.
fn word_at(text: &[u8], from: usize) -> Range<usize> {
    let rest = text.get(from..).unwrap_or_default();
    from..from.saturating_add(scan::run(rest, |byte| !is_space(byte)))
}

/// Whether `word` is what Base64 writes and fills up with `=`, and no name of a
/// key.
fn is_padded(word: &[u8]) -> bool {
    let last = scan::back(word, |byte| byte == b'=');
    let content = word.get(..last).unwrap_or_default();
    let of_base64 = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/');
    let first = scan::back(content, of_base64);
    let part = matches!(
        first.checked_sub(1).and_then(|at| content.get(at)),
        // What joins the words of a name, and what begins that of a here-document.
        Some(b'_' | b'-' | b'<')
    );
    let written = word.len().saturating_sub(first).is_multiple_of(4);
    word.len().saturating_sub(last) <= 2 && first < last && written && !part
}

/// Whether the `word` of `text` ends as a key or a flag does before its value, which
/// is the next one.
fn ends_in_key(text: &[u8], word: Range<usize>) -> bool {
    let word = text.get(word).unwrap_or_default();
    let name = scan::back(word, |byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
    });
    let key = match word.last() {
        Some(b':') => true,
        Some(b'=') => !is_padded(word),
        _ => false,
    };
    key || word.get(name..).is_some_and(|name| name.starts_with(b"--"))
}

/// Whether what is gone of the line `seen` from `from` on may have a key in it
/// whose value is past it: where its first word ends in one, or all of it does, or
/// it is more than a word, or `tagged` by an anchor before it.
fn holds_key(seen: &Seen, from: usize, tagged: bool) -> bool {
    let gone = scan::run(seen.view.get(from..).unwrap_or_default(), |byte| {
        byte == GONE
    });
    let all = from..from.saturating_add(gone);
    let raw = seen.raw.get(from..).unwrap_or_default();
    let value = raw.get(..gone).unwrap_or_default();
    let long = tagged || scan::plain_word(value) != Some(gone);
    (long && names_more(value)) || seen.is_key_at(from) || ends_in_key(&seen.raw, all)
}

/// Whether the sign of a key, or a flag after a blank, is in `value`.
fn names_more(value: &[u8]) -> bool {
    scan::looked(value.len());
    value.iter().copied().any(is_key_sign)
        || value
            .windows(2)
            .any(|two| matches!(two, [b' ' | b'\t', b'-']))
}

/// The `glued` of `view` without what a sentence or the string around it all
/// ends with.
fn trimmed(view: &[u8], glued: Range<usize>) -> Range<usize> {
    let text = view.get(glued.clone()).unwrap_or_default();
    let last = scan::back(text, |byte| LAST.contains(&byte));
    glued.start..glued.start.saturating_add(last)
}

/// What is glued to the value that ends at `from` in the line `seen`: to the
/// next blank, or to what ends a word, and through each string that closes on
/// the line. What a sentence or the string around it all ends with is left. A
/// string that something is gone from goes on past the line where it does not
/// close, as it may have closed in that. What may be more than a word of a shell is
/// hidden.
fn glue(seen: &Seen, from: usize) -> Rest {
    let view = &seen.view;
    let trimmed = |end: usize| -> Vec<Range<usize>> {
        scan::looked(end.saturating_sub(from));
        std::iter::once(trimmed(view, from..end)).collect()
    };
    let mut end = from;
    let mut closed = true;
    while let Some(byte) = view.get(end) {
        let rest = view.get(end..).unwrap_or_default();
        // A quote before the end of a word is the last one of what all of this
        // is in.
        let string = closed
            .then(|| scan::opening(rest, Around::default()))
            .flatten()
            .map(|(quote, start)| (quote, rest.get(start..).unwrap_or_default()))
            .filter(|(_, content)| !is_apart(content.first()));
        if let Some((quote, content)) = string {
            if let Some(close) = scan::closing(content, quote) {
                let before = view.len().saturating_sub(content.len());
                end = before.saturating_add(close.end);
                continue;
            }
            if content.contains(&GONE) {
                return Rest {
                    values: std::iter::once(from..view.len()).collect(),
                    end: view.len(),
                    until: Some(Until::Quote(Quoted {
                        glued: true,
                        ..Quoted::of(quote)
                    })),
                    hidden: None,
                };
            }
            closed = false;
        }
        let next = view.get(end.saturating_add(1));
        let escape = *byte == b'\\' && next.is_some_and(|next| ESCAPED.contains(next));
        if is_apart(Some(byte)) || escape {
            return Rest {
                values: trimmed(end),
                end,
                until: None,
                hidden: None,
            };
        }
        // What a shell reads there is not told: a blank with a backslash before it, a
        // command.
        let escaped = *byte == b'\\' && end < seen.slashes;
        if escaped || *byte == b'`' || rest.starts_with(b"$(") || rest.starts_with(b"${") {
            return Rest {
                values: Vec::new(),
                end: view.len(),
                until: None,
                hidden: Some(from),
            };
        }
        end = end.saturating_add(1);
    }
    Rest {
        values: trimmed(end),
        end,
        until: (!seen.ends).then_some(Until::Rest),
        hidden: None,
    }
}

/// What goes on past the line `seen` of the value that `opener` starts at `at`,
/// where an `apostrophe` may be open before it. What is glued to a value before
/// it is known up to `glued`, and not looked for again.
///
/// It is hidden to the end of the line where a command gives the value, which is
/// not read, or where something is glued to an empty string.
fn opens(
    fields: &Fields,
    seen: &Seen,
    at: usize,
    opener: &Opener,
    apostrophe: bool,
    glued: usize,
) -> Opened {
    let mut opened = value_at(fields, seen, at, opener, apostrophe, glued);
    let raw = seen.raw.get(opened.since..).unwrap_or_default();
    // No string begins with three backticks, so any more than one hold nothing.
    let ticks = scan::run(raw, |byte| byte == b'`');
    let left = match raw {
        [b'`', b'`', ..] => raw
            .get(ticks)
            .is_some_and(|next| *next != GONE && !is_space(*next)),
        [one @ (b'"' | b'\''), other, next, ..] => {
            one == other && next != one && opener.form != Form::Yaml && !is_apart(Some(next))
        }
        _ => false,
    };
    if left || command_in(raw).is_some() {
        opened.hidden = Some(opened.since);
    }
    let next = opener.stop.and_then(|stop| after_stop(seen, at, stop));
    opened.hidden = opened.hidden.or(next);
    opened
}

/// Where what follows a key starts that stands in place of a tag or an anchor and ends
/// `stop` after the value at `at` starts, where that is a key or a flag again, or has a
/// `#` after it. Each of them may be the value of the one before, and what is after the
/// last of any.
fn after_stop(seen: &Seen, at: usize, stop: usize) -> Option<usize> {
    let blank = scan::run(seen.view.get(at..)?, is_space);
    let end = at.saturating_add(blank).saturating_add(stop);
    let next = end.saturating_add(scan::run(seen.raw.get(end..)?, is_space));
    let range = word_at(&seen.raw, next);
    let after = seen.raw.get(range.end..)?;
    let noted = after.get(scan::run(after, is_space)) == Some(&b'#');
    let word = seen.raw.get(range)?;
    let signed = word.last().copied().is_some_and(is_key_sign);
    (signed || noted || seen.is_name_at(next)).then_some(next)
}

/// As `opens`, where the value is read.
fn value_at(
    fields: &Fields,
    seen: &Seen,
    at: usize,
    opener: &Opener,
    apostrophe: bool,
    glued: usize,
) -> Opened {
    let Opener {
        key, indent, form, ..
    } = *opener;
    let rest = seen.view.get(at..).unwrap_or_default();
    let blank = scan::run(rest, is_space);
    let at = at.saturating_add(blank);
    let rest = rest.get(blank..).unwrap_or_default();
    let yaml = form == Form::Yaml;
    let below = |begun, block| {
        indent.map(|indent| Below {
            key,
            indent,
            begun,
            block,
            listed: None,
            alone: !yaml && !seen.ends,
        })
    };
    if opener.header || (yaml && indent.is_some() && fields.is_header(rest, true)) {
        return Opened {
            below: below(true, true),
            tail: Some(Tail::Shut),
            since: at,
            ..Opened::default()
        };
    }
    let skipped = if opener.tagged {
        let stop = |end| opener.stop == Some(end);
        fields.properties(rest, true, false, stop).at
    } else {
        0
    };
    let from = at.saturating_add(skipped);
    let rest = rest.get(skipped..).unwrap_or_default();
    let site = form.site(opener.tagged, seen.ends, seen.last);
    if let Some(mut given) = given_to(seen, from, site, false, glued) {
        given.since = from;
        return given;
    }
    if form == Form::Flag
        && from >= glued
        && let Some(opened) = handed(fields, seen, from)
    {
        return opened;
    }
    let around = Around {
        apostrophe,
        backtick: true,
        short: seen.short,
    };
    if let Some((quote, start)) = scan::opening(rest, around) {
        let mut opened = string(seen, from.saturating_add(start), quote, glued, yaml);
        opened.since = from;
        // A backslash in a string that is handed over may say more than one thing.
        let closed = !matches!(
            opened.until,
            Some(Until::Quote(Quoted { glued: false, .. }))
        );
        let content = opened.values.first().cloned().filter(|_| closed);
        let content = content.unwrap_or_default();
        let content = seen.raw.get(content).unwrap_or_default();
        let escaped = form == Form::Joined && quote.is_outer() && content.contains(&b'\\');
        // Nor is one between backticks a string to all that read it: what is after it
        // may be of a key within it.
        if escaped || (quote.is_backtick() && names_more(content)) {
            opened.hidden = Some(from);
        }
        return opened;
    }
    let site = Plain {
        from,
        glued,
        skipped,
        below,
    };
    plain(seen, opener, site)
}

/// Where a value with no quotes is.
struct Plain<F> {
    from: usize,
    /// How far the line was read for what is glued to a value before it.
    glued: usize,
    /// How long the tag and the anchor before it are.
    skipped: usize,
    /// The value that is below its key, where some of it is known to be there or not,
    /// and is a block or none.
    below: F,
}

/// What goes on past the line `seen` of the value with no quotes that `opener` starts.
fn plain<F>(seen: &Seen, opener: &Opener, site: Plain<F>) -> Opened
where
    F: Fn(bool, bool) -> Option<Below>,
{
    let Plain {
        from,
        glued,
        skipped,
        below,
    } = site;
    let (form, yaml) = (opener.form, opener.form == Form::Yaml);
    let rest = seen.view.get(from..).unwrap_or_default();
    // The sign of a tag or an anchor is left of one that is gone.
    let signed = opener.tagged && matches!(rest.first(), Some(b'!' | b'&'));
    let gone = rest.get(usize::from(signed)) == Some(&GONE);
    let nothing = rest.first().is_none_or(|byte| *byte == b'#');
    let mut opened = Opened {
        from: Some(from),
        since: from,
        ..Opened::default()
    };
    // After an `=` a value that goes on below is all there is on its line.
    if nothing || (gone && (yaml || seen.word <= from)) {
        opened.below = below(gone, false);
        opened.tail = opened.below.map(|_| Tail::Open);
    }
    // What is gone is read once, where an anchor before it ends in a key of its
    // own.
    let read = gone && from >= glued;
    // What a flag is given is all of its word.
    let word = if read && form == Form::Flag {
        scan::run(rest, is_word)
    } else {
        0
    };
    let end = from.saturating_add(word);
    let argument = word > 0 && end == seen.view.len();
    // A value that ends as a key does has the next word for that, but where a colon
    // may end a sentence.
    let keyed = !yaml || skipped > 0;
    let on = (read || (!gone && seen.slashes == from)).then(|| seen.glued(from, argument, keyed));
    let mut opened = opened.with(read.then(|| glue(seen, from)), on.flatten());
    let named = form == Form::Flag && read && seen.is_name_at(from);
    if named || (read && keyed && holds_key(seen, from, skipped > 0)) {
        opened.hidden = Some(from);
    }
    if word > 0 {
        opened.values.push(from..end);
        opened.glued = opened.glued.max(Some(end));
    }
    opened
}

/// What goes on past the line `seen` of what a flag is given at `from`, where that is
/// told here: what is no plain word, and the whole of `-p"a b"`, of which the rules
/// know the first word alone. What is after an `=` is told as of a setting.
fn handed(fields: &Fields, seen: &Seen, from: usize) -> Option<Opened> {
    let raw = seen.raw.get(from..)?;
    if matches!(raw.first(), Some(b'=' | b':')) {
        return None;
    }
    let Some(length) = scan::plain_word(raw) else {
        let around = Around {
            short: seen.short,
            ..Around::default()
        };
        let view = seen.view.get(from..)?;
        let open = scan::opening(view, around).filter(|(quote, start)| {
            scan::closing(view.get(*start..).unwrap_or_default(), *quote).is_none()
        });
        return Some(Opened {
            until: open.map(|(quote, _)| Until::Quote(Quoted::of(quote))),
            from: Some(from),
            since: from,
            hidden: Some(from),
            ..Opened::default()
        });
    };
    let letter = from
        .checked_sub(2)
        .is_some_and(|dash| seen.raw.get(dash) == Some(&b'-'));
    let end = from.saturating_add(length);
    let word = from.saturating_add(1)..end.saturating_sub(1);
    let quoted = matches!(raw.first(), Some(b'"' | b'\''));
    (quoted && letter && fields.real(&seen.raw, word.clone()).is_some()).then(|| Opened {
        from: Some(end),
        since: from,
        values: std::iter::once(word).collect(),
        ..Opened::default()
    })
}

/// What goes on past the line `seen` of the string that `quote` began, and what
/// is in which starts at `start`, as a value of `yaml` or JSON or of another.
fn string(seen: &Seen, start: usize, quote: Quote, glued: usize, yaml: bool) -> Opened {
    let content = seen.view.get(start..).unwrap_or_default();
    let Some(closing) = scan::closing(content, quote) else {
        return Opened {
            until: Some(Until::Quote(Quoted::of(quote))),
            values: std::iter::once(start..seen.view.len()).collect(),
            ..Opened::default()
        };
    };
    let after = start.saturating_add(closing.end);
    let opened = Opened {
        from: Some(after),
        ..Opened::default()
    };
    // A string that something is gone from goes whole, as it does where that
    // took its line's end.
    let cut = content.get(..closing.start);
    if !cut.is_some_and(|content| content.contains(&GONE)) {
        return opened;
    }
    let value = start..start.saturating_add(closing.start);
    let opened = Opened {
        values: vec![value],
        ..opened
    };
    let rest = (after >= glued).then(|| glue(seen, after));
    let rest = rest.map(|rest| {
        if quote.is_backtick() {
            rest.whole(seen, after, yaml)
        } else {
            rest
        }
    });
    opened.with(rest, None)
}

/// `ranges` in order, with those that meet as one.
fn merged(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| range.start);
    let mut all: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match all.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => all.push(range),
        }
    }
    all
}

/// What of the `part` of a line of `text` is between the `walls` in it, without
/// the blanks around each, and none that is blank.
fn parts(text: &[u8], part: &Range<usize>, walls: &[Span]) -> Vec<Range<usize>> {
    let mut parts = Vec::new();
    let mut from = part.start;
    let first = walls.partition_point(|wall| wall.range.end <= from);
    let walls = walls.get(first..).unwrap_or_default();
    for wall in walls.iter().take_while(|wall| wall.range.end <= part.end) {
        parts.extend(unblank(text, from..wall.range.start));
        from = wall.range.end;
    }
    parts.extend(unblank(text, from..part.end));
    parts
}

/// `part` of `text` without the blanks around it, or nothing where it holds
/// no more than those.
fn unblank(text: &[u8], part: Range<usize>) -> Option<Range<usize>> {
    let content = text.get(part.clone())?;
    let first = scan::run(content, is_space);
    let last = scan::back(content, is_space);
    (first < last).then(|| part.start.saturating_add(first)..part.start.saturating_add(last))
}
