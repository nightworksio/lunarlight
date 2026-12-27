//! What is to be written, a line at a time.

use std::collections::VecDeque;
use std::io;

use lunarlight_mcp::stdio;
use tokio::io::{AsyncWrite, AsyncWriteExt as _};

/// How many bytes may wait to be written before nothing more is taken: more
/// than most answers are long, and little beside what a client may ask for.
pub(crate) const ROOM: usize = 64 * 1024;

/// The lines waiting to be written, and how much of the first was.
#[derive(Default)]
pub(crate) struct Out {
    lines: VecDeque<String>,
    /// How many bytes of the first line were written.
    at: usize,
    /// How many bytes the lines are, together.
    held: usize,
    /// Whether what was written has not been flushed yet.
    unflushed: bool,
}

impl Out {
    /// Whether one more message is taken: a message may be longer than what is
    /// left, so what waits is less than this and one message.
    pub(crate) const fn has_room(&self) -> bool {
        self.held < ROOM
    }

    /// Whether everything was written.
    pub(crate) fn is_empty(&self) -> bool {
        self.lines.is_empty() && !self.unflushed
    }

    /// Writes `message` after those before it. A session writes each on one
    /// line, so none is refused as holding a line end.
    pub(crate) fn push(&mut self, message: &str) {
        if let Ok(line) = stdio::line(message) {
            self.held = self.held.saturating_add(line.len());
            self.lines.push_back(line);
        }
    }

    /// Writes `message` after those before it, where there is one.
    pub(crate) fn extend(&mut self, message: Option<String>) {
        if let Some(message) = message {
            self.push(&message);
        }
    }

    /// Writes some of what waits to `output`, or flushes it where nothing
    /// does.
    ///
    /// Dropped where it waits, it has written nothing it does not know of, so
    /// it is called again as though it had not been.
    pub(crate) async fn write(&mut self, output: &mut (impl AsyncWrite + Unpin)) -> io::Result<()> {
        let Some(line) = self.lines.front() else {
            output.flush().await?;
            self.unflushed = false;
            return Ok(());
        };
        let rest = line.as_bytes().get(self.at..).unwrap_or_default();
        let wrote = output.write(rest).await?;
        if wrote == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        self.unflushed = true;
        self.at = self.at.saturating_add(wrote);
        if self.at >= line.len() {
            self.held = self.held.saturating_sub(line.len());
            self.at = 0;
            self.lines.pop_front();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn lines_are_written_whole_and_in_order_however_little_is_taken() {
        let mut out = Out::default();
        assert!(out.is_empty());
        out.push("{\"a\":1}");
        out.push("{}");
        assert!(!out.is_empty());
        // A writer that takes three bytes at a time, and then waits.
        let (mut output, mut client) = tokio::io::duplex(3);
        let written = async {
            while !out.is_empty() {
                out.write(&mut output).await.unwrap();
            }
            drop(output);
        };
        let read = async {
            let mut read = String::new();
            tokio::io::AsyncReadExt::read_to_string(&mut client, &mut read)
                .await
                .unwrap();
            read
        };
        let ((), read) = tokio::join!(written, read);
        assert_eq!(read, "{\"a\":1}\n{}\n");
        assert_eq!(out.held, 0);
    }

    #[tokio::test]
    async fn there_is_room_until_the_bytes_that_wait_are_as_many_as_it_says() {
        let mut out = Out::default();
        out.push(&"a".repeat(ROOM - 2));
        assert_eq!(out.held, ROOM - 1);
        assert!(out.has_room());
        out.push("");
        assert!(!out.has_room());
        let mut output = Vec::new();
        out.write(&mut output).await.unwrap();
        assert!(out.has_room());
        out.write(&mut output).await.unwrap();
        assert!(!out.is_empty(), "what was written is to be flushed");
        out.write(&mut output).await.unwrap();
        assert!(out.is_empty());
        assert_eq!(output.len(), ROOM);
    }

    #[tokio::test]
    async fn a_writer_that_takes_nothing_is_an_error_and_not_a_loop() {
        let mut out = Out::default();
        out.push("{}");
        let mut none = [0_u8; 0];
        let mut full = io::Cursor::new(&mut none[..]);
        let refused = out.write(&mut full).await.unwrap_err();
        assert_eq!(refused.kind(), io::ErrorKind::WriteZero);
    }
}
