//! Where in a text the rules match, and writing it without what they matched.

use std::fmt;
use std::ops::Range;

use aho_corasick::AhoCorasick;
use lunarlight_secret::Secret;

use crate::block::{LONGEST_EDGE, Line, Lines, Open};
use crate::drawn::{DRAWN, DRAWN_LENGTH, MarkerKey};
use crate::error::RuleError;
use crate::fields::{Below, Fields, Found};
use crate::keys::Keys;
use crate::report::Report;
use crate::scan;
use crate::shape::Shape;
use crate::spared::{self, Spared};
use crate::taken::{Mark, Places, Shown};

pub(crate) mod body;
mod decoded;
pub(crate) mod marked;

use body::Above;
use decoded::{LONGEST_ESCAPE, MOST_PER_BYTE, quiet};
use marked::{Marked, apart, begins_within, shown, stands_alone};

/// The order of the rule for a line too long to be read whole. Before every
/// other, so that where such a line begins nothing else is counted for it.
pub(crate) const OVERLONG: usize = 0;

/// The order of the marker, which is found like a known value and written back
/// as it was. The known values follow it, then the keys, then the shapes.
const MARKER: usize = 1;

/// The bytes a line ends with. No shape matches across one, which is what lets
/// a stream let go of a line.
pub(crate) fn breaks(byte: u8) -> bool {
    matches!(byte, b'\n' | b'\r')
}

/// Where the first line of `text` ends, if it does.
pub(crate) fn line_end(text: &[u8]) -> Option<usize> {
    let end = scan::run(text, |byte| !breaks(byte));
    (end < text.len()).then_some(end)
}

/// The lines of `text`, as where each starts and ends, without their breaks.
///
/// It does not go through `lunarlight_lines::split`, for two reasons. The
/// text here is bytes, which a log need not write as UTF-8, and that reads a
/// `str`. And each `\r` and each `\n` ends a line of its own here, a `\r\n`
/// two of them with an empty line between: a stream may be cut between the
/// two, and has to answer as the whole text does, which it can only where no
/// byte's meaning depends on the one after it.
pub(crate) fn lines(text: &[u8]) -> impl Iterator<Item = Range<usize>> {
    let mut at = 0_usize;
    text.split(|byte| breaks(*byte)).map(move |line| {
        let start = at;
        at = at.saturating_add(line.len().saturating_add(1));
        start..start.saturating_add(line.len())
    })
}

/// Something a rule matched, and the order of the rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Span {
    pub(crate) range: Range<usize>,
    pub(crate) order: usize,
    /// Whether it goes on from a span that ends where it starts, and needs no
    /// marker of its own.
    pub(crate) joins: bool,
    /// The quote its marker is written between, where it stands for exactly
    /// this span: a number, or a list or an object that its bracket closes,
    /// after a quoted key.
    pub(crate) quote: Option<Range<usize>>,
    /// Whether it is no value whole: a line of a private key that goes on,
    /// or one too long to be read. No marker is drawn from it, as every
    /// private key begins alike.
    pub(crate) part: bool,
}

impl Span {
    pub(crate) fn new(range: Range<usize>, order: usize) -> Self {
        Self {
            range,
            order,
            joins: false,
            quote: None,
            part: order == OVERLONG,
        }
    }
}

/// What a line leaves to the next one, which is all that is remembered of it.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Carried {
    /// The private key that has begun and not ended.
    open: Option<Open>,
    /// The key whose value is the lines below it.
    below: Option<Below>,
    /// Whether the text was read before. A key at the margin was at the margin
    /// then, and what is read again may start within a line.
    again: bool,
}

impl Carried {
    /// What a reading of a text that was read `before` times starts with.
    pub(crate) fn reading(before: usize) -> Self {
        Self {
            again: before > 0,
            ..Self::default()
        }
    }

    /// Whether a private key is open, which the next line may go on.
    pub(crate) const fn keeps_key(&self) -> bool {
        self.open.is_some()
    }

    /// Forgets what the lines before have left.
    fn forget(&mut self) {
        self.open = None;
        self.below = None;
    }
}

