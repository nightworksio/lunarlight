//! A server served to one client: what is read, what runs, and the end.

use std::collections::VecDeque;
use std::fmt;
use std::future::{Future, pending};
use std::io::ErrorKind;
use std::pin::pin;
use std::sync::Arc;
use std::time::Duration;

use lunarlight_mcp::stdio::Lines;
use lunarlight_mcp::{Ask, Outcome, Server};
use lunarlight_stop_tokio::signalled;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite};
use tokio::time::{Instant, sleep_until};

use crate::caller::Caller;
use crate::error::ServeError;
use crate::note::{Note, Noting, logged};
use crate::streams;
use crate::talk::Talk;

/// How long what is under way is given to finish after either end, unless a
/// program says: five seconds, as a client that asked a program to end waits
/// a few before it ends it by force.
const GRACE: Duration = Duration::from_secs(5);

/// How many bytes are read at a time.
const CHUNK: usize = 8_192;

/// Why a server is served no more: the first of these that came.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Ended {
    /// The input ended: the client has nothing more to ask. It is this too
    /// where it was told to stop while it finished what was asked.
    Input,
    /// It was told to stop.
    Stopped,
    /// The client closed the output, so nobody reads an answer.
    Closed,
}

/// The end that has come, and when what is under way is dropped.
struct Ending {
    ended: Ended,
    /// When its grace is over: never, where that is past what a clock holds.
    cut: Option<Instant>,
}

impl Ending {
    /// The end that `came` before, where one did, and otherwise `ended`; cut
    /// once `grace` from here is over, or that of the one before, whichever is
    /// sooner.
    fn sooner(came: Option<Self>, ended: Ended, grace: Duration) -> Self {
        let cut = Instant::now().checked_add(grace);
        match came {
            Some(came) => Self {
                ended: came.ended,
                cut: came.cut.into_iter().chain(cut).min(),
            },
            None => Self { ended, cut },
        }
    }
}

/// A server to be served to one client.
///
/// ```
/// use lunarlight_mcp::{Ask, Content, Info, Limits, Outcome, Server, Tool, ToolResult};
/// use lunarlight_mcp_tokio::{Caller, Ended, Serve};
/// use tokio::io::{AsyncReadExt, AsyncWriteExt};
///
/// # #[tokio::main(flavor = "current_thread")]
/// # async fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let server = Server::new(Info::new("weather", "1.0.0"), Limits::new())
///     .tool(Tool::new("forecast", r#"{"type":"object"}"#))?;
/// let answer = |_: Ask, _: Caller| async {
///     Outcome::Tool(ToolResult::new(vec![Content::text("Rain.")]))
/// };
///
/// // The client's end of a pair in memory, and the server's.
/// let (mut client, served) = tokio::io::duplex(1024);
/// let (input, output) = tokio::io::split(served);
/// let serving = Serve::new(server).over(input, output, std::future::pending(), answer);
/// let asking = async {
///     client.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n").await?;
///     client.shutdown().await?;
///     let mut said = String::new();
///     client.read_to_string(&mut said).await?;
///     Ok::<_, std::io::Error>(said)
/// };
/// let (ended, said) = tokio::join!(serving, asking);
/// assert_eq!(ended?, Ended::Input);
/// assert_eq!(said?, "{\"jsonrpc\":\"2.0\",\"result\":{},\"id\":1}\n");
/// # Ok(())
/// # }
/// ```
pub struct Serve {
    server: Server,
    /// The grace after the input ended.
    end_grace: Duration,
    /// The grace after it was told to stop.
    stop_grace: Duration,
    noting: Noting,
}

/// How long each grace is. What it offers is the server's own to show.
impl fmt::Debug for Serve {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Serve")
            .field("end_grace", &self.end_grace)
            .field("stop_grace", &self.stop_grace)
            .finish_non_exhaustive()
    }
}

impl Serve {
    /// `server`, within the limits it has, with a grace of five seconds at
    /// either end and its notes on the program's standard error.
    #[must_use]
    pub fn new(server: Server) -> Self {
        Self {
            server,
            end_grace: GRACE,
            stop_grace: GRACE,
            noting: Arc::new(logged),
        }
    }

    /// The same, what is under way as the input ends given `grace` to finish
    /// and be written.
    ///
    /// The client asks no more and may still read, so this is as long as an
    /// answer is worth waiting for. A client that waits less ends the program
    /// by a signal, and [`stop_grace`](Self::stop_grace) is what is left then.
    #[must_use]
    pub const fn end_grace(mut self, grace: Duration) -> Self {
        self.end_grace = grace;
        self
    }

    /// The same, what is under way as it is told to stop given `grace` to
    /// finish and be written.
    ///
    /// Whoever stops a program ends it by force after a time of their own, so
    /// this is shorter than that. Told to stop after the input ended, it drops
    /// what is under way when the first of the two graces is over.
    #[must_use]
    pub const fn stop_grace(mut self, grace: Duration) -> Self {
        self.stop_grace = grace;
        self
    }

    /// The same, each [`Note`] handed to `note` in place of being written on
    /// standard error. It is called between two messages, and from the work of a
    /// request that hands one over, so it waits for nothing. One that panics
    /// loses its note, and the rest goes on.
    #[must_use]
    pub fn noting(mut self, note: impl Fn(&Note) + Send + Sync + 'static) -> Self {
        self.noting = Arc::new(note);
        self
    }

