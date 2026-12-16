//! Where in a text the rules match, and writing it without what they matched.

use std::fmt;
use std::ops::Range;

use aho_corasick::AhoCorasick;
use lunarlight_secret::{Secret, redaction};

use crate::block::{FULL, LONGEST_EDGE, Line, Lines, Open, RUN, count};
use crate::error::RuleError;
use crate::fields::{Below, Fields};
use crate::keys::Keys;
use crate::report::Report;
use crate::scan;
use crate::shape::Shape;
use crate::spared::{self, Spared};
use crate::taken::{Mark, Places, Shown};

/// The order of the rule for a line too long to be read whole. Before every
/// other, so that where such a line begins nothing else is counted for it.
pub(crate) const OVERLONG: usize = 0;

/// The order of the marker, which is found like a known value and written back
/// as it was. The known values follow it, then the keys, then the shapes.
const MARKER: usize = 1;

/// The longest name, in bytes, a known value is shown by in its marker.
/// A name is a configuration's word for a secret, and a longer one is more
/// likely a value than a name, and makes a log line hard to read.
pub(crate) const LONGEST_SHOWN_NAME: usize = 64;

/// The signs a name shown in a marker may hold beside the ASCII letters and
/// digits: none that ends a marker, begins another, or breaks a line.
pub(crate) const SHOWN_NAME_SIGNS: &str = "-._";

/// Whether a known value of `name` is shown by it in its marker: a name of
/// one to [`LONGEST_SHOWN_NAME`] ASCII letters, digits and
/// [`SHOWN_NAME_SIGNS`]. Any other is written as no name, since a name that
/// could hold anything could hold a secret, or a marker's end.
fn is_shown(name: &str) -> bool {
    (1..=LONGEST_SHOWN_NAME).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || SHOWN_NAME_SIGNS.as_bytes().contains(&byte))
}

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
}