/// What a stream has looked for in what it holds, so that what arrives is
/// looked through once, and not again for each line let go of while it is
/// held. A whole text is looked through once, and starts with nothing.
#[derive(Debug, Clone, Default)]
pub(crate) struct Looked {
    /// Each pattern the automaton found, and where.
    found: Vec<(usize, Range<usize>)>,
    /// How much of what is held the automaton has read.
    read: usize,
    /// Where the first line begins that is not known yet to end no private
    /// key and to be of a body.
    ended: usize,
    /// What each line read for a body still to come is to it, by where the
    /// line after it begins, in order.
    above: Vec<(usize, Above)>,
}

impl Looked {
    /// Forgets the first `length` bytes of what is held, as they are let go
    /// of: what starts within them, and where the rest is moves up by them.
    pub(crate) fn forget(&mut self, length: usize) {
        self.found.retain(|(_, range)| range.start >= length);
        for (_, range) in &mut self.found {
            *range = range.start.saturating_sub(length)..range.end.saturating_sub(length);
        }
        self.above.retain(|(_, above)| above.start() >= length);
        for (next, above) in &mut self.above {
            *next = next.saturating_sub(length);
            above.forget(length);
        }
        self.read = self.read.saturating_sub(length);
        self.ended = self.ended.saturating_sub(length);
    }
}

/// How many times a text is read. A reading that removes something may leave
/// something for the next, and this is what keeps a text from being read once for
/// everything in it. Few texts need a second.
pub(crate) const READINGS: usize = 8;

/// The rules: the marker, the known values, the keys and the shapes, and
/// what is spared them.
#[derive(Clone)]
pub(crate) struct Rules {
    marker: String,
    /// The markers that name a known value, each once, where they are
    /// written.
    named: Vec<String>,
    /// How each known value is shown, by its place among them.
    shown: Vec<Shown>,
    keys: Keys,
    fields: Fields,
    shapes: Vec<Shape>,
    key_lines: Lines,
    /// The marker, the known values and the named markers, as one
    /// automaton.
    exact: AhoCorasick,
    /// What a report calls each rule, by its order.
    names: Vec<String>,
    /// How many bytes at the end of an unfinished text may belong to a known
    /// value, or to a marker that keeps one from counting, where a text is
    /// read by its bytes; and where it is read by its lines, and only a value
    /// of several lines can lie across the end of one.
    reach: usize,
    reach_lines: usize,
    /// The references and the values handed, which no key or shape takes.
    spared: Spared,
    /// The key markers are drawn with, where they are.
    key: Option<MarkerKey>,
}

/// The names of the rules and no value: the automaton is made of the values.
impl fmt::Debug for Rules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Rules")
            .field("marker", &self.marker)
            .field("rules", &self.names)
            .field("spared", &self.spared)
            .finish_non_exhaustive()
    }
}

impl Rules {
    /// The rules over `known`, `keys` and `shapes`, writing `marker`, and
    /// for a known value of a name that is shown, where they are known
    /// `by_name`, the marker that names it. A name under one of `references`
    /// says where a secret lives, where they are given. Every other marker is
    /// drawn from its value with `key`, where that is given.
    ///
    /// A blank value is left out, as a credential that was never set: looked
    /// for, it would be found between every two letters.
    pub(crate) fn new(
        marker: &str,
        known: &[Secret<String>],
        by_name: bool,
        keys: Keys,
        shapes: Vec<Shape>,
        references: Option<Keys>,
        key: Option<MarkerKey>,
    ) -> Result<Self, RuleError> {
        let known: Vec<&Secret<String>> = known
            .iter()
            .filter(|secret| !secret.expose().trim().is_empty())
            .collect();
        let values = || known.iter().map(|secret| secret.expose().as_bytes());
        let (walls, shown) = if by_name {
            shown(&known)
        } else {
            (Vec::new(), Vec::new())
        };
        let drawn = key.as_ref().map(|_| DRAWN);
        let mut others = walls.iter().map(String::as_str).chain(drawn);
        if !stands_alone(marker) || others.any(|other| begins_within(marker, other)) {
            return Err(RuleError::Marker {
                marker: marker.to_owned(),
            });
        }
        let names = ["overlong".to_owned(), String::new()]
            .into_iter()
            .chain(known.iter().map(|secret| {
                secret
                    .name()
                    .map_or_else(|| "known".to_owned(), |name| format!("known:{name}"))
            }))
            .chain(keys.written().map(|entry| format!("key:{entry}")))
            .chain(shapes.iter().map(|shape| format!("shape:{}", shape.name())))
            .collect();
        // A stream that reads by lines lets go at the end of one, and only a
        // value of several lines can lie across one. A named marker is as much
        // a wall as the marker is. Read by its bytes, a value may be escaped,
        // which writes a byte in as many as six, and an escape that ends
        // within reach is read whole.
        let longest = walls
            .iter()
            .map(String::len)
            .chain(drawn.map(|_| DRAWN_LENGTH))
            .fold(marker.len(), usize::max);
        let reach = |lines: bool| {
            values()
                .filter(|value| !lines || line_end(value).is_some())
                .map(|value| {
                    let written = if lines {
                        value.len()
                    } else {
                        value
                            .len()
                            .saturating_mul(MOST_PER_BYTE)
                            .saturating_add(LONGEST_ESCAPE)
                    };
                    written.saturating_add(longest)
                })
                .max()
                .unwrap_or_default()
        };
        let (reach, reach_lines) = (reach(false), reach(true));
        let patterns: Vec<&[u8]> = std::iter::once(marker.as_bytes())
            .chain(values())
            .chain(walls.iter().map(String::as_bytes))
            .chain(drawn.map(str::as_bytes))
            .collect();
        Ok(Self {
            exact: exact(&patterns)?,
            marker: marker.to_owned(),
            named: walls,
            shown,
            fields: Fields::new()?,
            key_lines: Lines::new()?,
            keys,
            shapes,
            names,
            reach,
            reach_lines,
            spared: Spared::new(references)?,
            key,
        })
    }

