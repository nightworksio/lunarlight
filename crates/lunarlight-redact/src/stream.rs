//! Text that arrives in pieces, redacted as if it had arrived whole.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use crate::report::Report;
use crate::rules::{Carried, Looked, OVERLONG, READINGS, Rules, Span, breaks, line_end, lines};
use crate::scan;
use crate::taken::{Mark, Places};

/// The longest line that is read whole, unless the caller says otherwise.
pub(crate) const LONGEST: usize = 64 * 1024;

/// Redacts text that arrives in pieces.
///
/// A redactor matches text, so a secret cut in two by a read's buffer matches
/// in neither half and both halves are shown. A stream holds back what a later
/// piece could still change.
///
/// **What it promises.** However the input is cut into pieces, what
/// [`push`](Self::push) and [`finish`](Self::finish) answer, put together, is
/// what [`Redactor::text`](crate::Redactor::text) answers for the whole of it,
/// byte for byte, as long as no line is longer than the longest it reads
/// whole. A line that is longer comes out as one marker, however it was cut,
/// and so do the lines of a private key that begins in it.
///
/// One thing is answered otherwise, and it takes a known value that spans
/// lines. What still has something in it after it was read eight times goes
/// with the whole of its line, and the marker of such a value makes one line
/// of the two it lies between. A stream may have shown what is before the
/// marker by the time it reads what is after it, so it takes out the side
/// that still has something in it, and leaves the other: how much goes
/// beside such a marker hangs on where the input was cut, and never whether
/// what the rules match does.
///
/// **What it holds back.**
///
/// - With known values alone, and neither keys nor shapes: as many bytes as the
///   longest of them escaped, six for each of its own, the longest escape and
///   the marker have together. It lets go between two escapes, so that what
///   is after reads alone as it does in the whole.
/// - With keys or shapes as well: the line that has not ended. A pattern has no
///   length, so no number of bytes would do, but none matches across a line
///   break. Where a known value itself spans lines, the lines within its
///   length of the end are held back too.
/// - A private key is the one thing that goes on past its line, and nothing of
///   it is held. Its marker is written when the line it begins on ends, and
///   each line after that is forgotten while it reads as a line of the key. So a
///   key whose end never comes takes its own lines and not the rest of the log.
/// - Lines that each end as a line of a key's body does, as many as an end
///   with no beginning above it runs back over: 128. One that does not ends
///   them, and so does one whose word has more before it: the end of a word
///   begins a body once what is before it is removed, and nothing above it is
///   of that body then. No more than 64 KiB of them are held: of a line of
///   a body above that, the word is let go of as the marker, since an end
///   may still run back over it. The marker stands for what the readings
///   leave of it, as a later one may find a key that begins in it.
/// - The lines an end that is itself held may run back over, 128 more at most.
///   Where still more wait, each for the end on the next line, the first are
///   answered as they stand, but for what the ends that are held take of them
///   in the first reading.
/// - A marker that names a known value, while another value may still start
///   within what it stands for: one of another name makes it the plain marker.
///   Nothing it stands for is held, however long values go on overlapping, nor
///   is anything before it, however many of them make one line.
/// - What the redaction writes is read again, as often as a whole text is,
///   since removing one thing can uncover another. Each of those readings
///   keeps what its last line left to the next, so a private key that only a
///   later reading finds goes on into the lines after it, as in a whole text,
///   and no line after it is shown before that reading has read it. No text
///   is held for it.
///
/// So a stream shows a line when the line is over, or the lines of a body
/// when they are, and what is held is never more than those, the longest line,
/// the piece being read and the length of a known value.
///
/// **Why an overlong line is removed.** It can be neither read whole nor held
/// for ever. Letting it go unread ships whatever is in it, and removing it
/// loses the detail. Losing the detail is the survivable one.
pub struct Stream {
    rules: Arc<Rules>,
    longest: usize,
    report: Report,
    /// What has arrived and is not yet answered for.
    held: Vec<u8>,
    /// How much of the front of `held` a marker already written stands for.
    covered: usize,
    /// The marker of what is `covered`, where it is not written yet: its name
    /// hangs on what else starts within it.
    open: Option<Mark>,
    /// Whether `held` starts within a line that is too long.
    overlong: bool,
    /// Whether the front of that line is forgotten, so that `held` may start
    /// within a word of it.
    cut: bool,
    /// How much of the front of `held` is known to be one line, so that a line in
    /// many pieces is not read again for each of them.
    unbroken: usize,
    /// Where the last line held begins: just past its break, or at nothing
    /// when `held` has none. Kept as pieces come, so that a long last line is
    /// not looked through again for each piece of it.
    broken: usize,
    /// What the line before `held` left to it.
    carried: Carried,
    /// Where the last letting go was held back to, and from where, so that
    /// the lines of a body are read back once for each line and not for each
    /// piece.
    hold: Option<(usize, usize)>,
    /// The words of the lines of a body that are let go of while an end may
    /// still run back over them, as too many bytes of them would be held:
    /// the marker is written in their place.
    stand_in: Vec<Range<usize>>,
    /// What the last line each reading after the first read left to the
    /// next, in turn.
    again: Vec<Carried>,
    /// What has been looked for in what is held, so that each piece is
    /// looked through once and not again for each line let go of after it.
    looked: Looked,
    /// The lines held that are too long to be read, as far as they are
    /// known.
    long: Long,
}

