//! What outlives a connection: the last event id and the wait asked for.

use std::time::Duration;

use crate::Error;

/// The longest `retry` taken, in milliseconds: 2⁵³ − 1, the largest integer
/// every language holds exactly, so a reader in each answers the same. It
/// is some 285,000 years; a longer one is ignored, as one that is not
/// digits is.
pub const LONGEST_RETRY: u64 = (1 << 53) - 1;

/// What a stream leaves for the connection after it: the last event id it
/// dispatched and the reconnection time it asked for.
///
/// The standard keeps both on the event source rather than on one
/// connection, so a server that resumes from an id is handed the id the
/// client last saw however many times the connection dropped. A
/// [`Parser`](crate::Parser) keeps one up to date, and
/// [`Parser::resuming`](crate::Parser::resuming) starts the next connection
/// from it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Reconnect {
    last_event_id: String,
    retry: Option<u64>,
}

impl Reconnect {
    /// The header a reconnection sends the last event id in.
    pub const HEADER: &'static str = "Last-Event-ID";

    /// No event id seen and no wait asked for: a first connection.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            last_event_id: String::new(),
            retry: None,
        }
    }

    /// Resuming from an id the caller kept, as from a store across a
    /// restart, with no wait asked for.
    ///
    /// # Errors
    ///
    /// [`Error::IdBreaksLine`] or [`Error::IdHoldsNull`] where the id holds
    /// what no stream can set one to: sent as a header, a line break would
    /// end it and start another.
    pub fn resuming(last_event_id: &str) -> Result<Self, Error> {
        if last_event_id.contains(['\r', '\n']) {
            return Err(Error::IdBreaksLine);
        }
        if last_event_id.contains('\0') {
            return Err(Error::IdHoldsNull);
        }
        Ok(Self {
            last_event_id: last_event_id.to_owned(),
            retry: None,
        })
    }

    /// The same state, with the wait a stream asked for before, as the
    /// caller kept it.
    ///
    /// # Errors
    ///
    /// [`Error::RetryTooLong`] where it is longer than [`LONGEST_RETRY`]
    /// milliseconds, which no stream can ask for.
    pub fn with_retry(self, wait: Duration) -> Result<Self, Error> {
        Ok(Self {
            retry: Some(milliseconds(wait)?),
            ..self
        })
    }

    /// The last event id the stream dispatched, or `None` where it set none
    /// or set it to nothing. It never holds a line break or NUL.
    #[must_use]
    pub fn last_event_id(&self) -> Option<&str> {
        Some(self.last_event_id.as_str()).filter(|id| !id.is_empty())
    }

    /// The `Last-Event-ID` header a reconnection sends, or `None` where
    /// there is no id to send: the standard sends the header only with one.
    #[must_use]
    pub fn header(&self) -> Option<(&'static str, &str)> {
        self.last_event_id().map(|id| (Self::HEADER, id))
    }

    /// The reconnection time the stream asked for with `retry`, where it
    /// asked for one.
    #[must_use]
    pub const fn retry(&self) -> Option<Duration> {
        match self.retry {
            Some(milliseconds) => Some(Duration::from_millis(milliseconds)),
            None => None,
        }
    }

    /// How long to wait before reconnecting: what the stream asked for, or
    /// `otherwise`, the caller's own, where it asked for nothing. The
    /// standard leaves the first value to the client, and lets it wait
    /// longer, as a backoff after failures does.
    #[must_use]
    pub fn wait(&self, otherwise: Duration) -> Duration {
        self.retry().unwrap_or(otherwise)
    }

    /// The id, as it is held: empty where there is none.
    pub(crate) fn id(&self) -> &str {
        &self.last_event_id
    }

    /// The id the stream dispatched last.
    pub(crate) fn dispatched(&mut self, id: String) {
        self.last_event_id = id;
    }

    /// The reconnection time a `retry` field asked for.
    pub(crate) const fn asked(&mut self, milliseconds: u64) {
        self.retry = Some(milliseconds);
    }
}

/// `wait` in whole milliseconds, where a reader takes it.
pub(crate) fn milliseconds(wait: Duration) -> Result<u64, Error> {
    u64::try_from(wait.as_millis())
        .ok()
        .filter(|milliseconds| *milliseconds <= LONGEST_RETRY)
        .ok_or(Error::RetryTooLong)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_first_connection_has_no_id_and_waits_as_the_caller_says() {
        let first = Reconnect::new();
        assert_eq!(first, Reconnect::default());
        assert_eq!(first.last_event_id(), None);
        assert_eq!(first.header(), None);
        assert_eq!(first.retry(), None);
        assert_eq!(first.wait(Duration::from_secs(3)), Duration::from_secs(3));
    }

    #[test]
    fn a_kept_id_is_sent_back_and_an_asked_wait_is_waited() {
        let mut kept = Reconnect::resuming("42").unwrap();
        assert_eq!(kept.header(), Some(("Last-Event-ID", "42")));
        kept.asked(1500);
        assert_eq!(kept.retry(), Some(Duration::from_millis(1500)));
        assert_eq!(
            kept.wait(Duration::from_secs(3)),
            Duration::from_millis(1500)
        );
    }

    #[test]
    fn a_kept_wait_is_waited_and_one_no_stream_asks_for_is_refused() {
        let kept = Reconnect::new()
            .with_retry(Duration::from_millis(LONGEST_RETRY))
            .unwrap();
        assert_eq!(kept.retry(), Some(Duration::from_millis(LONGEST_RETRY)));
        let longer = Duration::from_millis(LONGEST_RETRY).saturating_add(Duration::from_millis(1));
        assert_eq!(
            Reconnect::new().with_retry(longer),
            Err(Error::RetryTooLong)
        );
        assert_eq!(
            Reconnect::new().with_retry(Duration::MAX),
            Err(Error::RetryTooLong)
        );
    }

    #[test]
    fn an_empty_id_sends_no_header() {
        let mut kept = Reconnect::resuming("42").unwrap();
        kept.dispatched(String::new());
        assert_eq!(kept.last_event_id(), None);
        assert_eq!(kept.header(), None);
        assert_eq!(kept.id(), "");
    }

    #[test]
    fn an_id_no_stream_could_set_is_refused() {
        assert_eq!(Reconnect::resuming("a\nb"), Err(Error::IdBreaksLine));
        assert_eq!(Reconnect::resuming("a\rb"), Err(Error::IdBreaksLine));
        assert_eq!(Reconnect::resuming("a\0b"), Err(Error::IdHoldsNull));
    }

    #[test]
    fn the_longest_retry_is_the_largest_exact_integer_of_a_double() {
        assert_eq!(LONGEST_RETRY, 9_007_199_254_740_991);
    }
}
