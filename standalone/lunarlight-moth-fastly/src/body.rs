//! How much of a request's body is read before the application is handed
//! the request, one its handler reads piece by piece, and one it writes so.

use std::io::{self, ErrorKind, Read, Write};
use std::task::{Context, Poll};

use lunarlight_clock::SystemClock;
use lunarlight_moth::handover::HostBody;
use lunarlight_moth::{BodySource, Pieces, PolledTimer, Taken, Unread, run};

use crate::received::Waiting;

/// The most of a body read at once, onto the stack, before it is kept.
const MOST_PART: usize = 8192;

/// A request's body as Compute holds it, not read yet.
pub(crate) struct Given(pub(crate) Waiting);

impl HostBody for Given {
    type Pieces = Asked;

    fn whole(mut self, taken: Taken) -> impl Future<Output = Result<Vec<u8>, Unread>> + Send {
        // A read waits in the host, so the body is read here, and what is
        // handed back is ready when it is first polled.
        std::future::ready(read(self.0.as_mut(), taken).map_err(|fault| unread(&fault)))
    }

    fn pieces(self) -> Asked {
        Asked(self.0)
    }
}

/// Why a body whose read failed with `fault` was not read: late where Compute
/// says its time was up, and broken however else it failed.
fn unread(fault: &io::Error) -> Unread {
    if fault.kind() == ErrorKind::TimedOut {
        Unread::Late
    } else {
        Unread::Broken
    }
}

/// The body read from `body` into `taken`, as far as the application reads
/// one: all of it where the application has no limit, none where its
/// `Content-Length` announces more than the limit, and otherwise at most one
/// byte past the limit.
///
/// The application refuses a body longer than its limit, or one announced
/// so, as `413` before it routes the request, so a byte past the limit is
/// all it needs to see of a body that is too long, and a body announced so
/// need not be read at all. The announcement is read as the application
/// reads it, so the two cannot disagree on it.
///
/// # Errors
///
/// Where `body` broke off before its end, or before the byte past the limit.
fn read(body: &mut dyn Read, mut taken: Taken) -> io::Result<Vec<u8>> {
    let mut part = [0_u8; MOST_PART];
    while let Some(wanted) = taken.wanted() {
        // A read is held to what is wanted, so no byte past it is asked of
        // the client.
        let wanted = u64::try_from(wanted).unwrap_or(u64::MAX);
        let size = part_of(&mut Read::take(&mut *body, wanted), &mut part)?;
        if size == 0 {
            break;
        }
        taken.took(part.get(..size).unwrap_or_default());
    }
    Ok(taken.into_body())
}

/// Reads what there is of `body` into `part`, and answers how much that is:
/// nothing once it ended. A read that was interrupted is asked again.
fn part_of(body: &mut dyn Read, part: &mut [u8]) -> io::Result<usize> {
    loop {
        match body.read(part) {
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            read => return read,
        }
    }
}

/// A request's body, read as its handler asks: a read waits in the host until
/// there is some of it.
pub(crate) struct Asked(pub(crate) Waiting);

impl BodySource for Asked {
    fn poll_piece(&mut self, _: &mut Context<'_>) -> Poll<Option<Result<Vec<u8>, Unread>>> {
        let mut part = vec![0_u8; MOST_PART];
        Poll::Ready(match part_of(&mut self.0, &mut part) {
            Ok(0) => None,
            Ok(size) => {
                part.truncate(size);
                Some(Ok(part))
            }
            Err(fault) => Some(Err(unread(&fault))),
        })
    }
}

/// Writes `pieces` to `client`, each as its handler writes it, and answers
/// whether they ended whole: where they did not, or the client went, the host
/// is to break the answer off.
///
/// The next piece is run for as an answer is: what waits unwoken waits for
/// nothing that will come.
pub(crate) fn wrote(pieces: Pieces, client: &mut dyn Write) -> bool {
    let mut writing = pieces.writing(PolledTimer(SystemClock));
    loop {
        match run(writing.piece()) {
            Ok(Some(Ok(piece))) => {
                if client
                    .write_all(&piece)
                    .and_then(|()| client.flush())
                    .is_err()
                {
                    return false;
                }
            }
            Ok(None) => return true,
            Ok(Some(Err(_))) | Err(_) => return false,
        }
    }
}

#[cfg(test)]
mod tests;