    /// The same rules, leaving `handed` where each stands alone, and no
    /// other value handed.
    pub(crate) fn handing(&self, handed: &[Secret<String>]) -> Result<Self, RuleError> {
        Ok(Self {
            spared: self.spared.handing(handed)?,
            ..self.clone()
        })
    }

    /// Whether `value`, under `key` in a document, is left whole by the
    /// key's rule, as it is spared.
    pub(crate) fn spares(&self, key: &str, value: &str) -> bool {
        self.spared.spares(key, value)
    }

    /// How many bytes at the end of an unfinished text may belong to a known
    /// value, as it is read.
    fn reach(&self) -> usize {
        if self.by_line() {
            self.reach_lines
        } else {
            self.reach
        }
    }

    pub(crate) fn marker(&self) -> &str {
        &self.marker
    }

    /// The order of the rule the pattern at `pattern` of the automaton is
    /// of: the marker and each named marker are walls alike, and each known
    /// value has its own.
    fn order(&self, pattern: usize) -> usize {
        if pattern > self.known() {
            MARKER
        } else {
            MARKER.saturating_add(pattern)
        }
    }

    /// How many known values there are: the names of the rules hold the
    /// two before them, and the keys and the shapes after.
    fn known(&self) -> usize {
        self.first_key().saturating_sub(MARKER.saturating_add(1))
    }

    /// How a span of the rule of `order` shows in its marker: by its name
    /// where it is a known value that is shown so. A line too long to be read
    /// holds more than a name could say.
    fn shown(&self, order: usize) -> Shown {
        if order == OVERLONG {
            return Shown::Plain;
        }
        order
            .checked_sub(MARKER.saturating_add(1))
            .and_then(|known| self.shown.get(known))
            .copied()
            .unwrap_or(Shown::Open)
    }

    /// The name of the rule for what is under `key`, if there is one.
    pub(crate) fn key(&self, key: &str) -> Option<String> {
        let position = self.keys.position(key)?;
        self.names
            .get(self.first_key().saturating_add(position))
            .cloned()
    }

    /// Whether `key` is one of [`Keys::settings`], whose value goes whatever
    /// it says.
    pub(crate) fn is_setting(&self, key: &str) -> bool {
        self.keys.is_setting(key)
    }

    fn first_key(&self) -> usize {
        self.first_shape()
            .saturating_sub(self.keys.written().count())
    }

    fn first_shape(&self) -> usize {
        self.names.len().saturating_sub(self.shapes.len())
    }

    /// How much to keep of the end of a line that is too long: what may begin a
    /// known value, or the edge of a private key.
    pub(crate) fn kept(&self) -> usize {
        self.reach().max(LONGEST_EDGE)
    }