/// The lines held that have ended and are too long to be read, and where the
/// first line begins that is not looked through for its length yet: each is
/// looked through for it once, and not again for each line let go of.
#[derive(Debug, Default)]
struct Long {
    lines: Vec<Range<usize>>,
    from: usize,
}

impl Long {
    /// Forgets the first `length` bytes held, as they are let go of. What is
    /// left of a line they cut is a line too long while it is longer than
    /// `longest`.
    fn forget(&mut self, length: usize, longest: usize) {
        self.lines
            .retain(|line| line.end.saturating_sub(length.max(line.start)) > longest);
        for line in &mut self.lines {
            *line = line.start.saturating_sub(length)..line.end.saturating_sub(length);
        }
        self.from = self.from.saturating_sub(length);
    }
}

/// How much it holds and not what: it is text nothing has redacted yet.
impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("rules", &self.rules)
            .field("held", &self.held.len())
            .finish_non_exhaustive()
    }
}

impl Stream {
    pub(crate) fn new(rules: Arc<Rules>) -> Self {
        Self {
            rules,
            longest: LONGEST,
            report: Report::default(),
            held: Vec::new(),
            covered: 0,
            open: None,
            overlong: false,
            cut: false,
            unbroken: 0,
            broken: 0,
            carried: Carried::default(),
            hold: None,
            stand_in: Vec::new(),
            again: afresh(),
            looked: Looked::default(),
            long: Long::default(),
        }
    }

    /// The same stream, reading lines of up to `longest` bytes whole. 64 KiB
    /// unless this is called.
    #[must_use]
    pub fn longest_line(mut self, longest: usize) -> Self {
        self.longest = longest;
        self
    }

    /// Takes the next piece, and answers the redacted text that no later piece
    /// can change.
    ///
    /// Bytes and not text, because a read ends where its buffer does, in the
    /// middle of a character as readily as of a secret.
    #[must_use]
    pub fn push(&mut self, piece: &[u8]) -> Vec<u8> {
        if let Some(last) = piece.iter().rposition(|byte| breaks(*byte)) {
            self.broken = self.held.len().saturating_add(last).saturating_add(1);
        }
        self.held.extend(piece);
        let mut out = Vec::new();
        if self.rules.by_line() {
            let ended = line_end(self.held.get(self.unbroken..).unwrap_or_default());
            self.unbroken = ended.map_or(self.held.len(), |end| self.unbroken.saturating_add(end));
            self.cover(ended.is_some(), &mut out);
        }
        let until = self.held_back(self.rules.settled(&self.held, self.unbroken, self.broken));
        if until > 0 {
            self.release(until, &mut out);
        }
        out
    }

    /// Answers the rest, redacted as it stands: no more text is coming.
    #[must_use]
    pub fn finish(&mut self) -> Vec<u8> {
        let mut out = Vec::new();
        self.release(self.held.len(), &mut out);
        self.overlong = false;
        self.carried = Carried::default();
        self.again = afresh();
        out
    }

    /// Which rules have fired in what was answered so far.
    #[must_use]
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// Where to let go instead of at `until`: before the lines of a body.
    fn held_back(&mut self, until: usize) -> usize {
        match self.hold {
            Some((from, to)) if from == until => to,
            _ => {
                // A line too long to read is not read for a key either.
                let carried = (!self.overlong).then_some(&self.carried);
                self.stand_in.clear();
                let to = self.rules.held_back(
                    &self.held,
                    until,
                    carried,
                    &mut self.looked,
                    &mut self.stand_in,
                );
                self.hold = Some((until, to));
                to
            }
        }
    }

