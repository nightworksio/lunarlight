//! `Lunarlight\Mail\Reply` and `Replies`: an SMTP server's replies, read
//! from the bytes it sends as they arrive (RFC 5321 §4.2), over the
//! crate's.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::MailError;
use crate::thrown::never_made;

/// One reply of a server: its code, its enhanced status code where its
/// first line gives one, and its lines' text. A server's words may repeat
/// what the client said, so they leave through `lines()` alone and no
/// printing shows them.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Reply")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Reply(pub(super) lunarlight_mail::Reply);

#[php_impl]
impl Reply {
    /// Refuses to make one: only the extension does (see `never_made`).
    ///
    /// # Errors
    ///
    /// An `Error`, always.
    #[php(vis = "private")]
    pub fn __construct() -> Result<Self, PhpException> {
        never_made()
    }

    /// The three-digit code, from 200 to 599.
    #[php(getter)]
    pub fn get_code(&self) -> i64 {
        i64::from(self.0.code())
    }

    /// The enhanced status code the first line starts with, such as `5.7.8`
    /// (RFC 3463), where it starts with one.
    #[php(getter)]
    pub fn get_enhanced(&self) -> Option<String> {
        self.0.enhanced().map(str::to_owned)
    }

    /// Whether it is a transient failure (`4xx`), which may pass later.
    #[php(getter)]
    pub fn get_transient(&self) -> bool {
        self.0.transient()
    }

    /// The text of each line, after its code and its separator, each byte
    /// that is no UTF-8 replaced.
    pub fn lines(&self) -> Vec<String> {
        self.0.lines().to_vec()
    }

    /// The reply as an error names it: its codes alone, never its text.
    pub fn named(&self) -> String {
        self.0.named()
    }
}

/// The bytes a server sent, read into replies as they complete. Each reply
/// is at most `MOST_REPLY` bytes, in at most `MOST_REPLY_LINES` lines of at
/// most `MOST_REPLY_LINE` bytes, so a server that never ends a line or a
/// reply is refused before it fills the memory.
#[php_class]
#[php(name = "Lunarlight\\Mail\\Replies")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Replies(lunarlight_mail::Replies);

#[php_impl]
impl Replies {
    /// The most bytes one reply may hold, every line's code, separator and
    /// line end counted.
    const MOST_REPLY: usize = lunarlight_mail::MOST_REPLY;

    /// The most bytes one line of a reply may hold, its line end aside.
    const MOST_REPLY_LINE: usize = lunarlight_mail::MOST_REPLY_LINE;

    /// The most lines one reply may hold.
    const MOST_REPLY_LINES: usize = lunarlight_mail::MOST_REPLY_LINES;

    /// Nothing received yet.
    pub fn __construct() -> Self {
        Self(lunarlight_mail::Replies::default())
    }

    /// Takes `bytes`, the next the server sent.
    #[php(sensitive(bytes))]
    pub fn take(&mut self, bytes: BinarySlice<u8>) {
        self.0.take(bytes.into());
    }

    /// Whether it holds bytes of no whole reply yet.
    pub fn pending(&self) -> bool {
        self.0.pending()
    }

    /// The next whole reply, where the bytes taken complete one, and `null`
    /// where they do not yet.
    ///
    /// # Errors
    ///
    /// A `MailError` of `unreadable_reply` where a line holds no code from
    /// 200 to 599, or another code than the line before it in its reply,
    /// and of `reply_too_long` where a line or a reply is longer than is
    /// read. After it the bytes are no replies, and nothing more is read
    /// from them.
    pub fn reply(&mut self) -> Result<Option<Reply>, PhpException> {
        let reply = self.0.reply().map_err(MailError::thrown)?;
        Ok(reply.map(Reply))
    }
}
