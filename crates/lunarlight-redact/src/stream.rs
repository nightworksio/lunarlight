//! Text that arrives in pieces, redacted as if it had arrived whole.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use crate::report::Report;
use crate::rules::{Carried, OVERLONG, Rules, Span, breaks, line_end, lines};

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
        out.extend(
            self.rules
                .redacted(&written, 1, &mut self.report)
                .unwrap_or(written),
        );
    }
}

#[cfg(test)]
mod tests;