    /// Stands a marker for the first line held, where it is too long, and
    /// forgets what it can of it unless it has `ended`.
    ///
    /// Not all of it: the last bytes may begin a known value of several lines,
    /// or a private key, and the rest of that is still to come.
    fn cover(&mut self, ended: bool, out: &mut Vec<u8>) {
        let line = self.unbroken;
        if !self.overlong {
            if line <= self.longest {
                return;
            }
            let mut marker = Vec::new();
            match self.open.take() {
                Some(open) => self.rules.close(open, &mut marker, &mut self.report),
                None if self.covered == 0 => {
                    self.rules.mark(OVERLONG, &mut marker, &mut self.report);
                }
                None => {}
            }
            // The readings after the first read it too: a value that goes on
            // goes on past it.
            if !marker.is_empty() {
                let marker = self.read_again(marker, None);
                out.extend(marker);
            }
        }
        self.overlong = true;
        self.covered = self.covered.max(line);
        if !ended {
            self.rules.passed(&self.held, self.cut, &mut self.carried);
            let forgotten = line.saturating_sub(self.rules.kept());
            self.cut |= forgotten > 0;
            self.held.drain(..forgotten);
            self.looked.forget(forgotten);
            self.long.forget(forgotten, self.longest);
            self.hold = None;
            self.broken = self.broken.saturating_sub(forgotten);
            self.unbroken = self.unbroken.saturating_sub(forgotten);
            self.covered = self.covered.saturating_sub(forgotten);
        }
    }

    /// The lines that are held and too long to be read: the first where it
    /// is, each that has ended and is longer than the longest, and the last
    /// where it is so far. Those that have ended are looked through for it
    /// once.
    fn unread(&mut self) -> Vec<Range<usize>> {
        if !self.rules.by_line() {
            return Vec::new();
        }
        let length = self.held.len();
        let from = self.long.from.min(length);
        scan::looked(length.saturating_sub(from));
        let mut last = from..length;
        for line in lines(self.held.get(from..).unwrap_or_default()) {
            let line = from.saturating_add(line.start)..from.saturating_add(line.end);
            if line.end < length {
                if line.len() > self.longest {
                    self.long.lines.push(line.clone());
                }
                self.long.from = line.end.saturating_add(1);
            } else {
                last = line;
            }
        }
        let first = self
            .overlong
            .then(|| 0..line_end(&self.held).unwrap_or(length));
        let mut unread: Vec<Range<usize>> = first
            .into_iter()
            .chain(self.long.lines.iter().cloned())
            .chain((last.len() > self.longest).then_some(last))
            .collect();
        // The first line may be one of the others.
        unread.dedup();
        unread
    }

    /// Answers for what is held up to `until`.
    ///
    /// Every line that is too long has a byte, as no line is too long before
    /// it has one more than the longest, and what is kept of one is never
    /// nothing.
    fn release(&mut self, until: usize, out: &mut Vec<u8>) {
        let mut until = until;
        let unread = self.unread();
        self.carried.covered = self.covered;
        let mut spans = self.rules.spans(
            &self.held,
            until,
            &mut self.carried,
            &unread,
            self.cut,
            &mut self.looked,
        );
        let before = ..until;
        spans.extend(
            unread
                .into_iter()
                .filter(|line| before.contains(&line.start))
                .map(|line| Span::new(line, OVERLONG)),
        );
        let stand_in = std::mem::take(&mut self.stand_in);
        if self.rules.by_line() {
            // A line is let go of whole, so what is next is another.
            self.overlong &= until == 0;
            self.cut &= until == 0;
        } else if let Some(cut) = Rules::cut(&spans, until) {
            // A marker that is already there is let go of whole, or the rest
            // of it would be read as text.
            until = cut;
            let before = ..cut;
            spans.retain(|span| before.contains(&span.range.start));
        }
        // A word that stands in for itself is written as the marker once
        // every reading has read it: a later reading may find a key that
        // begins in it once what is before it is removed, which goes on into
        // the lines after it, or take the word into a marker of its own. So
        // the readings read the text as it is, and of what they leave of the
        // word, the marker is written.
        let part = self.covered..until;
        let places = (!stand_in.is_empty()).then(|| {
            (
                self.rules
                    .places(&self.held, &part, spans.clone(), self.open.clone()),
                stand_in,
            )
        });
        let mut written = Vec::new();
        self.covered = self.rules.write(
            &self.held,
            &part,
            spans,
            &mut self.open,
            &mut written,
            &mut self.report,
        );
        self.held.drain(..until);
        self.looked.forget(until);
        self.long.forget(until, self.longest);
        self.hold = None;
        self.broken = self.broken.saturating_sub(until);
        self.unbroken = self.unbroken.saturating_sub(until);
        out.extend(self.read_before(written, places));
    }