    /// Serves it on the program's standard input and output, which it takes
    /// from the whole process while it does: on Unix, what anything of the
    /// program prints, or a program it starts, goes to standard error, and
    /// whatever else reads standard input finds its end. It goes on until the
    /// input ends or the process is told to stop by `SIGTERM` or ctrl-c.
    ///
    /// Each question is answered by `answer`, as [`over`](Self::over) says.
    ///
    /// The streams are taken before a byte is read. What was printed before
    /// and is still in the standard library's buffer goes to standard error
    /// too, and never into the middle of a message. What a program read of
    /// its input before is gone, so it reads nothing before.
    ///
    /// Both are given back as this returns or is dropped. A message cut in the
    /// middle by the end of the grace stays cut, and a program that prints
    /// after it prints to a client that expects the protocol.
    ///
    /// On Unix the thread that reads the input ends as this returns, having
    /// read nothing more, so a later call serves on the input from where this
    /// one left it. Elsewhere a read of it may still be waiting on a thread of
    /// its own, which takes the next bytes there are. Neither keeps the
    /// runtime nor the program from ending.
    ///
    /// A program that was started before this and prints on the output it was
    /// given then still prints to the client, so start none that does.
    ///
    /// The signals stay listened for after this returns, and neither ends the
    /// process by itself, so a program that has served returns from its `main`.
    ///
    /// It is awaited on a runtime whose I/O and timer are on. On Windows the
    /// streams are read and written as they are, and printing is not kept from
    /// the client.
    ///
    /// # Errors
    ///
    /// [`ServeError::Taken`] where another call serves on them,
    /// [`ServeError::Signal`] where the signals cannot be listened for, and
    /// otherwise as [`over`](Self::over) says, a stream that cannot be taken
    /// among them.
    pub async fn stdio<F, A>(self, answer: F) -> Result<Ended, ServeError>
    where
        F: Fn(Ask, Caller) -> A + Send + Sync + 'static,
        A: Future<Output = Outcome> + Send + 'static,
    {
        let stop = signalled().map_err(ServeError::Signal)?;
        // The process has the streams back once what reads and writes them
        // here was let go of.
        let (input, output, _taken) = streams::taken()?;
        self.over(input, output, stop, answer).await
    }

    /// Serves it on `input` and `output` until the input ends or `stop` is
    /// done, and each time gives what is under way the grace of that end.
    ///
    /// Each question is handed to `answer`, with the [`Caller`] it is from, as
    /// a task of its own on the runtime this is awaited on, which has its
    /// timer on.
    ///
    /// Nothing outside the two is touched: neither the process's streams nor
    /// its signals.
    ///
    /// # Errors
    ///
    /// [`ServeError::Input`] where the input cannot be read, and
    /// [`ServeError::Output`] where the output cannot be written for another
    /// reason than that the client closed it. What is under way is dropped.
    pub async fn over<I, O, S, F, A>(
        self,
        input: I,
        output: O,
        stop: S,
        answer: F,
    ) -> Result<Ended, ServeError>
    where
        I: AsyncRead,
        O: AsyncWrite,
        S: Future<Output = ()>,
        F: Fn(Ask, Caller) -> A + Send + Sync + 'static,
        A: Future<Output = Outcome> + Send + 'static,
    {
        let (mut input, mut output, mut stop) = (pin!(input), pin!(output), pin!(stop));
        let mut lines = Lines::new(self.server.limits());
        let mut talk = Talk::new(self.server, self.noting);
        let answer = Arc::new(answer);
        let mut end: Option<Ending> = None;
        let mut stopped = false;
        // The lines that were read and wait for room, those of one chunk at
        // most: no more is read until they were taken.
        let mut read = VecDeque::new();
        let mut chunk = vec![0; CHUNK];
        loop {
            talk.take(&mut read, &answer);
            if let Some(end) = &end
                && read.is_empty()
                && talk.is_done()
            {
                return Ok(end.ended);
            }
            let room = talk.out.has_room();
            // Each branch may be dropped where it waits and lose nothing.
            tokio::select! {
                () = stop.as_mut(), if !stopped => {
                    stopped = true;
                    read.clear();
                    end = Some(Ending::sooner(end, Ended::Stopped, self.stop_grace));
                }
                ended = cut(end.as_ref()) => {
                    talk.cut();
                    return Ok(ended);
                }
                wrote = talk.out.write(&mut output), if !talk.out.is_empty() => match wrote {
                    Ok(()) => {}
                    Err(error) if gone(error.kind()) => {
                        return Ok(Ended::Closed);
                    }
                    Err(error) => return Err(ServeError::Output(error)),
                },
                got = input.read(&mut chunk), if end.is_none() && read.is_empty() => match got {
                    Ok(0) => {
                        read.extend(lines.finish());
                        end = Some(Ending::sooner(None, Ended::Input, self.end_grace));
                    }
                    Ok(got) => read.extend(lines.feed(chunk.get(..got).unwrap_or_default())),
                    Err(error) => return Err(ServeError::Input(error)),
                },
                Some(done) = talk.running.join_next_with_id(), if room => talk.done(done),
                Some(told) = talk.told.recv(), if room => talk.tell(&told),
                () = talk.offered.changed.notified(), if room => {}
            }
        }
    }
}

/// Whether an output that fails as `kind` is one its client closed. Some
/// clients give a program a socket for a pipe, which is reset, and not
/// broken, where the client left something in it unread.
const fn gone(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::BrokenPipe | ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted
    )
}

/// Why it ended, once the grace of `end` is over; never where it has not
/// ended.
async fn cut(end: Option<&Ending>) -> Ended {
    match end {
        Some(Ending {
            ended,
            cut: Some(at),
        }) => {
            sleep_until(*at).await;
            *ended
        }
        _ => pending().await,
    }
}

#[cfg(test)]
mod tests;
