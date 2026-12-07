//! An SMTP server's replies, read from the bytes it sends as they arrive
//! (RFC 5321 §4.2).

use crate::error::{Error, Kind};

/// The most bytes one reply may hold, every line's code, separator and
/// line end counted.
pub const MOST_REPLY: usize = 16_384;

/// The most bytes one line of a reply may hold, its line end aside. RFC 5321
/// §4.5.3.1.5 bounds a reply line at 512 bytes; servers write longer, and a
/// reader that refused them would refuse servers that work.
pub const MOST_REPLY_LINE: usize = 2_048;

/// The most lines one reply may hold.
pub const MOST_REPLY_LINES: usize = 128;

/// One reply of a server: its code, its enhanced status code where its
/// first line gives one, and its lines' text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    code: u16,
    enhanced: Option<String>,
    lines: Vec<String>,
}

impl Reply {
    /// The three-digit code, from 200 to 599.
    #[must_use]
    pub const fn code(&self) -> u16 {
        self.code
    }

    /// The enhanced status code the first line starts with, such as
    /// `5.7.8` (RFC 3463), where it starts with one.
    #[must_use]
    pub fn enhanced(&self) -> Option<&str> {
        self.enhanced.as_deref()
    }

    /// The text of each line, after its code and its separator. A line
    /// that is not UTF-8 is read with each byte that is not replaced.
    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Whether it is a transient failure (`4xx`), which may pass later.
    #[must_use]
    pub const fn transient(&self) -> bool {
        self.code / 100 == 4
    }

    /// The reply as an error names it: its codes alone, never its text,
    /// which may repeat what the client said.
    #[must_use]
    pub fn named(&self) -> String {
        self.enhanced.as_ref().map_or_else(
            || self.code.to_string(),
            |enhanced| format!("{} {enhanced}", self.code),
        )
    }
}

/// The bytes a server sent, read into replies as they complete.
///
/// Each reply is at most [`MOST_REPLY`] bytes, every line's code, separator
/// and line end counted, in at most [`MOST_REPLY_LINES`] lines of at most
/// [`MOST_REPLY_LINE`] bytes, so a server that never ends a line or a
/// reply is refused before it fills the memory.
#[derive(Debug, Clone, Default)]
pub struct Replies {
    buffered: Vec<u8>,
    lines: Vec<String>,
    bytes: usize,
    code: Option<u16>,
}

impl Replies {
    /// Takes `bytes`, the next the server sent.
    pub fn take(&mut self, bytes: &[u8]) {
        self.buffered.extend_from_slice(bytes);
    }

    /// Whether it holds bytes of no whole reply yet: what the server sent
    /// beyond the replies read.
    #[must_use]
    pub fn pending(&self) -> bool {
        !self.buffered.is_empty() || !self.lines.is_empty()
    }

    /// The next whole reply, where the bytes taken complete one.
    ///
    /// # Errors
    ///
    /// [`Kind::UnreadableReply`] where a line holds no code from 200 to
    /// 599, or another code than the line before it in its reply, and
    /// [`Kind::ReplyTooLong`] where a line or a reply is longer than is
    /// read. After an error the bytes are no replies, and nothing more is
    /// read from them.
    pub fn reply(&mut self) -> Result<Option<Reply>, Error> {
        while let Some(end) = self.buffered.windows(2).position(|pair| pair == b"\r\n") {
            if end > MOST_REPLY_LINE {
                return Err(Error::new(Kind::ReplyTooLong));
            }
            let line: Vec<u8> = self
                .buffered
                .drain(..end.saturating_add(2))
                .take(end)
                .collect();
            let line = String::from_utf8_lossy(&line).into_owned();
            let (code, last, text) = parsed(&line).ok_or(Error::new(Kind::UnreadableReply))?;
            if self.code.is_some_and(|before| before != code) {
                return Err(Error::new(Kind::UnreadableReply));
            }
            self.code = Some(code);
            self.bytes = self.bytes.saturating_add(end).saturating_add(2);
            self.lines.push(text.to_owned());
            if self.bytes > MOST_REPLY || self.lines.len() > MOST_REPLY_LINES {
                return Err(Error::new(Kind::ReplyTooLong));
            }
            if last {
                self.code = None;
                self.bytes = 0;
                let lines = std::mem::take(&mut self.lines);
                let enhanced = lines.first().and_then(|first| enhanced(first));
                return Ok(Some(Reply {
                    code,
                    enhanced,
                    lines,
                }));
            }
        }
        if self.buffered.len() > MOST_REPLY_LINE {
            return Err(Error::new(Kind::ReplyTooLong));
        }
        Ok(None)
    }
}

/// A line's code, whether it ends its reply, and its text: three digits,
/// then a space, a hyphen before a line that follows, or nothing
/// (RFC 5321 §4.2.1).
fn parsed(line: &str) -> Option<(u16, bool, &str)> {
    let digits = line.get(..3)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let code: u16 = digits
        .parse()
        .ok()
        .filter(|code| (200..600).contains(code))?;
    let text = line.get(4..).unwrap_or_default();
    match line.as_bytes().get(3) {
        None | Some(b' ') => Some((code, true, text)),
        Some(b'-') => Some((code, false, text)),
        Some(_) => None,
    }
}

/// The enhanced status code `text` starts with, where it starts with one:
/// a class of 2, 4 or 5, a subject and a detail of at most three digits
/// each (RFC 3463 §2).
fn enhanced(text: &str) -> Option<String> {
    let code = text.split(' ').next()?;
    let mut parts = code.split('.');
    let class = parts.next()?;
    let rest: Vec<&str> = parts.collect();
    let digits = |part: &&str| {
        (1..=3).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
    };
    (["2", "4", "5"].contains(&class) && rest.len() == 2 && rest.iter().all(digits))
        .then(|| code.to_owned())
}

#[cfg(test)]
mod tests;
