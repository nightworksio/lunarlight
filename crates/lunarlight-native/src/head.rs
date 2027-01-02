//! The head of an HTTP/1.1 answer: what a proxy says of a tunnel, and what
//! a server says of a WebSocket's handshake, read one way for every native
//! adapter.

use std::{fmt, io};

use tokio::io::{AsyncRead, AsyncReadExt as _};
use zeroize::Zeroizing;

/// The most bytes of an answer's head that are read: its status line and
/// its headers.
const MOST_HEAD_BYTES: usize = 16 << 10;

/// An answer's status and its headers, held as they were read and wiped
/// when dropped: a header may carry a cookie.
pub struct Head {
    status: u16,
    text: Zeroizing<String>,
}

impl Head {
    /// Its status code.
    #[must_use]
    pub const fn status(&self) -> u16 {
        self.status
    }

    /// The value of each header named `name`, whatever its case, as it was
    /// written but for the space around it.
    pub fn values<'h>(&'h self, name: &'h str) -> impl Iterator<Item = &'h str> {
        self.text.split("\r\n").skip(1).filter_map(move |line| {
            let (named, value) = line.split_once(':')?;
            named.eq_ignore_ascii_case(name).then_some(value.trim())
        })
    }

    /// Whether a header named `name` is in it.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.values(name).next().is_some()
    }

    /// Reads an answer's head from `from` a byte at a time, so that nothing
    /// the other side sends after it is taken: a tunnelled host's first
    /// words, or a WebSocket's first frame.
    ///
    /// # Errors
    ///
    /// Where the connection broke off, the head is longer than 16 KiB, or
    /// its status line is no HTTP/1.1 one.
    pub async fn read<R: AsyncRead + Unpin>(from: &mut R) -> io::Result<Self> {
        let mut bytes = Zeroizing::new(Vec::with_capacity(MOST_HEAD_BYTES));
        while !bytes.ends_with(b"\r\n\r\n") {
            if bytes.len() >= MOST_HEAD_BYTES {
                return Err(io::Error::other("its answer's head is too long"));
            }
            bytes.push(from.read_u8().await?);
        }
        // A header's value may hold bytes that are no UTF-8, which no check
        // here reads.
        let text = Zeroizing::new(String::from_utf8_lossy(&bytes).into_owned());
        let status = text
            .split("\r\n")
            .next()
            .and_then(|line| {
                let mut parts = line.split(' ');
                let version = parts.next()?;
                let status = parts.next()?;
                let three = status.len() == 3 && status.bytes().all(|byte| byte.is_ascii_digit());
                (version.starts_with("HTTP/1.") && three).then(|| status.parse().ok())?
            })
            .ok_or_else(|| io::Error::other("its answer is not HTTP/1.1"))?;
        Ok(Self { status, text })
    }
}

/// Its status alone: a header may carry a cookie.
impl fmt::Debug for Head {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Head")
            .field("status", &self.status)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
