//! A connection given up on once its client reads nothing more.
//!
//! A client that stops reading fills the window of its connection, and what
//! writes to it then waits. No time of a request's ends that wait: its body
//! was read long before, and the answer may be a stream that is meant to
//! last. So each write is timed here, beneath whatever speaks over the
//! connection.

use std::future::Future;
use std::io::{self, IoSlice};
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::time::{Sleep, sleep};

/// A connection whose writes each make progress in time, or fail.
pub(crate) struct Stalling<S> {
    stream: S,
    /// How long a write may make no progress.
    most: Duration,
    /// The time a write that is waiting has left, from when it first
    /// waited.
    waiting: Option<Pin<Box<Sleep>>>,
}

impl<S> Stalling<S> {
    /// `stream`, given up on once a write to it makes no progress for
    /// `most`.
    pub(crate) const fn new(stream: S, most: Duration) -> Self {
        Self {
            stream,
            most,
            waiting: None,
        }
    }

    /// What a write that answered `written` answers: the same, unless it
    /// waits and its time is up.
    ///
    /// Only a write that wrote starts the time again. A flush does not, as
    /// one of a socket is done at once however full its window is.
    fn timed(
        &mut self,
        context: &mut Context<'_>,
        written: Poll<io::Result<usize>>,
    ) -> Poll<io::Result<usize>> {
        if written.is_ready() {
            self.waiting = None;
            return written;
        }
        let most = self.most;
        let waiting = self.waiting.get_or_insert_with(|| Box::pin(sleep(most)));
        waiting.as_mut().poll(context).map(|()| {
            Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the client reads nothing of what it is sent",
            ))
        })
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Stalling<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_read(context, into)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Stalling<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let written = Pin::new(&mut this.stream).poll_write(context, bytes);
        this.timed(context, written)
    }

    fn poll_write_vectored(
        self: Pin<&mut Self>,
        context: &mut Context<'_>,
        parts: &[IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let written = Pin::new(&mut this.stream).poll_write_vectored(context, parts);
        this.timed(context, written)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_flush(context)
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.get_mut().stream).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _, duplex};
    use tokio::time::Instant;

    use super::*;

    /// How long the tests' writes may make no progress.
    const SECOND: Duration = Duration::from_secs(1);

    #[tokio::test(start_paused = true)]
    async fn a_write_the_client_reads_nothing_of_fails_once_its_time_is_up() {
        let (_client, server) = duplex(4);
        let mut server = Stalling::new(server, SECOND);
        server.write_all(b"full").await.unwrap();
        let began = Instant::now();
        let error = server.write_all(b"more").await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(
            error.to_string(),
            "the client reads nothing of what it is sent"
        );
        assert_eq!(began.elapsed(), SECOND);
    }

    #[tokio::test(start_paused = true)]
    async fn a_write_of_several_parts_is_timed_as_one_of_one() {
        let (mut client, server) = duplex(4);
        let mut server = Stalling::new(server, SECOND);
        let parts = [IoSlice::new(b"fu"), IoSlice::new(b"ll")];
        assert_eq!(server.write_vectored(&parts).await.unwrap(), 4);
        let began = Instant::now();
        let error = server.write_vectored(&parts).await.unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut);
        assert_eq!(began.elapsed(), SECOND);
        let mut read = [0; 4];
        client.read_exact(&mut read).await.unwrap();
        assert_eq!(&read, b"full");
    }

    #[tokio::test(start_paused = true)]
    async fn a_client_that_reads_a_little_at_a_time_is_written_to_the_end() {
        let (mut client, server) = duplex(1);
        let mut server = Stalling::new(server, SECOND);
        let began = Instant::now();
        let writing = async { server.write_all(b"slow").await };
        let reading = async {
            let mut read = Vec::new();
            for _ in 0..4 {
                tokio::time::sleep(Duration::from_millis(900)).await;
                read.push(client.read_u8().await.unwrap());
            }
            read
        };
        let (written, read) = tokio::join!(writing, reading);
        written.unwrap();
        assert_eq!(read, b"slow");
        assert_eq!(began.elapsed(), Duration::from_millis(3_600));
    }

    /// A stream that takes one buffer at a time, and notes what is asked of
    /// it.
    #[derive(Default)]
    struct Plain {
        written: Vec<u8>,
        flushed: bool,
        shut: bool,
    }

    impl AsyncWrite for Plain {
        fn poll_write(
            mut self: Pin<&mut Self>,
            _: &mut Context<'_>,
            bytes: &[u8],
        ) -> Poll<io::Result<usize>> {
            self.written.extend_from_slice(bytes);
            Poll::Ready(Ok(bytes.len()))
        }

        fn poll_flush(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            self.flushed = true;
            Poll::Ready(Ok(()))
        }

        fn poll_shutdown(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            self.shut = true;
            Poll::Ready(Ok(()))
        }
    }

    #[tokio::test]
    async fn everything_else_is_the_stream_s_own() {
        let mut plain = Stalling::new(Plain::default(), SECOND);
        assert!(!plain.is_write_vectored());
        assert!(Stalling::new(duplex(1).0, SECOND).is_write_vectored());
        plain.write_all(b"hello").await.unwrap();
        assert!(!plain.stream.flushed);
        plain.flush().await.unwrap();
        assert!(plain.stream.flushed);
        assert!(!plain.stream.shut);
        plain.shutdown().await.unwrap();
        assert!(plain.stream.shut);
        assert_eq!(plain.stream.written, b"hello");
    }
}