    /// What `written` comes to once it is read again, with the marker that is
    /// open after it, where one is.
    ///
    /// Whichever way that marker is shown in the end, it is a wall: what is
    /// before it reads the same whatever comes after it, so nothing has to
    /// wait for it, but it reads otherwise than what a line ends with. So it
    /// is read with a marker behind it, and that marker is left off again. A
    /// line that went whole took the marker with it, and leaves none.
    ///
    /// Where words stand in for themselves, `stood` holds where each part of
    /// `written` came from, and those words, of which what the readings
    /// leave is written as the marker.
    fn read_before(
        &mut self,
        mut written: Vec<u8>,
        mut stood: Option<(Places, Vec<Range<usize>>)>,
    ) -> Vec<u8> {
        let wall = self.open.as_ref().map_or_else(Vec::new, |open| {
            self.rules.written(open).as_bytes().to_vec()
        });
        written.extend(&wall);
        let mut read = self.read_again(written, stood.as_mut().map(|(places, _)| places));
        if read.ends_with(&wall) {
            read.truncate(read.len().saturating_sub(wall.len()));
        }
        if let Some((places, words)) = stood {
            self.stood_in(&read, &places, &words)
        } else {
            read
        }
    }

    /// `read` with the marker in place of what is left in it of `words`,
    /// each a range of the text as it was held, in order, which `places`
    /// says where each part of `read` came from in.
    fn stood_in(&mut self, read: &[u8], places: &Places, words: &[Range<usize>]) -> Vec<u8> {
        let mut out = Vec::with_capacity(read.len());
        // How far `read` is written.
        let mut written = 0;
        for (now, given) in places.kept() {
            let first = words.partition_point(|word| word.end <= given.start);
            for word in words.iter().skip(first) {
                if word.start >= given.end {
                    break;
                }
                // Where the word and the run meet, in what is read.
                let start = word.start.max(given.start).saturating_sub(given.start);
                let end = word.end.min(given.end).saturating_sub(given.start);
                out.extend(
                    read.get(written..now.start.saturating_add(start))
                        .unwrap_or_default(),
                );
                self.rules.mark(OVERLONG, &mut out, &mut self.report);
                written = now.start.saturating_add(end);
            }
        }
        out.extend(read.get(written..).unwrap_or_default());
        out
    }

    /// What the first reading `written` comes to once it is read again as
    /// often as the whole text is.
    ///
    /// Each reading after the first goes on from what the last line it read
    /// left, as reading the whole text does: a private key or a value that is
    /// open. A reading that is handed nothing new, as the one before it
    /// changed nothing, and that goes on from what that one went on from,
    /// would read and leave the same, and is not made.
    ///
    /// Nothing written is held for it. Where lines are read, what is let go
    /// of ends where a line of the text does, and what a reading writes of it
    /// ends with a break or a marker, as a break that a reading removes leaves
    /// a marker or joins one. So the next reading reads its lines whole, and a
    /// marker is a wall that nothing after it changes how what is before it
    /// reads. Where known values alone are looked for, nothing is read by its
    /// line.
    ///
    /// Where `places` are kept, each reading moves them on.
    fn read_again(&mut self, written: Vec<u8>, mut places: Option<&mut Places>) -> Vec<u8> {
        // What the first reading wrote is new to the second.
        let mut new = true;
        let mut text = written;
        let mut before = Carried::default();
        let mut after = Carried::default();
        for (index, carried) in self.again.iter_mut().enumerate() {
            if !new && *carried == before {
                carried.clone_from(&after);
                continue;
            }
            before.clone_from(carried);
            let read = self.rules.reading_on(
                &text,
                index.saturating_add(1),
                carried,
                &mut self.report,
                places.as_deref_mut(),
            );
            new = read.is_some();
            text = read.unwrap_or(text);
            after.clone_from(carried);
        }
        text
    }
}

/// What each reading after the first starts a text with.
fn afresh() -> Vec<Carried> {
    vec![Carried::default(); READINGS]
}

#[cfg(test)]
mod tests;
