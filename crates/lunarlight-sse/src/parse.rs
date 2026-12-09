//! An event stream read a chunk at a time.

use std::borrow::Cow;
use std::fmt;
use std::mem;

use crate::Error;
use crate::reconnect::{MOST_RETRY, Reconnect};

/// The byte order mark, which a stream may open with and which is no part
/// of its first line.
const BOM: &[u8] = b"\xEF\xBB\xBF";

/// The name of an event whose stream named none.
const MESSAGE: &str = "message";

/// What a [`Parser`] holds at most, in bytes of the stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    line: usize,
    event: usize,
    held: usize,
}

impl Limits {
    /// Sixteen MiB, the default for a line and for an event.
    const SIXTEEN_MIB: usize = 16 * 1024 * 1024;

    /// At most `line` bytes in one line, its end not counted; `event` bytes
    /// of data in one event, its lines joined with `\n`; and `held` bytes
    /// held at once, which are the line being read and the data and name of
    /// the event being gathered.
    #[must_use]
    pub const fn new(line: usize, event: usize, held: usize) -> Self {
        Self { line, event, held }
    }

    /// The same limits, with at most `line` bytes in one line, its end not
    /// counted.
    #[must_use]
    pub const fn line(mut self, line: usize) -> Self {
        self.line = line;
        self
    }

    /// The same limits, with at most `event` bytes of data in one event,
    /// its lines joined with `\n`.
    #[must_use]
    pub const fn event(mut self, event: usize) -> Self {
        self.event = event;
        self
    }

    /// The same limits, holding at most `held` bytes at once: the line
    /// being read and the data and name of the event being gathered.
    #[must_use]
    pub const fn held(mut self, held: usize) -> Self {
        self.held = held;
        self
    }

    /// The most bytes a line may have.
    #[must_use]
    pub const fn most_line(self) -> usize {
        self.line
    }

    /// The most bytes an event's data may have.
    #[must_use]
    pub const fn most_event(self) -> usize {
        self.event
    }

    /// The most bytes held at once.
    #[must_use]
    pub const fn most_held(self) -> usize {
        self.held
    }
}

/// Sixteen MiB for a line and for an event, and thirty-two held at once: an
/// event of megabytes arrives, and a stream that never ends a line is
/// refused long before it fills the memory of a small host.
impl Default for Limits {
    fn default() -> Self {
        Self::new(
            Self::SIXTEEN_MIB,
            Self::SIXTEEN_MIB,
            Self::SIXTEEN_MIB.saturating_mul(2),
        )
    }
}

/// One event as the stream dispatched it.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Event {
    name: String,
    data: String,
    id: String,
}

impl Event {
    /// The event's name: what its last `event` field said, or `message`
    /// where none did or it said nothing.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The event's data: each of its `data` lines, joined with `\n`.
    #[must_use]
    pub fn data(&self) -> &str {
        &self.data
    }

    /// The last event id when it was dispatched, which an `id` field of
    /// this event or of any before it set; `None` where none did, or the
    /// last set it to nothing.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        Some(self.id.as_str()).filter(|id| !id.is_empty())
    }
}

/// The name and the id, and how long the data is, never what it says.
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Event")
            .field("name", &self.name)
            .field("id", &self.id)
            .field("data_bytes", &self.data.len())
            .finish()
    }
}

/// Reads the bytes of one connection's stream, in whatever chunks they
/// arrive, into events.
///
/// A chunk may end inside a line, inside a character, inside `\r\n` or
/// inside the byte order mark, so the start of a line is held until its end
/// arrives, and an event until a blank line ends it. A carriage return ends
/// its line at once; a line feed right after it, in this chunk or the next,
/// is the same line end and is passed over. A line is decoded as UTF-8 once
/// it is whole, a sequence that is not UTF-8 as U+FFFD, as the standard's
/// decoder does: no line end is inside a character, so this is the text the
/// whole stream decodes to.
///
/// When the stream ends, an event that no blank line completed is dropped,
/// as the standard says: [`finish`](Self::finish) hands back what the next
/// connection needs.
pub struct Parser {
    limits: Limits,
    /// The start of a line whose end has not arrived, or, while `opening`,
    /// the first bytes of the stream.
    pending: Vec<u8>,
    /// Whether the stream's first bytes may still be a byte order mark.
    opening: bool,
    /// Whether the last byte read was a carriage return, which a line feed
    /// right after it belongs to.
    after_return: bool,
    /// The data buffer: each `data` value, and `\n` after each.
    data: Vec<u8>,
    /// The event type buffer.
    name: Vec<u8>,
    /// The last event id buffer, which outlives the event that set it.
    id: Vec<u8>,
    reconnect: Reconnect,
    refused: Option<Error>,
}

