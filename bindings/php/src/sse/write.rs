//! `Lunarlight\Sse\Frame`: an event written so that nothing in it can
//! start a field of its own.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{SseError, text, wait};

/// One event, or a comment, as a server writes it into the stream.
///
/// Data and comments are split at each line break and written as several
/// lines, which a reader of data joins again with `\n`. An id and a name
/// have no such form, so one holding a line break is refused, and so is an
/// id holding NUL, which a reader would ignore. The fields are written in
/// one order, comment, `retry`, `id`, `event`, `data`, and the frame ends
/// with the blank line that dispatches it. A frame shows none of what it
/// carries but by `write()`, and an id it is handed, which may be a cursor
/// a server keeps to itself, is no more shown in a trace than its data.
#[php_class]
#[php(name = "Lunarlight\\Sse\\Frame")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Frame(lunarlight_sse::Frame);

#[php_impl]
impl Frame {
    /// A frame with nothing in it yet.
    pub fn __construct() -> Self {
        Self(lunarlight_sse::Frame::new())
    }

    /// A frame carrying `data`, which a reader dispatches as a `message`.
    #[php(sensitive(data))]
    pub fn message(data: BinarySlice<u8>) -> Self {
        Self(lunarlight_sse::Frame::message(&text(data.into())))
    }

    /// A frame of `text` as a comment alone, which every reader passes
    /// over: what keeps a quiet connection from looking dead.
    #[php(sensitive(comment))]
    pub fn comment_only(comment: BinarySlice<u8>) -> Self {
        Self(lunarlight_sse::Frame::comment_only(&text(comment.into())))
    }

    /// The same frame, carrying `data`. Data that is empty is still
    /// dispatched, as an event whose data is empty.
    #[php(sensitive(data))]
    pub fn data(&self, data: BinarySlice<u8>) -> Self {
        Self(self.0.clone().data(&text(data.into())))
    }

    /// The same frame, with `comment` before its fields.
    #[php(sensitive(comment))]
    pub fn comment(&self, comment: BinarySlice<u8>) -> Self {
        Self(self.0.clone().comment(&text(comment.into())))
    }

    /// The same frame, setting the last event id to `id`. An empty id sets
    /// it to nothing, so a reconnection sends none.
    ///
    /// # Errors
    ///
    /// An `SseError` where `id` holds a line break or NUL.
    #[php(sensitive(id))]
    pub fn id(&self, id: BinarySlice<u8>) -> Result<Self, PhpException> {
        let framed = self.0.clone().id(&text(id.into()));
        framed.map(Self).map_err(SseError::thrown)
    }

    /// The same frame, naming its event `name`. An empty name is the
    /// default, `message`.
    ///
    /// # Errors
    ///
    /// An `SseError` where `name` holds a line break.
    pub fn name(&self, name: BinarySlice<u8>) -> Result<Self, PhpException> {
        let framed = self.0.clone().name(&text(name.into()));
        framed.map(Self).map_err(SseError::thrown)
    }

    /// The same frame, asking the client to wait `milliseconds` before it
    /// reconnects.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0, and an `SseError` where it is
    /// longer than `Reconnect::MOST_RETRY`, which a reader ignores.
    pub fn retry(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let framed = self.0.clone().retry(wait(milliseconds)?);
        framed.map(Self).map_err(SseError::thrown)
    }

    /// The frame as the stream carries it, ending with the blank line that
    /// dispatches it.
    pub fn write(&self) -> String {
        self.0.write()
    }
}
