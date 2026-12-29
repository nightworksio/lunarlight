//! The program's standard input and output, each read or written on a thread
//! of its own, and on Unix taken from the rest of the process.
//!
//! tokio reads standard input on a thread of its runtime's, and a runtime
//! waits for its threads as it ends: a program told to stop would wait for a
//! client that has nothing to say. A thread nobody waits for ends with the
//! program. The output is written on one as well, as a client that does not
//! read would hold the runtime's the same way.
//!
//! On Unix the thread that reads waits for the input beside a pipe of its
//! own, whose other end the [`Input`] holds, and reads only once the input
//! has something: so the input let go of ends the thread at once, and a later
//! call that serves on the same input is not robbed of its first bytes by a
//! read left waiting. tokio's `AsyncFd` would do the same without a thread,
//! but only behind a call it marks `unsafe`.

use std::io::{self, ErrorKind, Read, Write};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, ready};
use std::thread;

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::mpsc;

use crate::error::ServeError;

/// How many bytes are read at a time.
const CHUNK: usize = 8_192;

/// What is read on a thread of its own.
pub(crate) struct Input {
    parts: mpsc::Receiver<io::Result<Vec<u8>>>,
    part: Vec<u8>,
    /// How many bytes of the part were handed over.
    at: usize,
    /// What tells the thread that reads, as it is let go of, to read no more.
    _stops: Option<io::PipeWriter>,
}

impl Input {
    /// `from`, read as it is asked for and one part ahead. Unix reads the
    /// program's input with `watched`.
    #[cfg(any(not(unix), test))]
    fn of(from: impl Read + Send + 'static) -> io::Result<Self> {
        Self::stopped_by(from, None)
    }

    /// `from`, read as [`of`](Self::of) reads it, on a thread that ends as
    /// soon as the input is let go of, where the system can say when the
    /// input may be read.
    #[cfg(unix)]
    fn watched(from: std::fs::File) -> io::Result<Self> {
        let (stop, stops) = io::pipe()?;
        let watched = unix::Watched { from, stop };
        Self::stopped_by(watched, Some(stops))
    }

    /// `from`, read on a thread of its own, which `stops` tells to read no
    /// more as it is let go of.
    fn stopped_by(
        mut from: impl Read + Send + 'static,
        stops: Option<io::PipeWriter>,
    ) -> io::Result<Self> {
        let (send, parts) = mpsc::channel(1);
        thread::Builder::new()
            .name("mcp-input".to_owned())
            .spawn(move || {
                let mut chunk = vec![0; CHUNK];
                loop {
                    let part = match from.read(&mut chunk) {
                        Ok(0) => return,
                        Ok(read) => Ok(chunk.get(..read).unwrap_or_default().to_vec()),
                        Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                        Err(error) => Err(error),
                    };
                    let failed = part.is_err();
                    if send.blocking_send(part).is_err() || failed {
                        return;
                    }
                }
            })?;
        Ok(Self {
            parts,
            part: Vec::new(),
            at: 0,
            _stops: stops,
        })
    }
}

impl AsyncRead for Input {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        into: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.at >= self.part.len() {
            // None is a thread that ended, as the input did.
            let Some(part) = ready!(self.parts.poll_recv(context)) else {
                return Poll::Ready(Ok(()));
            };
            self.part = part?;
            self.at = 0;
        }
        let rest = self.part.get(self.at..).unwrap_or_default();
        let (taken, _) = rest.split_at(rest.len().min(into.remaining()));
        into.put_slice(taken);
        self.at = self.at.saturating_add(taken.len());
        Poll::Ready(Ok(()))
    }
}

/// What is written on a thread of its own, a part at a time.
pub(crate) struct Output {
    parts: mpsc::Sender<Vec<u8>>,
    /// How the part under way went, once it was written and flushed.
    went: mpsc::Receiver<io::Result<()>>,
    busy: bool,
}

impl Output {
    /// `to`, each part written whole and flushed before the next is taken.
    fn of(mut to: impl Write + Send + 'static) -> io::Result<Self> {
        let (parts, mut taken) = mpsc::channel::<Vec<u8>>(1);
        let (tell, went) = mpsc::channel(1);
        thread::Builder::new()
            .name("mcp-output".to_owned())
            .spawn(move || {
                while let Some(part) = taken.blocking_recv() {
                    let wrote = to.write_all(&part).and_then(|()| to.flush());
                    // Where nobody is left to be told, no part follows.
                    tell.blocking_send(wrote).ok();
                }
            })?;
        Ok(Self {
            parts,
            went,
            busy: false,
        })
    }