    /// Changes what is `carried` for `text`, which is of a line too long to be
    /// read, and which begins before `text` where it is `cut`.
    pub(crate) fn passed(&self, text: &[u8], cut: bool, carried: &mut Carried) {
        if self.shapes.iter().any(Shape::is_block) {
            carried.open = self.key_lines.passed(text, cut, carried.open);
        }
    }

    /// Whether a line is read whole or not at all, which is so when there are
    /// shapes or keys, as a pattern has no length to hold back, and when
    /// values are handed, as whether one stands alone is said by the bytes
    /// on either side of it, and a line's start has none before it however
    /// the text was cut.
    pub(crate) fn by_line(&self) -> bool {
        !(self.shapes.is_empty() && self.keys.is_empty()) || self.spared.hands()
    }

    /// How much of an unfinished `text` no later text can change the answer
    /// for. Its first line ends at `ended`, so nothing before that is looked
    /// at, and its last break is just before `broken`, so that a long last line
    /// is not looked through again for each piece of it.
    ///
    /// Read by its bytes, a text is let go of between two escapes, where what
    /// is after reads alone as it does in the whole.
    pub(crate) fn settled(&self, text: &[u8], ended: usize, broken: usize) -> usize {
        let seen = text.len().saturating_sub(self.reach());
        if self.by_line() {
            if broken <= seen {
                return if broken > ended { broken } else { 0 };
            }
            match text.get(ended..seen) {
                Some(after) => match scan::back(after, |byte| !breaks(byte)) {
                    0 => 0,
                    end => ended.saturating_add(end),
                },
                None => 0,
            }
        } else {
            quiet(text, seen)
        }
    }

    /// Everything the rules match in `text` that starts before `until`.
    ///
    /// The known values are looked for as they overlap, because the end of one
    /// may be the start of another, and the leftmost alone would leave the rest
    /// of the second; and in each line as it reads decoded, as well as as it
    /// is.
    ///
    /// `carried` is what the line before `text` left it and, after, what the line
    /// before `until` leaves. The lines in `unread` are too long to be read, and
    /// where `text` is `cut`, the first of them began before it.
    ///
    /// Of the lines from `until` on, the ends of private keys are read: one
    /// runs back over lines before `until`, which do not wait for it.
    pub(crate) fn spans(
        &self,
        text: &[u8],
        until: usize,
        carried: &mut Carried,
        unread: &[Range<usize>],
        cut: bool,
        looked: &mut Looked,
    ) -> Vec<Span> {
        let (mut markers, mut spans): (Vec<Span>, Vec<Span>) = self
            .exactly(text, looked)
            .into_iter()
            .filter_map(|(pattern, range)| {
                let range = self.found(text, pattern, range)?;
                Some(Span::new(range, self.order(pattern)))
            })
            .partition(|span| span.order == MARKER);
        // A known value may be escaped, as a URL, a form or JSON writes it.
        let decoded = self.decoded(text, &spans);
        spans.extend(decoded);
        // A marker of one's own may share text with a named one. Where two
        // walls do, they are one. A known value that holds a marker whole
        // goes with it, or a secret with the marker in it would be shown;
        // one that holds a part of one is a value the wall cuts.
        markers = apart(markers);
        spans.retain(|span| span.range.start < until && holds_whole(&markers, &span.range));
        // What starts at `until` or later is answered for with what follows it.
        let later = until..;
        let next = markers.iter().map(start).find(|at| later.contains(at));
        markers.retain(|marker| !later.contains(&marker.range.start));
        if self.by_line() {
            let mut from = 0;
            // In a line that is not read, a marker is text like the rest of it.
            let walls = markers
                .iter()
                .filter(|marker| !within(unread, marker.range.start));
            for marker in walls {
                self.read(
                    text,
                    from..marker.range.start,
                    carried,
                    unread,
                    cut,
                    &mut spans,
                );
                from = marker.range.end;
                carried.forget();
            }
            let floor = self.read(text, from..until, carried, unread, cut, &mut spans);
            let wall = next.unwrap_or(text.len());
            let ended = &mut looked.ended;
            spans.extend(self.ends_after(text, floor, until, wall, unread, ended));
        }
        self.spare(text, &mut spans);
        spans.extend(markers);
        spans
    }

