//! An event written so that nothing in it can start a field of its own.

use std::fmt;
use std::time::Duration;

use crate::Error;
use crate::reconnect::milliseconds;

/// One event, or a comment, as a server writes it into the stream.
///
/// Every value is written on lines of its own, and a reader splits lines at
/// `\r\n`, `\r` and `\n` alike, so a line break inside a value is the one way
/// to start a field nobody wrote. Data and comments are split at each and
/// written as several lines, which a reader of data joins again with `\n`:
/// data that held `\r\n` or `\r` arrives with `\n` in their place. An id
/// and a name have no such form, so one holding a line break is refused,
/// and so is an id holding NUL, which a reader would ignore.
///
/// The fields are written in one order, comment, `retry`, `id`, `event`,
/// `data`, and the frame ends with a blank line, which dispatches it. A
/// frame with an id and no data sets the last event id and dispatches
/// nothing; a frame with only a comment is what a server says to show it is
/// still there.
#[derive(Clone, Default, PartialEq, Eq, Hash)]
pub struct Frame {
    comment: Option<String>,
    retry: Option<u64>,
    id: Option<String>,
    name: Option<String>,
    data: Option<String>,
}

impl Frame {
    /// A frame with nothing in it yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A frame carrying `data`, which a reader dispatches as a `message`.
    #[must_use]
    pub fn message(data: &str) -> Self {
        Self::new().data(data)
    }

    /// A frame of `text` as a comment alone, which every reader passes
    /// over: what keeps a quiet connection from looking dead.
    #[must_use]
    pub fn comment_only(text: &str) -> Self {
        Self::new().comment(text)
    }

    /// The same frame, carrying `data`. Data that is empty is still
    /// dispatched, as an event whose data is empty.
    #[must_use]
    pub fn data(self, data: &str) -> Self {
        Self {
            data: Some(data.to_owned()),
            ..self
        }
    }

    /// The same frame, with `text` as a comment before its fields.
    #[must_use]
    pub fn comment(self, text: &str) -> Self {
        Self {
            comment: Some(text.to_owned()),
            ..self
        }
    }

    /// The same frame, setting the last event id to `id`. An empty id sets
    /// it to nothing, so a reconnection sends none.
    ///
    /// # Errors
    ///
    /// [`Error::IdBreaksLine`] where `id` holds `\r` or `\n`, and
    /// [`Error::IdHoldsNull`] where it holds NUL.
    pub fn id(self, id: &str) -> Result<Self, Error> {
        if breaks_line(id) {
            return Err(Error::IdBreaksLine);
        }
        if id.contains('\0') {
            return Err(Error::IdHoldsNull);
        }
        Ok(Self {
            id: Some(id.to_owned()),
            ..self
        })
    }

    /// The same frame, naming its event `name`. An empty name is the
    /// default, `message`.
    ///
    /// # Errors
    ///
    /// [`Error::NameBreaksLine`] where `name` holds `\r` or `\n`.
    pub fn name(self, name: &str) -> Result<Self, Error> {
        if breaks_line(name) {
            return Err(Error::NameBreaksLine);
        }
        Ok(Self {
            name: Some(name.to_owned()),
            ..self
        })
    }

    /// The same frame, asking the client to wait `wait` before it
    /// reconnects, in whole milliseconds.
    ///
    /// # Errors
    ///
    /// [`Error::RetryTooLong`] where it is longer than [`crate::LONGEST_RETRY`]
    /// milliseconds, which a reader ignores.
    pub fn retry(self, wait: Duration) -> Result<Self, Error> {
        Ok(Self {
            retry: Some(milliseconds(wait)?),
            ..self
        })
    }

    /// The frame as the stream carries it, ending with the blank line that
    /// dispatches it.
    #[must_use]
    pub fn write(&self) -> String {
        let mut wire = String::new();
        if let Some(comment) = &self.comment {
            for line in pieces(comment) {
                wire.push(':');
                written(&mut wire, line);
            }
        }
        if let Some(retry) = self.retry {
            wire.push_str("retry:");
            written(&mut wire, &retry.to_string());
        }
        if let Some(id) = &self.id {
            wire.push_str("id:");
            written(&mut wire, id);
        }
        if let Some(name) = &self.name {
            wire.push_str("event:");
            written(&mut wire, name);
        }
        if let Some(data) = &self.data {
            for line in pieces(data) {
                wire.push_str("data:");
                written(&mut wire, line);
            }
        }
        wire.push('\n');
        wire
    }
}

/// The frame as the stream carries it, as [`Frame::write`] writes it.
impl fmt::Display for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.write())
    }
}

/// The name, the id and the retry, and how long the data and the comment
/// are, never what they say.
impl fmt::Debug for Frame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Frame")
            .field("name", &self.name)
            .field("id", &self.id)
            .field("retry", &self.retry)
            .field("data_bytes", &self.data.as_ref().map(String::len))
            .field("comment_bytes", &self.comment.as_ref().map(String::len))
            .finish()
    }
}

/// Whether `text` holds what a reader ends a line at.
fn breaks_line(text: &str) -> bool {
    text.contains(['\r', '\n'])
}

/// The lines of `text` as a reader will split them: at `\r\n`, `\r` and
/// `\n`, with an empty line before, between or after each break.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    text.split("\r\n").flat_map(|line| line.split(['\r', '\n']))
}

/// The rest of a field's line: the value after one space, which a reader
/// takes off, so a value that starts with a space keeps it. An empty value
/// is written with no space.
fn written(wire: &mut String, value: &str) {
    if !value.is_empty() {
        wire.push(' ');
        wire.push_str(value);
    }
    wire.push('\n');
}

#[cfg(test)]
mod tests;
