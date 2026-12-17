//! `Lunarlight\Sse\Reconnect`: what outlives a connection.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use super::{SseError, text, wait};
use crate::number::whole;

/// What a stream leaves for the connection after it: the last event id it
/// dispatched that a `Last-Event-ID` header can carry, and the
/// reconnection time it asked for with `retry`.
///
/// A stream may set an id no header carries, and its events carry it; the
/// reconnection keeps the last id before it that the header can carry, so
/// a stream cannot stop its reader reconnecting with any id at all.
#[php_class]
#[php(name = "Lunarlight\\Sse\\Reconnect")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Reconnect(lunarlight_sse::Reconnect);

#[php_impl]
impl Reconnect {
    /// The header a reconnection sends the last event id in.
    const HEADER: &str = lunarlight_sse::Reconnect::HEADER;

    /// The longest `retry` taken, in milliseconds: 2⁵³ − 1, the largest
    /// integer every language holds exactly, some 285,000 years. A longer
    /// one is ignored, as one that is not digits is.
    const MOST_RETRY: i64 = 9_007_199_254_740_991;

    /// No event id seen and no wait asked for: a first connection.
    pub fn __construct() -> Self {
        Self(lunarlight_sse::Reconnect::new())
    }

    /// Resuming from `id`, the last event id the caller kept, as from a store across a
    /// restart, with no wait asked for.
    ///
    /// # Errors
    ///
    /// An `SseError` where the id holds a line break or NUL, which no
    /// stream can set an id to, or anything else a `Last-Event-ID` header
    /// cannot carry.
    #[php(sensitive(id))]
    pub fn resuming(id: BinarySlice<u8>) -> Result<Self, PhpException> {
        lunarlight_sse::Reconnect::resuming(&text(id.into()))
            .map(Self)
            .map_err(SseError::thrown)
    }

    /// The same state, with the wait a stream asked for before, in
    /// milliseconds, as the caller kept it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0, and an `SseError` where it is
    /// longer than `MOST_RETRY`, which no stream can ask for.
    pub fn with_retry(&self, milliseconds: i64) -> Result<Self, PhpException> {
        let resumed = self.0.clone().with_retry(wait(milliseconds)?);
        resumed.map(Self).map_err(SseError::thrown)
    }

    /// The last event id the stream dispatched that a `Last-Event-ID`
    /// header can carry, or `null` where it set none or set it to nothing.
    #[php(getter)]
    pub fn get_last_event_id(&self) -> Option<String> {
        self.0.last_event_id().map(str::to_owned)
    }

    /// The reconnection time the stream asked for with `retry`, in
    /// milliseconds, or `null` where it asked for none.
    #[php(getter)]
    pub fn get_retry(&self) -> Option<i64> {
        self.0.retry().map(|retry| whole(retry.as_millis()))
    }

    /// The header a reconnection sends, its name and its value, or `null`
    /// where there is no id to send: the standard sends the header only
    /// with one.
    pub fn header(&self) -> Option<Vec<String>> {
        let header = self.0.header();
        header.map(|(name, value)| vec![name.to_owned(), value.to_owned()])
    }

    /// How long to wait before reconnecting, in milliseconds: what the
    /// stream asked for, or `otherwise`, the caller's own, where it asked
    /// for nothing.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `otherwise` is below 0.
    pub fn wait(&self, otherwise: i64) -> Result<i64, PhpException> {
        Ok(whole(self.0.wait(wait(otherwise)?).as_millis()))
    }
}

impl Reconnect {
    /// The crate's state, as PHP holds it.
    pub(super) fn of(reconnect: &lunarlight_sse::Reconnect) -> Self {
        Self(reconnect.clone())
    }

    /// The crate's state this holds.
    pub(super) const fn held(&self) -> &lunarlight_sse::Reconnect {
        &self.0
    }
}