    /// Where each pattern of the automaton is in `text`, also where they
    /// overlap, as `looked` has them: what it found before, and what is in
    /// what it has not read, with as much before that as a pattern can lie
    /// across.
    fn exactly(&self, text: &[u8], looked: &mut Looked) -> Vec<(usize, Range<usize>)> {
        let read = looked.read.min(text.len());
        let from = read.saturating_sub(self.exact.max_pattern_len().saturating_sub(1));
        let unread = text.get(from..).unwrap_or_default();
        scan::looked(unread.len());
        let found = self.exact.try_find_overlapping_iter(unread);
        looked
            .found
            .extend(found.into_iter().flatten().filter_map(|found| {
                let range = from.saturating_add(found.start())..from.saturating_add(found.end());
                (range.end > read).then(|| (found.pattern().as_usize(), range))
            }));
        looked.read = text.len();
        looked.found.clone()
    }

    /// Leaves out of `spans` what is within a value handed that stands alone
    /// in `text`, and what a key or a shape took within a marker that names a
    /// secret. A known value is a secret beside a name, so only a value
    /// handed spares one.
    fn spare(&self, text: &[u8], spans: &mut Vec<Span>) {
        let handed = spared::Places::new(self.spared.handed_in(text));
        let named = spared::Places::new(self.spared.names(text));
        let first_key = self.first_key();
        spans.retain(|span| {
            span.order == OVERLONG
                || !(handed.hold(&span.range)
                    || (span.order >= first_key && named.hold(&span.range)))
        });
    }

    /// Where a text is cut instead of at `at`, if that is within a marker among
    /// `spans`: where the marker starts.
    pub(crate) fn cut(spans: &[Span], at: usize) -> Option<usize> {
        spans
            .iter()
            .find(|span| span.order == MARKER && span.range.end > at)
            .map(|span| span.range.start)
    }

    /// Adds what the keys and the shapes match within `piece`, line by line.
    /// Where `text` is `cut`, the line it starts with began before it.
    ///
    /// Answers where the lines of a key that was open end, as an end with no
    /// beginning runs back over none of them: they are its own.
    fn read(
        &self,
        text: &[u8],
        piece: Range<usize>,
        carried: &mut Carried,
        unread: &[Range<usize>],
        cut: bool,
        spans: &mut Vec<Span>,
    ) -> usize {
        let Range { start, end } = piece;
        let given = text;
        let mut floor = start;
        for line in lines(text.get(piece).unwrap_or_default()) {
            let line = start.saturating_add(line.start)..start.saturating_add(line.end);
            let text = text.get(line.clone()).unwrap_or_default();
            // A line within a key goes with its break, or a stream could not
            // let go of the break before it has seen the next line.
            let whole = line.start..end.min(line.end.saturating_add(1));
            if within(unread, line.start) {
                self.passed(text, cut && line.start == 0, carried);
                if carried.open.is_some() {
                    spans.push(Span {
                        joins: true,
                        ..Span::new(line.end..whole.end, OVERLONG)
                    });
                }
                continue;
            }
            let fresh = carried.open.is_none();
            if self.go_on(text, &whole, carried, spans) {
                floor = whole.end;
            }
            if text.is_empty() {
                continue;
            }
            self.fields_in(given, &line, carried, spans);
            self.shapes_in(text, &line, &whole, carried, spans);
            if fresh {
                self.run_back(given, floor, &line, unread, spans);
            }
        }
        floor
    }

    /// Adds what the keys match within the `line` of `given`.
    fn fields_in(
        &self,
        given: &[u8],
        line: &Range<usize>,
        carried: &mut Carried,
        spans: &mut Vec<Span>,
    ) {
        let text = given.get(line.clone()).unwrap_or_default();
        // Where a marker follows, the last word here was not the last of its
        // line. Read as if it were, each marker would uncover another one,
        // and a line of nothing but keys would be read once for every key.
        let ended = given.get(line.end).is_none_or(|byte| breaks(*byte));
        let readable = if ended { trimmed(text) } else { text };
        let (mut found, below) = self
            .fields
            .found(readable, &self.keys, self.spared.references());
        let mut overlong = None;
        if let Some(value) = carried.below {
            match value.part(readable) {
                Some(part) if part.is_empty() => {}
                // A line past the most a value below is read over is
                // `overlong`, and ends it.
                Some(part) => {
                    carried.below = value.took();
                    if carried.below.is_some() {
                        found.push(Found::new(value.key, part));
                    } else {
                        overlong = Some(part);
                    }
                }
                None => carried.below = None,
            }
        }
        // What is after a marker is not at the margin, whatever is before it.
        let starts = line.start == 0
            || given
                .get(line.start.saturating_sub(1))
                .is_some_and(|byte| breaks(*byte));
        carried.below = carried.below.or(below.filter(|_| starts && !carried.again));
        let placed = |range: Range<usize>| {
            line.start.saturating_add(range.start)..line.start.saturating_add(range.end)
        };
        spans.extend(found.into_iter().map(|found| Span {
            quote: found.quote.map(placed),
            ..Span::new(
                placed(found.value),
                self.first_key().saturating_add(found.key),
            )
        }));
        spans.extend(overlong.map(|part| Span::new(placed(part), OVERLONG)));
    }