impl Span {
    pub(crate) fn new(range: Range<usize>, order: usize) -> Self {
        Self {
            range,
            order,
            joins: false,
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
    /// says where a secret lives, where they are given.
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
    ) -> Result<Self, RuleError> {
        if !stands_alone(marker) {
            return Err(RuleError::Marker {
                marker: marker.to_owned(),
            });
        }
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
        // a wall as the marker is.
        let longest = walls.iter().map(String::len).fold(marker.len(), usize::max);
        let reach = |lines: bool| {
            values()
                .filter(|value| !lines || line_end(value).is_some())
                .map(|value| value.len().saturating_add(longest))
                .max()
                .unwrap_or_default()
        };
        let (reach, reach_lines) = (reach(false), reach(true));
        let patterns = std::iter::once(marker.as_bytes())
            .chain(values())
            .chain(walls.iter().map(String::as_bytes));
        Ok(Self {
            exact: AhoCorasick::new(patterns).or(Err(RuleError::Known))?,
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
            spared: Spared::new(references),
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
    /// where it is a known value that is shown so.
    fn shown(&self, order: usize) -> Shown {
        order
            .checked_sub(MARKER.saturating_add(1))
            .and_then(|known| self.shown.get(known))
            .copied()
            .unwrap_or(Shown::Open)
    }

    /// The marker a mark that is `shown` so is written as.
    fn written(&self, shown: Shown) -> &str {
        match shown {
            Shown::Named(at) => self.named.get(at).map_or(&self.marker, String::as_str),
            Shown::Open | Shown::Plain => &self.marker,
        }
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
    /// read.
    pub(crate) fn passed(&self, text: &[u8], carried: &mut Carried) {
        if self.shapes.iter().any(Shape::is_block) {
            carried.open = self.key_lines.passed(text, carried.open);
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
            seen
        }
    }

    /// Everything the rules match in `text` that starts before `until`.
    ///
    /// The known values are looked for as they overlap, because the end of one
    /// may be the start of another, and the leftmost alone would leave the rest
    /// of the second.
    ///
    /// `carried` is what the line before `text` left it and, after, what the line
    /// before `until` leaves. The lines in `unread` are too long to be read.
    pub(crate) fn spans(
        &self,
        text: &[u8],
        until: usize,
        carried: &mut Carried,
        unread: &[Range<usize>],
    ) -> Vec<Span> {
        scan::looked(text.len());
        let (mut markers, mut spans): (Vec<Span>, Vec<Span>) = self
            .exact
            .try_find_overlapping_iter(text)
            .into_iter()
            .flatten()
            .map(|found| Span::new(found.range(), self.order(found.pattern().as_usize())))
            .partition(|span| span.order == MARKER);
        // A marker of one's own may share text with a named one. Where two
        // walls do, they are one.
        markers = apart(markers);
        spans.retain(|span| span.range.start < until && !overlaps(&markers, &span.range));
        // What starts at `until` or later is answered for with what follows it.
        let later = until..;
        markers.retain(|marker| !later.contains(&marker.range.start));
        if self.by_line() {
            let mut from = 0;
            // In a line that is not read, a marker is text like the rest of it.
            let walls = markers
                .iter()
                .filter(|marker| !within(unread, marker.range.start));
            for marker in walls {
                self.read(text, from..marker.range.start, carried, unread, &mut spans);
                from = marker.range.end;
                carried.forget();
            }
            self.read(text, from..until, carried, unread, &mut spans);
        }
        self.spare(text, &mut spans);
        spans.extend(markers);
        spans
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
    fn read(
        &self,
        text: &[u8],
        piece: Range<usize>,
        carried: &mut Carried,
        unread: &[Range<usize>],
        spans: &mut Vec<Span>,
    ) {
        let Range { start, end } = piece;
        let given = text;
        // Where the lines of a key that was open end, as an end with no
        // beginning runs back over none of them: they are its own.
        let mut floor = start;
        for line in lines(text.get(piece).unwrap_or_default()) {
            let line = start.saturating_add(line.start)..start.saturating_add(line.end);
            let text = text.get(line.clone()).unwrap_or_default();
            // A line within a key goes with its break, or a stream could not
            // let go of the break before it has seen the next line.
            let whole = line.start..end.min(line.end.saturating_add(1));
            if within(unread, line.start) {
                self.passed(text, carried);
                if carried.open.is_some() {
                    spans.push(Span {
                        range: line.end..whole.end,
                        order: OVERLONG,
                        joins: true,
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
    }

    /// Adds the private key that ends in `line` where none began before it:
    /// the lines of its body right above it, after `floor`, and its end.
    fn run_back(
        &self,
        given: &[u8],
        floor: usize,
        line: &Range<usize>,
        unread: &[Range<usize>],
        spans: &mut Vec<Span>,
    ) {
        let Some(order) = self.shapes.iter().position(Shape::is_block) else {
            return;
        };
        let text = given.get(line.clone()).unwrap_or_default();
        let Some(end) = self.key_lines.first_end(text) else {
            return;
        };
        let before = count(text.get(..end.start).unwrap_or_default());
        let body = |above: Range<usize>| {
            let read = !within(unread, above.start);
            let above = given.get(above).unwrap_or_default();
            read.then(|| self.key_lines.body(above, before)).flatten()
        };
        if let Some(start) = run_start(given, floor, line.start, body) {
            spans.push(Span::new(
                start..line.start.saturating_add(end.end),
                self.first_shape().saturating_add(order),
            ));
        }
    }

    /// Where to let go of an unfinished `text` instead of at `until`, the
    /// start of a line: before the lines of a key's body that an end in a
    /// line still to come could run back over. The lines of a key that was
    /// open before `text`, as `carried` says, are none of those.
    pub(crate) fn held_back(&self, text: &[u8], until: usize, carried: Option<&Carried>) -> usize {
        if !self.shapes.iter().any(Shape::is_block) {
            return until;
        }
        let open = carried.and_then(|carried| carried.open);
        let floor = self.after_key(text.get(..until).unwrap_or_default(), open);
        let body = |line: Range<usize>| {
            self.key_lines
                .may_be_body(text.get(line).unwrap_or_default())
        };
        run_start(text, floor, until, body).map_or(until, |start| {
            // The line it is in is let go of whole.
            text.get(..start)
                .and_then(|before| before.iter().rposition(|byte| breaks(*byte)))
                .map_or(0, |end| end.saturating_add(1))
        })
    }

    /// Where the lines of `text` that are of the key that is `open` before it
    /// end: at the first that is not one, or at the end of `text`.
    fn after_key(&self, text: &[u8], open: Option<Open>) -> usize {
        let Some(mut key) = open else { return 0 };
        lines(text)
            .find(|line| {
                let line = text.get(line.clone()).unwrap_or_default();
                !matches!(self.key_lines.read(line, &mut key), Line::Within)
            })
            .map_or(text.len(), |line| line.start)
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
        if let Some(value) = carried.below {
            match value.part(readable) {
                Some(part) if part.is_empty() => {}
                Some(part) => found.push((value.key, part)),
                None => carried.below = None,
            }
        }
        // What is after a marker is not at the margin, whatever is before it.
        let starts = line.start == 0
            || given
                .get(line.start.saturating_sub(1))
                .is_some_and(|byte| breaks(*byte));
        carried.below = carried.below.or(below.filter(|_| starts && !carried.again));
        spans.extend(found.into_iter().map(|(key, found)| {
            Span::new(
                line.start.saturating_add(found.start)..line.start.saturating_add(found.end),
                self.first_key().saturating_add(key),
            )
        }));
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
            let found: Vec<_> = if shape.is_block() {
                let (mut found, open) = self.key_lines.found(text);
                if let Some(last) = found.last_mut() {
                    carried.open = open;
                    if open.is_some() {
                        last.end = whole.end.saturating_sub(line.start);
                    }
                }
                found
            } else {
                shape.found(text).collect()
            };
            spans.extend(found.into_iter().map(|found| {
                Span::new(
                    line.start.saturating_add(found.start)..line.start.saturating_add(found.end),
                    order,
                )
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
            range: whole.start..end,
            order: OVERLONG,
            joins: true,
        });
        true
    }

    /// Writes the `part` of `text` to `out`, with a marker in place of each
    /// span, and one for spans that overlap. What comes before the part is
    /// already answered for, by a marker written earlier.
    ///
    /// Answers how far past the part the last marker stands for.
    pub(crate) fn write(
        &self,
        text: &[u8],
        part: &Range<usize>,
        spans: Vec<Span>,
        out: &mut Vec<u8>,
        report: &mut Report,
    ) -> usize {
        let marked = Marked::new(spans, part.start, |order| self.shown(order));
        self.write_marks(text, part.end, &marked, out, report);
        marked.covered.saturating_sub(part.end)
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
                out.extend(self.written(mark.shown).as_bytes());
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
        report.add(self.names.get(order).map_or("", String::as_str));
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
    /// writes in it stands for, in order, where a rule took them. A marker
    /// that was there already is none of them.
    pub(crate) fn taken(&self, text: &[u8]) -> Vec<Range<usize>> {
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
        let (out, marks) =
            self.reading_marked(text, before, &mut Carried::reading(before), report)?;
        if let Some(places) = places {
            places.read(&marks, text.len(), |mark| self.written(mark.shown).len());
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
    ) -> Option<Vec<u8>> {
        self.reading_marked(text, before, carried, report)
            .map(|(out, _)| out)
    }

    /// As [`reading_on`](Self::reading_on), with where each marker it wrote
    /// stands in `text`.
    fn reading_marked(
        &self,
        text: &[u8],
        before: usize,
        carried: &mut Carried,
        report: &mut Report,
    ) -> Option<(Vec<u8>, Vec<Mark>)> {
        let mut spans = self.spans(text, text.len(), carried, &[]);
        if spans.iter().all(|span| span.order == MARKER) {
            return None;
        }
        // A whole line holds more than a name could say.
        let marked = if before == READINGS {
            spans = whole_lines(text, spans);
            Marked::new(spans, 0, |_| Shown::Plain)
        } else {
            Marked::new(spans, 0, |order| self.shown(order))
        };
        let mut out = Vec::with_capacity(text.len());
        self.write_marks(text, text.len(), &marked, &mut out, report);
        Some((out, marked.marks))
    }
}

/// The markers that spans are written as.
struct Marked {
    /// Where the text starts to be written: past what a span that began
    /// before the part covers, as a marker written earlier answers for it.
    from: usize,
    marks: Vec<Mark>,
    /// How far the last mark, or a span before the part, stands for.
    covered: usize,
}

impl Marked {
    /// The markers `spans` are written as, in a part that starts at `from`.
    /// Spans that overlap, or that join the one before, are one marker,
    /// shown as each span of it is by `shown`, the order of its rule.
    fn new(mut spans: Vec<Span>, from: usize, shown: impl Fn(usize) -> Shown) -> Self {
        spans.sort_by_key(|span| (span.range.start, span.order));
        let mut marked = Self {
            from,
            marks: Vec::new(),
            covered: from,
        };
        for Span {
            range,
            order,
            joins,
        } in spans
        {
            let taken = order != MARKER;
            let starts = range.start > marked.covered || (range.start == marked.covered && !joins);
            if marked.marks.is_empty() && starts {
                marked.from = marked.covered;
            }
            marked.covered = marked.covered.max(range.end);
            match marked.marks.last_mut() {
                Some(last) if !starts => {
                    last.range.end = marked.covered;
                    last.taken |= taken;
                    last.shown = last.shown.and(shown(order));
                }
                _ if starts => marked.marks.push(Mark {
                    range: range.start..marked.covered,
                    order,
                    taken,
                    shown: shown(order),
                }),
                _ => {}
            }
        }
        if marked.marks.is_empty() {
            marked.from = marked.covered;
        }
        marked
    }
}

/// How each of `known` is shown, where the known values are named, and the
/// named markers that shows them, each once: a value of a name that is shown
/// by the marker that names it, and one of none, or of a name that is not,
/// as the marker.
fn shown(known: &[&Secret<String>]) -> (Vec<String>, Vec<Shown>) {
    let mut walls: Vec<String> = Vec::new();
    let shown = known
        .iter()
        .map(|secret| match secret.name().filter(|name| is_shown(name)) {
            Some(name) => {
                let wall = redaction(Some(name));
                Shown::Named(
                    walls
                        .iter()
                        .position(|held| *held == wall)
                        .unwrap_or_else(|| {
                            walls.push(wall);
                            walls.len().saturating_sub(1)
                        }),
                )
            }
            None => Shown::Plain,
        })
        .collect();
    (walls, shown)
}

/// `markers`, in the order they start, those that share text made one.
fn apart(mut markers: Vec<Span>) -> Vec<Span> {
    markers.sort_by_key(|marker| marker.range.start);
    let mut apart: Vec<Span> = Vec::with_capacity(markers.len());
    for marker in markers {
        match apart.last_mut() {
            Some(last) if marker.range.start < last.range.end => {
                last.range.end = last.range.end.max(marker.range.end);
            }
            _ => apart.push(marker),
        }
    }
    apart
}

/// The lines of `text` in which one of `spans` starts, and the markers of the
/// others.
fn whole_lines(text: &[u8], mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_by_key(|span| span.range.start);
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

/// Where the body of a key begins whose lines end right above the line at
/// `at`, read back from it as far as `floor` and as [`RUN`] lines: at the
/// last word of the first of them. `body` is where that word is in a line
/// that can be of one. The nearest may be of any length, as a key's last line
/// is; the others are full. Nothing where none is, as a word on a line of its
/// own is no key.
fn run_start(
    text: &[u8],
    floor: usize,
    at: usize,
    body: impl Fn(Range<usize>) -> Option<Range<usize>>,
) -> Option<usize> {
    let mut at = at;
    let mut start = None;
    for taken in 0..RUN {
        let Some(line) = previous(text, floor, at) else {
            break;
        };
        let Some(word) = body(line.clone()) else {
            break;
        };
        let full = word.len() >= FULL;
        if taken > 0 && !full {
            break;
        }
        // The nearest line alone may be short, and a short one is no start.
        if full {
            start = Some(line.start.saturating_add(word.start));
        }
        at = line.start;
    }
    start
}

/// The line before the one that starts at `at`, where it starts at `floor`
/// or after it.
fn previous(text: &[u8], floor: usize, at: usize) -> Option<Range<usize>> {
    let (&last, rest) = text.get(floor..at)?.split_last()?;
    // A Windows break is one.
    let rest = match last {
        b'\n' => rest.strip_suffix(b"\r").unwrap_or(rest),
        _ => rest,
    };
    let start = scan::back(rest, |byte| !breaks(byte));
    Some(floor.saturating_add(start)..floor.saturating_add(rest.len()))
}

/// Whether `at` is in one of `lines`, which are in order and apart.
fn within(lines: &[Range<usize>], at: usize) -> bool {
    lines
        .get(lines.partition_point(|line| line.end <= at))
        .is_some_and(|line| line.contains(&at))
}

/// Whether one of `markers`, which are in order and apart, shares text with
/// `range`.
fn overlaps(markers: &[Span], range: &Range<usize>) -> bool {
    let next = markers.partition_point(|marker| marker.range.end <= range.start);
    markers
        .get(next)
        .is_some_and(|marker| marker.range.start < range.end)
}

/// Whether `marker` can be told from what is around it: one line, not blank,
/// and not ending the way it begins. `***` beside an asterisk could be found in
/// two places, and a second pass would read another text than the first wrote.
fn stands_alone(marker: &str) -> bool {
    let bytes = marker.as_bytes();
    !marker.trim().is_empty()
        && line_end(bytes).is_none()
        && !(1..bytes.len()).any(|at| bytes.get(at..).is_some_and(|end| bytes.starts_with(end)))
}

#[cfg(test)]
mod tests;