impl Parser {
    /// A parser for a first connection.
    #[must_use]
    pub fn new(limits: Limits) -> Self {
        Self::resuming(limits, &Reconnect::new())
    }

    /// A parser for a connection that resumes from `reconnect`: an event
    /// with no `id` of its own carries the id the last connection
    /// dispatched, as a browser's `EventSource` gives it.
    #[must_use]
    pub fn resuming(limits: Limits, reconnect: &Reconnect) -> Self {
        Self {
            limits,
            pending: Vec::new(),
            opening: true,
            after_return: false,
            data: Vec::new(),
            name: Vec::new(),
            id: reconnect.id().as_bytes().to_vec(),
            reconnect: reconnect.clone(),
            refused: None,
        }
    }

    /// Reads `chunk`, the next bytes of the stream, and pushes each event it
    /// completes onto `events`, in order.
    ///
    /// # Errors
    ///
    /// Where the stream passes one of the [`Limits`]. The events the stream
    /// completed before that place are on `events`, and nothing after it is
    /// read: each later call answers the same error.
    pub fn feed(&mut self, chunk: &[u8], events: &mut Vec<Event>) -> Result<(), Error> {
        if let Some(refused) = self.refused {
            return Err(refused);
        }
        let read = self.read(chunk, events);
        if let Err(refused) = read {
            self.refused = Some(refused);
            self.pending = Vec::new();
            self.data = Vec::new();
            self.name = Vec::new();
        }
        read
    }

    /// What the next connection needs: the last event id dispatched and the
    /// wait asked for, as they are now.
    #[must_use]
    pub const fn reconnect(&self) -> &Reconnect {
        &self.reconnect
    }

    /// The stream has ended: an event that no blank line completed is
    /// dropped, and what the next connection needs is handed back.
    #[must_use]
    pub fn finish(self) -> Reconnect {
        self.reconnect
    }

    fn read(&mut self, chunk: &[u8], events: &mut Vec<Event>) -> Result<(), Error> {
        if !self.opening {
            return self.lines(chunk, events);
        }
        self.pending.extend_from_slice(chunk);
        if self.pending.len() < BOM.len() && BOM.starts_with(&self.pending) {
            return Ok(());
        }
        self.opening = false;
        let opened = mem::take(&mut self.pending);
        self.lines(opened.strip_prefix(BOM).unwrap_or(&opened), events)
    }

