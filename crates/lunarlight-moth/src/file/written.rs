//! A file whose bytes are written as they are sent, so that none is held whole.

use std::fmt;
use std::future::Future;

use lunarlight_port::Boxed;

use super::{File, FileError};
use crate::answer::{Answer, Answered};
use crate::stream::BodyError;
use crate::stream::write::{AnswerStream, PieceWriter};

/// What writes the bytes of a file from one of them on.
type Write = Box<dyn FnOnce(u64, PieceWriter) -> Boxed<'static, Result<(), BodyError>> + Send>;

/// What a [`File`] holds that is written a piece at a time, which
/// [`File::written`] makes: how long it is, and what writes it.
pub struct Written {
    answer: AnswerStream,
    length: u64,
    write: Write,
}

/// Its length alone, as a [`File`] of bytes shows no byte.
impl fmt::Debug for File<Written> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("File")
            .field("bytes", &self.content.length)
            .field("media", &self.media)
            .finish_non_exhaustive()
    }
}

/// How many pieces wait for the client: one, while the next is read.
const WAITING: usize = 1;

impl File<Written> {
    /// The file of `length` bytes, said to be `application/octet-stream`, whose
    /// bytes `write` writes as they are sent.
    ///
    /// `write` is handed the first byte that was asked for, and a writer of as
    /// many as were, [`PieceWriter::left`]. It is not called where none is
    /// sent, as to a client that holds the version. What it writes is held to
    /// that length, and an answer it does not end whole breaks off, as an
    /// [`AnswerStream`] says: that is what a `write` does that finds the file
    /// is another by then.
    ///
    /// ```
    /// use lunarlight_moth::{AnswerStream, File, FileAsked, Written};
    ///
    /// async fn zeros(answer: AnswerStream, asked: FileAsked) -> File<Written> {
    ///     let file = File::written(answer, 1 << 20, |_, mut writer| async move {
    ///         while let Some(left @ 1..) = writer.left() {
    ///             writer.send(vec![0; usize::try_from(left).unwrap_or(4096).min(4096)]).await?;
    ///         }
    ///         writer.end()
    ///     });
    ///     file.asked(asked)
    /// }
    /// ```
    #[must_use]
    pub fn written<F, Fut>(answer: AnswerStream, length: u64, write: F) -> Self
    where
        F: FnOnce(u64, PieceWriter) -> Fut + Send + 'static,
        Fut: Future<Output = Result<(), BodyError>> + Send + 'static,
    {
        Self::holding(Written {
            answer,
            length,
            write: Box::new(move |first, writer| Box::pin(write(first, writer))),
        })
    }
}

/// Answered as a [`File`] of bytes is, but for one longer than the
/// application's [`Limits::writing`](crate::Limits::writing), or a part of it
/// that is, which is refused before its head is sent, as
/// [`FileError::TooLarge`]. A client reads such a file a part at a time.
impl Answer for File<Written> {
    fn answer(self) -> Answered {
        let length = self.content.length;
        let sends = !self.asked.is_head();
        let sent = self.sent(length, |content, part| {
            let (first, length) = part.map_or((0, length), |part| (part.first(), part.length()));
            if sends && length > content.answer.most() {
                return Err(FileError::TooLarge);
            }
            let write = content.write;
            let pieces = content
                .answer
                .sized(WAITING, length, move |writer| write(first, writer));
            Ok(pieces.response())
        });
        sent.answer()
    }
}

#[cfg(test)]
mod tests;