    /// Adds what the shapes match within `text`, which is `line`, and which
    /// goes with its break to the end of `whole`.
    fn shapes_in(
        &self,
        text: &[u8],
        line: &Range<usize>,
        whole: &Range<usize>,
        carried: &mut Carried,
        spans: &mut Vec<Span>,
    ) {
        for (order, shape) in (self.first_shape()..).zip(&self.shapes) {
            // Where the last private key of the line goes on past it.
            let mut goes_on = None;
            let found: Vec<_> = if shape.is_block() {
                let (mut found, open) = self.key_lines.found(text);
                if let Some(last) = found.last_mut() {
                    carried.open = open;
                    if open.is_some() {
                        last.end = whole.end.saturating_sub(line.start);
                        goes_on = Some(last.start);
                    }
                }
                found
            } else {
                shape.found(text).collect()
            };
            spans.extend(found.into_iter().map(|found| {
                let placed =
                    line.start.saturating_add(found.start)..line.start.saturating_add(found.end);
                Span {
                    part: goes_on == Some(found.start),
                    ..Span::new(placed, order)
                }
            }));
        }
    }

    /// Adds what of a line belongs to the private key that is open, and
    /// answers whether any of it does.
    fn go_on(
        &self,
        text: &[u8],
        whole: &Range<usize>,
        carried: &mut Carried,
        spans: &mut Vec<Span>,
    ) -> bool {
        let Some(key) = &mut carried.open else {
            return false;
        };
        let end = match self.key_lines.read(text, key) {
            Line::Within => whole.end,
            Line::Last(end) => {
                carried.open = None;
                whole.start.saturating_add(end)
            }
            Line::Outside => {
                carried.open = None;
                return false;
            }
        };
        // The first of its line, so that it is what joins the marker before it.
        spans.push(Span {
            joins: true,
            ..Span::new(whole.start..end, OVERLONG)
        });
        true
    }

    /// Writes the `part` of `text` to `out`, with a marker in place of each
    /// span, and one for spans that overlap. What comes before the part is
    /// already answered for, by a marker written earlier.
    ///
    /// A marker whose name hangs on what comes after the part is not written:
    /// it is left `open`, for the part after this one, and so is what was
    /// left open before this one the first of its markers.
    ///
    /// Answers how far past the part the last marker stands for.
    pub(crate) fn write(
        &self,
        text: &[u8],
        part: &Range<usize>,
        spans: Vec<Span>,
        open: &mut Option<Mark>,
        out: &mut Vec<u8>,
        report: &mut Report,
    ) -> usize {
        let mut marked = self.marked(text, spans, part.start, open.take());
        *open = marked.left_open(part.end);
        let end = open.as_ref().map_or(part.end, |mark| mark.range.start);
        self.write_marks(text, end, &marked, out, report);
        marked.covered.saturating_sub(part.end)
    }

    /// Where each part of what [`write`](Self::write) writes of `part` of
    /// `text`, with `spans` and the mark left `open` before it, came from in
    /// `text`.
    pub(crate) fn places(
        &self,
        text: &[u8],
        part: &Range<usize>,
        spans: Vec<Span>,
        open: Option<Mark>,
    ) -> Places {
        let mut marked = self.marked(text, spans, part.start, open);
        let end = marked
            .left_open(part.end)
            .map_or(part.end, |mark| mark.range.start);
        let mut places = Places::new(end);
        self.place(&mut places, marked, end);
        places
    }