    /// Ready once no part is under way, with how the last one went.
    fn poll_idle(&mut self, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        if self.busy {
            let went = ready!(self.went.poll_recv(context));
            self.busy = false;
            return Poll::Ready(went.unwrap_or_else(|| Err(ErrorKind::BrokenPipe.into())));
        }
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Output {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        ready!(self.poll_idle(context))?;
        // Nothing is under way, so there is room unless the thread is gone.
        let sent = self.parts.try_send(bytes.to_vec());
        sent.map_err(|_| io::Error::from(ErrorKind::BrokenPipe))?;
        self.busy = true;
        Poll::Ready(Ok(bytes.len()))
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.poll_idle(context)
    }

    fn poll_shutdown(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.poll_flush(context)
    }
}

/// Whether a call has the program's streams.
static HELD: AtomicBool = AtomicBool::new(false);

/// The right to the program's streams, which one call has at a time, until
/// this is dropped. Two that read one input would each have some of its
/// lines, and the later would give back what the earlier put in place.
pub(crate) struct Sole;

impl Sole {
    /// The right, where no other call has it.
    fn claimed() -> Result<Self, ServeError> {
        if HELD.swap(true, Ordering::AcqRel) {
            return Err(ServeError::Taken);
        }
        Ok(Self)
    }
}

/// The next call may have it.
impl Drop for Sole {
    fn drop(&mut self) {
        HELD.store(false, Ordering::Release);
    }
}

/// The program's standard input and output, and what gives them back to the
/// process as it is dropped, and then lets another call have them. Where the
/// system is no Unix they are the process's own as they are: the standard
/// library has no safe call there that gives it others.
pub(crate) fn taken() -> Result<(Input, Output, impl Sized), ServeError> {
    let sole = Sole::claimed()?;
    #[cfg(unix)]
    let (input, output, back) = unix::Taken::take()?;
    #[cfg(unix)]
    let input = Input::watched(input).map_err(ServeError::Input)?;
    #[cfg(not(unix))]
    let (input, output, back) = (io::stdin(), io::stdout(), ());
    #[cfg(not(unix))]
    let input = Input::of(input).map_err(ServeError::Input)?;
    let output = Output::of(output).map_err(ServeError::Output)?;
    Ok((input, output, (back, sole)))
}

#[cfg(unix)]
mod unix {
    //! The process's descriptors 0 and 1 kept aside, others in their place.

    use std::fs::File;
    use std::io::{self, ErrorKind, PipeReader, Read, Write};
    use std::os::fd::{AsFd, OwnedFd};

    use rustix::event::{PollFd, PollFlags, poll};
    use rustix::io::{Errno, fcntl_dupfd_cloexec};
    use rustix::stdio::{dup2_stdin, dup2_stdout};

    use crate::error::ServeError;

    /// An input read only once it has something, and read as ended once the
    /// other end of `stop` was let go of.
    pub(crate) struct Watched {
        pub(crate) from: File,
        pub(crate) stop: PipeReader,
    }

    impl Read for Watched {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            loop {
                let mut watched = [
                    PollFd::new(&self.stop, PollFlags::IN),
                    PollFd::new(&self.from, PollFlags::IN),
                ];
                match poll(&mut watched, None) {
                    Err(Errno::INTR) => continue,
                    Err(error) => return Err(error.into()),
                    Ok(_) => {}
                }
                let [stop, from] = watched.map(|watched| watched.revents());
                // The stop is looked at first: what came with it is the next
                // call's to read.
                if !stop.is_empty() {
                    return Ok(0);
                }
                if !from.is_empty() {
                    return match self.from.read(into) {
                        Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                        read => read,
                    };
                }
            }
        }
    }

    /// The lowest descriptor a copy is given: past the three standard ones.
    const PAST: i32 = 3;

    /// The process's own standard input and output, given back as this is
    /// dropped.
    pub(crate) struct Taken {
        input: OwnedFd,
        output: OwnedFd,
    }

    /// A copy of `of` that no program this one starts is handed.
    fn copied(of: impl AsFd) -> io::Result<OwnedFd> {
        Ok(fcntl_dupfd_cloexec(of, PAST)?)
    }

    impl Taken {
        /// The two streams, to read and to write, with an input that has ended
        /// and standard error in their places.
        ///
        /// What the standard library has buffered of standard output is written
        /// after the change, so it goes where all else that is printed does.
        pub(super) fn take() -> Result<(File, File, Self), ServeError> {
            let input = copied(io::stdin()).map_err(ServeError::Input)?;
            let output = copied(io::stdout()).map_err(ServeError::Output)?;
            let read = copied(&input).map_err(ServeError::Input)?;
            let written = copied(&output).map_err(ServeError::Output)?;
            // From here on whatever fails gives back what was changed.
            let taken = Self { input, output };
            let nothing = File::open("/dev/null").map_err(ServeError::Input)?;
            dup2_stdin(&nothing).map_err(|error| ServeError::Input(error.into()))?;
            dup2_stdout(io::stderr()).map_err(|error| ServeError::Output(error.into()))?;
            io::stdout().flush().ok();
            Ok((read.into(), written.into(), taken))
        }
    }

    /// What was printed meanwhile and is still buffered is written before the
    /// output is given back, so none of it reaches the client.
    impl Drop for Taken {
        fn drop(&mut self) {
            io::stdout().flush().ok();
            dup2_stdout(&self.output).ok();
            dup2_stdin(&self.input).ok();
        }
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

