//! The head of an HTTP/1.1 answer: what a proxy says of a tunnel, and what
//! a server says of a WebSocket's handshake.

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt as _};
use zeroize::Zeroizing;

/// The most bytes of an answer's head that are read: its status line and
/// its headers.
const MOST: usize = 16 << 10;

/// An answer's status and its headers, held as they were read and wiped
/// when dropped: a header may carry a cookie.
pub(crate) struct Head {
    pub(crate) status: u16,
    text: Zeroizing<String>,
}

impl Head {
    /// The value of each header named `name`, whatever its case, as it was
    /// written but for the space around it.
    pub(crate) fn values<'h>(&'h self, name: &'h str) -> impl Iterator<Item = &'h str> {
        self.text.split("\r\n").skip(1).filter_map(move |line| {
            let (named, value) = line.split_once(':')?;
            named.eq_ignore_ascii_case(name).then_some(value.trim())
        })
    }

    /// Whether a header named `name` is in it.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.values(name).next().is_some()
    }
}

/// Reads an answer's head from `from` a byte at a time, so that nothing the
/// other side sends after it is taken: a tunnelled host's first words, or a
/// WebSocket's first frame.
///
/// # Errors
///
/// Where the connection broke off, the head is longer than [`MOST`], or its
/// status line is no HTTP/1.1 one.
pub(crate) async fn read<R: AsyncRead + Unpin>(from: &mut R) -> io::Result<Head> {
    let mut bytes = Zeroizing::new(Vec::with_capacity(MOST));
    while !bytes.ends_with(b"\r\n\r\n") {
        if bytes.len() >= MOST {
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
    Ok(Head { status, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn head(bytes: &[u8]) -> io::Result<Head> {
        let mut from = bytes;
        read(&mut from).await
    }

    #[tokio::test]
    async fn a_head_is_read_to_its_blank_line_and_no_further() {
        let mut from: &[u8] =
            b"HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nX-A: 1\r\nx-a:  2 \r\n\r\n\x81";
        let head = read(&mut from).await.unwrap();
        assert_eq!(head.status, 101);
        assert_eq!(head.values("UPGRADE").collect::<Vec<_>>(), ["websocket"]);
        assert_eq!(head.values("x-a").collect::<Vec<_>>(), ["1", "2"]);
        assert!(head.has("upgrade") && !head.has("connection"));
        assert_eq!(from, b"\x81", "what follows the head is left");
    }

    #[tokio::test]
    async fn a_head_that_is_no_http_or_too_long_is_refused() {
        for bytes in [
            &b"SSH-2.0-OpenSSH\r\n\r\n"[..],
            b"HTTP/1.1 2000 Odd\r\n\r\n",
            b"HTTP/1.1 20x Odd\r\n\r\n",
            b"HTTP/2 200\r\n\r\n",
            b"HTTP/1.1\r\n\r\n",
        ] {
            let refused = head(bytes).await.err().unwrap();
            assert_eq!(refused.to_string(), "its answer is not HTTP/1.1");
        }
        let mut long = b"HTTP/1.1 200 OK\r\n".to_vec();
        long.extend(vec![b'a'; MOST]);
        let refused = head(&long).await.err().unwrap();
        assert_eq!(refused.to_string(), "its answer's head is too long");
        let cut = head(b"HTTP/1.1 200 OK\r\n").await.err().unwrap();
        assert_eq!(cut.kind(), io::ErrorKind::UnexpectedEof);
    }
}