    /// Moves `places` on over a writing of what is `marked` in the text as
    /// it reads now, up to `end`: what is before where the writing starts
    /// is let go of, and each mark stands that much less far into it.
    fn place(&self, places: &mut Places, marked: Marked, end: usize) {
        let from = marked.from;
        places.after(from);
        let marks: Vec<Mark> = marked
            .marks
            .into_iter()
            .map(|mark| Mark {
                range: mark.range.start.saturating_sub(from)..mark.range.end.saturating_sub(from),
                ..mark
            })
            .collect();
        places.read(&marks, end.saturating_sub(from), |mark| {
            self.marker_length(mark)
        });
    }

    /// How many bytes the marker of `mark` is written as, with the quote it
    /// is written between.
    fn marker_length(&self, mark: &Mark) -> usize {
        let quote = mark.quote.as_ref().map_or(0, ExactSizeIterator::len);
        self.written(mark)
            .len()
            .saturating_add(quote.saturating_mul(2))
    }

    /// Writes `text` up to `end` to `out`, from where what is `marked` starts
    /// to be written, with a marker in place of each of its marks, and a
    /// marker that was there already written back as it was.
    fn write_marks(
        &self,
        text: &[u8],
        end: usize,
        marked: &Marked,
        out: &mut Vec<u8>,
        report: &mut Report,
    ) {
        let mut written = marked.from;
        for mark in &marked.marks {
            out.extend(text.get(written..mark.range.start).unwrap_or_default());
            if mark.taken {
                let quote = mark
                    .quote
                    .clone()
                    .and_then(|quote| text.get(quote))
                    .unwrap_or_default();
                out.extend(quote);
                out.extend(self.written(mark).as_bytes());
                out.extend(quote);
                self.count(mark.order, report);
            } else {
                out.extend(text.get(mark.range.clone()).unwrap_or_default());
            }
            written = mark.range.end;
        }
        out.extend(text.get(written..end).unwrap_or_default());
    }

    /// Writes one marker, for the rule of `order`.
    pub(crate) fn mark(&self, order: usize, out: &mut Vec<u8>, report: &mut Report) {
        out.extend(self.marker.as_bytes());
        if order != MARKER {
            self.count(order, report);
        }
    }

    /// Counts one marker written for the rule of `order`.
    pub(crate) fn count(&self, order: usize, report: &mut Report) {
        report.add(self.name(order));
    }

    /// What a report calls the rule of `order`.
    pub(crate) fn name(&self, order: usize) -> &str {
        self.names.get(order).map_or("", String::as_str)
    }

    /// `text`, which was read `before` so often, without what the rules match, or
    /// nothing where they match nothing.
    ///
    /// Read again until nothing is left to remove. Few texts leave something for
    /// a second reading. A shape of the caller's may: one that asks for the end
    /// of a line finds one where a marker stands. What still has something in it
    /// after [`READINGS`] goes as a whole line, which leaves nothing.
    pub(crate) fn redacted(
        &self,
        text: &[u8],
        before: usize,
        report: &mut Report,
    ) -> Option<Vec<u8>> {
        self.redacted_placed(text, before, report, None)
    }

    /// The ranges of `text` that each marker [`redacted`](Self::redacted)
    /// writes in it stands for, in order, where a rule took them, each with
    /// the order of the rule it is counted for. A marker that was there
    /// already is none of them.
    pub(crate) fn taken(&self, text: &[u8]) -> Vec<(Range<usize>, usize)> {
        let mut places = Places::new(text.len());
        self.redacted_placed(text, 0, &mut Report::default(), Some(&mut places));
        places.taken()
    }

    /// As [`redacted`](Self::redacted), keeping `places` to where each part
    /// of what is written came from.
    fn redacted_placed(
        &self,
        text: &[u8],
        before: usize,
        report: &mut Report,
        mut places: Option<&mut Places>,
    ) -> Option<Vec<u8>> {
        let mut redacted = self.reading(text, before, report, places.as_deref_mut())?;
        for before in before.saturating_add(1)..=READINGS {
            match self.reading(&redacted, before, report, places.as_deref_mut()) {
                Some(again) => redacted = again,
                None => break,
            }
        }
        Some(redacted)
    }