    fn lines(&mut self, chunk: &[u8], events: &mut Vec<Event>) -> Result<(), Error> {
        let mut rest = chunk;
        if self.after_return && !rest.is_empty() {
            self.after_return = false;
            rest = rest.strip_prefix(b"\n").unwrap_or(rest);
        }
        while let Some(end) = rest.iter().position(|byte| matches!(byte, b'\n' | b'\r')) {
            let (head, tail) = rest.split_at(end);
            let line: Cow<'_, [u8]> = if self.pending.is_empty() {
                Cow::Borrowed(head)
            } else {
                self.pending.extend_from_slice(head);
                Cow::Owned(mem::take(&mut self.pending))
            };
            self.within(line.len())?;
            self.line(&line, events)?;
            // The tail starts with the byte that ended the line.
            let after = tail.get(1..).unwrap_or_default();
            match (tail.first(), after) {
                (Some(b'\r'), []) => {
                    self.after_return = true;
                    rest = after;
                }
                (Some(b'\r'), after) => rest = after.strip_prefix(b"\n").unwrap_or(after),
                _ => rest = after,
            }
        }
        self.pending.extend_from_slice(rest);
        self.within(self.pending.len())
    }

    /// Whether a line of `length` bytes, whole or still arriving, is within
    /// the limits.
    ///
    /// A line grows a byte at a time however it is cut into chunks, so of
    /// two limits it passes, the one it passed first is named: the one with
    /// less room for it, and the line's own where they have the same. That
    /// way the refusal is the same for every split of the stream.
    fn within(&self, length: usize) -> Result<(), Error> {
        let gathered = self.data.len().saturating_add(self.name.len());
        let room = self.limits.held.saturating_sub(gathered);
        let too_long = length > self.limits.line;
        let too_much = length > room;
        match (too_long, too_much) {
            (true, true) if room < self.limits.line => Err(self.held_too_much()),
            (true, _) => Err(Error::LineTooLong {
                limit: self.limits.line,
            }),
            (false, true) => Err(self.held_too_much()),
            (false, false) => Ok(()),
        }
    }

    const fn held_too_much(&self) -> Error {
        Error::HeldTooMuch {
            limit: self.limits.held,
        }
    }

    /// One whole line, its end taken off.
    fn line(&mut self, line: &[u8], events: &mut Vec<Event>) -> Result<(), Error> {
        if line.is_empty() {
            self.dispatch(events);
            return Ok(());
        }
        if line.starts_with(b":") {
            return Ok(());
        }
        let (field, value) = match line.iter().position(|byte| *byte == b':') {
            Some(colon) => {
                let (field, value) = line.split_at(colon);
                let value = value.get(1..).unwrap_or_default();
                (field, value.strip_prefix(b" ").unwrap_or(value))
            }
            None => (line, &[][..]),
        };
        match field {
            b"event" => value.clone_into(&mut self.name),
            b"data" => {
                // The data joined so far, a `\n` between each value, and
                // this value after it.
                if self.data.len().saturating_add(value.len()) > self.limits.event {
                    return Err(Error::EventTooLarge {
                        limit: self.limits.event,
                    });
                }
                self.data.extend_from_slice(value);
                self.data.push(b'\n');
            }
            b"id" if !value.contains(&0) => value.clone_into(&mut self.id),
            b"retry" => {
                if let Some(milliseconds) = milliseconds(value) {
                    self.reconnect.asked(milliseconds);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// A blank line: the last event id is set, and an event dispatched
    /// where any data was gathered.
    fn dispatch(&mut self, events: &mut Vec<Event>) {
        let id = String::from_utf8_lossy(&self.id).into_owned();
        self.reconnect.dispatched(id.clone());
        let name = mem::take(&mut self.name);
        let mut data = mem::take(&mut self.data);
        if data.pop().is_none() {
            return;
        }
        let name = if name.is_empty() {
            MESSAGE.to_owned()
        } else {
            String::from_utf8_lossy(&name).into_owned()
        };
        events.push(Event {
            name,
            data: String::from_utf8_lossy(&data).into_owned(),
            id,
        });
    }
}

/// How much the parser holds, never what.
impl fmt::Debug for Parser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parser")
            .field("limits", &self.limits)
            .field("pending_bytes", &self.pending.len())
            .field("data_bytes", &self.data.len())
            .field("reconnect", &self.reconnect)
            .field("refused", &self.refused)
            .finish_non_exhaustive()
    }
}

/// A `retry` value as milliseconds: ASCII digits and nothing else, at least
/// one, and no more than [`MOST_RETRY`]. Anything else is ignored.
fn milliseconds(value: &[u8]) -> Option<u64> {
    if value.is_empty() {
        return None;
    }
    value
        .iter()
        .try_fold(0_u64, |sum, byte| {
            let digit = byte.is_ascii_digit().then(|| byte.saturating_sub(b'0'))?;
            sum.checked_mul(10)?.checked_add(u64::from(digit))
        })
        .filter(|milliseconds| *milliseconds <= MOST_RETRY)
}

#[cfg(test)]
mod tests;