    use super::*;

    /// What answers each read or write with the next of a list.
    struct Scripted<T>(Vec<io::Result<T>>);

    impl Read for Scripted<&'static [u8]> {
        fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Ok(0);
            }
            self.0
                .remove(0)
                .map(|mut part| Read::read(&mut part, into).unwrap())
        }
    }

    impl Write for Scripted<()> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.remove(0).map(|()| bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn the_streams_are_had_by_one_call_at_a_time() {
        let sole = Sole::claimed().unwrap();
        for _ in 0..2 {
            // One that is refused leaves them with the call that has them.
            let refused = Sole::claimed().err();
            assert_eq!(refused.map(|error| error.kind()), Some("taken"));
        }
        drop(sole);
        assert!(Sole::claimed().is_ok());
    }

    #[tokio::test]
    async fn an_input_is_read_to_its_end_and_past_an_interruption() {
        let parts: Vec<io::Result<&'static [u8]>> = vec![
            Ok(&b"abc"[..]),
            Err(ErrorKind::Interrupted.into()),
            Ok(&b"de"[..]),
        ];
        let mut input = Input::of(Scripted(parts)).unwrap();
        let mut two = [0; 2];
        input.read_exact(&mut two).await.unwrap();
        assert_eq!(&two, b"ab");
        let mut rest = Vec::new();
        input.read_to_end(&mut rest).await.unwrap();
        assert_eq!(rest, b"cde");
    }

    #[tokio::test]
    async fn an_input_that_fails_says_why() {
        let parts: Vec<io::Result<&'static [u8]>> = vec![
            Ok(&b"a"[..]),
            Err(ErrorKind::PermissionDenied.into()),
            Ok(&b"b"[..]),
        ];
        let mut input = Input::of(Scripted(parts)).unwrap();
        let refused = input.read_to_end(&mut Vec::new()).await.unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::PermissionDenied);
        // Nothing is read of it after that.
        let mut rest = Vec::new();
        input.read_to_end(&mut rest).await.unwrap();
        assert_eq!(rest, b"");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn an_input_let_go_of_leaves_what_comes_after_to_the_next() {
        let (read, mut write) = io::pipe().unwrap();
        let read = std::fs::File::from(std::os::fd::OwnedFd::from(read));
        let first_read = read.try_clone().unwrap();
        let mut first = Input::watched(first_read).unwrap();
        write.write_all(b"one\n").unwrap();
        let mut line = [0; 4];
        first.read_exact(&mut line).await.unwrap();
        assert_eq!(&line, b"one\n");
        // The first reader waits for more as it is let go of.
        drop(first);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let mut second = Input::watched(read).unwrap();
        write.write_all(b"two\n").unwrap();
        drop(write);
        let mut rest = Vec::new();
        second.read_to_end(&mut rest).await.unwrap();
        assert_eq!(rest, b"two\n", "the first reader took some of it");
    }

    #[cfg(unix)]
    #[test]
    fn a_watched_input_reads_what_it_has_and_ends_once_stopped() {
        let (from, mut write) = io::pipe().unwrap();
        let from = std::fs::File::from(std::os::fd::OwnedFd::from(from));
        let mut kept = from.try_clone().unwrap();
        let (stop, stops) = io::pipe().unwrap();
        let mut watched = unix::Watched { from, stop };
        write.write_all(b"ab").unwrap();
        let mut into = [0; 8];
        assert_eq!(watched.read(&mut into).unwrap(), 2);
        assert_eq!(into.get(..2), Some(&b"ab"[..]));
        write.write_all(b"cd").unwrap();
        drop(stops);
        assert_eq!(watched.read(&mut into).unwrap(), 0, "it read past the stop");
        let mut left = [0; 2];
        kept.read_exact(&mut left).unwrap();
        assert_eq!(&left, b"cd", "what came with the stop is left");
    }

    #[tokio::test]
    async fn an_output_is_flushed_once_its_part_was_written() {
        let (mut read, write) = io::pipe().unwrap();
        let mut output = Output::of(write).unwrap();
        output.write_all(b"ab").await.unwrap();
        output.write_all(b"cd").await.unwrap();
        output.flush().await.unwrap();
        let mut four = [0; 4];
        read.read_exact(&mut four).unwrap();
        assert_eq!(&four, b"abcd");
        drop(output);
        let mut rest = Vec::new();
        read.read_to_end(&mut rest).unwrap();
        assert!(rest.is_empty(), "the thread let go of it");
    }

    #[tokio::test]
    async fn an_output_that_fails_says_why_with_the_next_that_is_asked_of_it() {
        let script = vec![Ok(()), Err(ErrorKind::StorageFull.into())];
        let mut output = Output::of(Scripted(script)).unwrap();
        output.write_all(b"ab").await.unwrap();
        output.write_all(b"cd").await.unwrap();
        let refused = output.shutdown().await.unwrap_err();
        assert_eq!(refused.kind(), ErrorKind::StorageFull);
    }
}