    /// `text` with each match replaced once, or the line it is in where it was
    /// read [`READINGS`] times `before`, or nothing where there is none.
    fn reading(
        &self,
        text: &[u8],
        before: usize,
        report: &mut Report,
        places: Option<&mut Places>,
    ) -> Option<Vec<u8>> {
        let (out, marked) =
            self.reading_marked(text, before, &mut Carried::reading(before), report)?;
        if let Some(places) = places {
            places.read(&marked.marks, text.len(), |mark| self.marker_length(mark));
        }
        Some(out)
    }

    /// As [`reading`](Self::reading), where `text` goes on from lines that
    /// left `carried`, and leaves it to the lines after it.
    pub(crate) fn reading_on(
        &self,
        text: &[u8],
        before: usize,
        carried: &mut Carried,
        report: &mut Report,
        places: Option<&mut Places>,
    ) -> Option<Vec<u8>> {
        let (out, marked) = self.reading_marked(text, before, carried, report)?;
        if let Some(places) = places {
            self.place(places, marked, text.len());
        }
        Some(out)
    }

    /// As [`reading_on`](Self::reading_on), with where each marker it wrote
    /// stands in `text`.
    fn reading_marked(
        &self,
        text: &[u8],
        before: usize,
        carried: &mut Carried,
        report: &mut Report,
    ) -> Option<(Vec<u8>, Marked)> {
        let looked = &mut Looked::default();
        let mut spans = self.spans(text, text.len(), carried, &[], false, looked);
        if spans.iter().all(|span| span.order == MARKER) {
            return None;
        }
        // A whole line holds more than a name could say.
        let marked = if before == READINGS {
            spans = whole_lines(text, spans);
            Marked::new(spans, 0, None, |_| Shown::Plain)
        } else {
            self.marked(text, spans, 0, None)
        };
        let mut out = Vec::with_capacity(text.len());
        self.write_marks(text, text.len(), &marked, &mut out, report);
        Some((out, marked))
    }
}

/// A search for each of `patterns` at once. Every search of the crate is
/// built from a list of them, so the module carries one copy of the code
/// that builds one, and not one for each way a list is put together.
///
/// # Errors
///
/// [`RuleError::Known`] where they are too many, or too long, to be looked
/// for at once.
pub(crate) fn exact(patterns: &[&[u8]]) -> Result<AhoCorasick, RuleError> {
    AhoCorasick::new(patterns).or(Err(RuleError::Known))
}

/// Where `span` starts, by which spans are put in order: one function for
/// each sort of them by it, so the module carries one copy of the sort.
pub(crate) fn start(span: &Span) -> usize {
    span.range.start
}

/// The lines of `text` in which one of `spans` starts, and the markers of the
/// others.
fn whole_lines(text: &[u8], mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(start);
    let mut spans = spans.into_iter().peekable();
    let mut whole = Vec::new();
    for line in lines(text) {
        let mut found = Vec::new();
        while let Some(span) = spans.next_if(|span| span.range.start <= line.end) {
            found.push(span);
        }
        match found.iter().find(|span| span.order != MARKER) {
            Some(span) => whole.push(Span::new(line, span.order)),
            None => whole.extend(found),
        }
    }
    whole
}

/// `line` without the spaces it ends with.
fn trimmed(line: &[u8]) -> &[u8] {
    let end = line
        .iter()
        .rposition(|byte| !matches!(byte, b' ' | b'\t'))
        .map_or(0, |last| last.saturating_add(1));
    line.get(..end).unwrap_or_default()
}

/// Whether `at` is in one of `lines`, which are in order and apart.
fn within(lines: &[Range<usize>], at: usize) -> bool {
    lines
        .get(lines.partition_point(|line| line.end <= at))
        .is_some_and(|line| line.contains(&at))
}

/// Whether `range` holds whole each of `markers`, which are in order and
/// apart, that it shares text with, and is none of them. It is written as
/// one marker with those it holds, in which no reading after finds it again;
/// one that is a marker itself would be found by every reading.
fn holds_whole(markers: &[Span], range: &Range<usize>) -> bool {
    let next = markers.partition_point(|marker| marker.range.end <= range.start);
    markers
        .get(next..)
        .unwrap_or_default()
        .iter()
        .take_while(|marker| marker.range.start < range.end)
        .all(|marker| {
            range.start <= marker.range.start
                && marker.range.end <= range.end
                && marker.range != *range
        })
}

#[cfg(test)]
mod tests;
