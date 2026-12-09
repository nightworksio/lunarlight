//! Text that arrives in pieces, redacted as if it had arrived whole.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use crate::report::Report;
use crate::rules::{Carried, OVERLONG, READINGS, Rules, Span, breaks, line_end, lines};

/// The longest line that is read whole, unless the caller says otherwise.
const LONGEST: usize = 64 * 1024;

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
/// **What it holds back.**
///
/// - With known values alone, and neither keys nor shapes: as many bytes as the
///   longest of them and the marker have together.
/// - With keys or shapes as well: the line that has not ended. A pattern has no
///   length, so no number of bytes would do, but none matches across a line
///   break. Where a known value itself spans lines, the lines within its
///   length of the end are held back too.
/// - A private key is the one thing that goes on past its line, and nothing of
///   it is held. Its marker is written when the line it begins on ends, and
///   each line after that is forgotten while it reads as a line of the key. So a
///   key whose end never comes takes its own lines and not the rest of the log.
/// - Lines that read as a key's body with no beginning above them, as many as
///   an end that has none runs back over: 128. One that is not ends them.
/// - What the redaction writes is read again, as often as a whole text is,
///   since removing one thing can uncover another. Where a private key can be
///   found, each of those readings holds the line of what it was handed that
///   has not ended: a key that only a later reading finds goes on into the
///   lines after it, as in a whole text, and what may be of it is held until
///   it is known. Of that line only what follows its last marker is held,
///   which is of one line of the text, read whole.
///
/// So a stream shows a line when the line is over, or the lines of a body
/// when they are, and what is held is never more than those, the longest line
/// for each reading, the piece being read and the length of a known value.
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
    /// Whether `held` starts within a line that is too long.
    overlong: bool,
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
    /// Each reading after the first, in turn.
    again: Vec<Again>,
}

/// A reading after the first, which reads what the reading before it wrote.
///
/// The whole text is read again from end to end, so a private key that only
/// a later reading finds goes on into the lines after it, as far as they
/// read as its lines. A stream does the same by reading again a line of
/// what was written only once the line has ended, and handing what it left
/// to the next one.
struct Again {
    /// The line of what the reading before wrote that has not ended.
    unended: Vec<u8>,
    /// What the lines read so far left to the next.
    carried: Carried,
}

impl Again {
    /// Whether it holds something that what is still to come is read with.
    fn holds(&self) -> bool {
        !self.unended.is_empty() || self.carried.keeps_key()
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
            overlong: false,
            unbroken: 0,
            broken: 0,
            carried: Carried::default(),
            hold: None,
            again: (1..=READINGS)
                .map(|before| Again {
                    unended: Vec::new(),
                    carried: Carried::reading(before),
                })
                .collect(),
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
        out.extend(self.read_again(Vec::new(), true));
        self.overlong = false;
        self.carried = Carried::default();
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
                let to = self.rules.held_back(&self.held, until, carried);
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
            if self.covered == 0 {
                self.rules.mark(OVERLONG, out, &mut self.report);
            }
        }
        self.overlong = true;
        self.covered = self.covered.max(line);
        if !ended {
            self.rules.passed(&self.held, &mut self.carried);
            let forgotten = line.saturating_sub(self.rules.kept());
            self.held.drain(..forgotten);
            self.hold = None;
            self.broken = self.broken.saturating_sub(forgotten);
            self.unbroken = self.unbroken.saturating_sub(forgotten);
            self.covered = self.covered.saturating_sub(forgotten);
        }
    }

    /// The lines up to `until` that are too long to be read.
    fn unread(&self, until: usize) -> Vec<Range<usize>> {
        if !self.rules.by_line() {
            return Vec::new();
        }
        lines(self.held.get(..until).unwrap_or_default())
            .filter(|line| line.len() > self.longest || (self.overlong && line.start == 0))
            .collect()
    }

    /// Answers for what is held up to `until`.
    fn release(&mut self, until: usize, out: &mut Vec<u8>) {
        let mut until = until;
        let unread = self.unread(until);
        let mut spans = self
            .rules
            .spans(&self.held, until, &mut self.carried, &unread);
        spans.extend(
            unread
                .into_iter()
                .filter(|line| !line.is_empty())
                .map(|line| Span::new(line, OVERLONG)),
        );
        if self.rules.by_line() {
            // A line is let go of whole, so what is next is another.
            self.overlong &= until == 0;
        } else if let Some(cut) = Rules::cut(&spans, until) {
            // A marker that is already there is let go of whole, or the rest
            // of it would be read as text.
            until = cut;
            let before = ..cut;
            spans.retain(|span| before.contains(&span.range.start));
        }
        let mut written = Vec::new();
        self.covered = self.rules.write(
            &self.held,
            &(self.covered..until),
            spans,
            &mut written,
            &mut self.report,
        );
        self.held.drain(..until);
        self.hold = None;
        self.broken = self.broken.saturating_sub(until);
        self.unbroken = self.unbroken.saturating_sub(until);
        out.extend(self.read_again(written, false));
    }

    /// What the first reading `written` comes to once it is read again as
    /// often as the whole text is, or as much of it as is known: all of it
    /// at the `end` of the text.
    ///
    /// Where no private key can go on past its line, nothing is carried from
    /// one line to the next when a text is read again, and what is written
    /// is read again at once. Where one can, each reading after the first
    /// reads only the lines of what it is handed that have ended, and holds
    /// the rest until they do. A later reading that reads nothing new, while
    /// none after it holds anything, leaves the rest as it is.
    ///
    /// What is held is the end of one unended line of what each reading
    /// wrote, after its last marker. Two lines of the text are joined in what
    /// is written only where a marker stands for the break between them, so
    /// what follows the last marker is of one line that was read whole. Each
    /// of the [`READINGS`] holds no more than the longest line, then.
    fn read_again(&mut self, written: Vec<u8>, end: bool) -> Vec<u8> {
        if !self.rules.follows_keys() {
            return self
                .rules
                .redacted(&written, 1, &mut self.report)
                .unwrap_or(written);
        }
        let deepest = self.again.iter().rposition(Again::holds);
        let marker = self.rules.marker().as_bytes();
        let mut text = written;
        for (index, again) in self.again.iter_mut().enumerate() {
            let mut given = std::mem::take(&mut again.unended);
            given.extend(text);
            let broken = given
                .iter()
                .rposition(|byte| breaks(*byte))
                .map_or(0, |last| last.saturating_add(1));
            // A marker is read as a wall, and nothing after it changes how
            // what is before it reads, so an unended line is held from its
            // last marker on.
            let walled = rfind(given.get(broken..).unwrap_or_default(), marker).map_or(0, |at| {
                broken.saturating_add(at).saturating_add(marker.len())
            });
            let ended = if end { given.len() } else { broken.max(walled) };
            again.unended = given.split_off(ended);
            let before = index.saturating_add(1);
            let read = self
                .rules
                .reading_on(&given, before, &mut again.carried, &mut self.report);
            if end {
                again.carried = Carried::reading(before);
            }
            let changed = read.is_some();
            text = read.unwrap_or(given);
            if !changed && deepest.is_none_or(|deepest| index >= deepest) {
                break;
            }
        }
        text
    }
}

/// Where the last `marker` in `text` starts, if one is there.
fn rfind(text: &[u8], marker: &[u8]) -> Option<usize> {
    if marker.is_empty() {
        return None;
    }
    text.windows(marker.len())
        .rposition(|window| window == marker)
}

#[cfg(test)]
mod tests;
