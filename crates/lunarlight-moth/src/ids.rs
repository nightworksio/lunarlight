//! The id each request carries: in its answer, and in every line it logs.

use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use http::{HeaderMap, HeaderName};
use lunarlight_http::is_token;
use lunarlight_rand::Random;

/// The most bytes of an id a request arrives with that is kept. A proxy's
/// id is a UUID or a few dozen bytes; one longer than this is not naming a
/// request, and would be written into every line the request logs.
pub const MOST_ID_BYTES: usize = 128;

/// The header a request's id is read from and answered in, unless the
/// application names another.
const HEADER: &str = "x-request-id";

/// How many random bytes a new id is drawn from: 128 bits, as many as a
/// UUID's, written as 32 hexadecimal digits.
const DRAWN: usize = 16;

/// Where a request's id is read and answered: the header, and whether an
/// id a request arrives with is kept.
///
/// By default the header is `x-request-id`, and a request's own id is
/// kept, as a proxy in front of the application names each request it
/// passes on and a log is followed across both by it. An id is kept only
/// where the request has one such header, its value a token of RFC 9110
/// of at most [`MOST_ID_BYTES`], so it can be written into a log line as
/// it is; any other is passed over, and a new one drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestIds {
    header: HeaderName,
    received: bool,
}

impl RequestIds {
    /// The header `x-request-id`, and a request's own id kept.
    #[must_use]
    pub fn new() -> Self {
        Self {
            header: HeaderName::from_static(HEADER),
            received: true,
        }
    }

    /// The same, read and answered in `header`.
    #[must_use]
    pub fn header(mut self, header: HeaderName) -> Self {
        self.header = header;
        self
    }

    /// The same, keeping an id a request arrives with where `kept`, and
    /// drawing a new one for each request where not: for an application
    /// that no proxy it trusts stands in front of.
    #[must_use]
    pub const fn received(mut self, kept: bool) -> Self {
        self.received = kept;
        self
    }

    /// The header an id is read from and answered in.
    #[must_use]
    pub const fn header_name(&self) -> &HeaderName {
        &self.header
    }

    /// Whether an id a request arrives with is kept.
    #[must_use]
    pub const fn keeps_received(&self) -> bool {
        self.received
    }
}

impl Default for RequestIds {
    fn default() -> Self {
        Self::new()
    }
}

/// The id of one request: printable ASCII with no space or separator, a
/// token of RFC 9110, so it is written into a header and a log line as it
/// is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestId(pub(crate) String);

impl RequestId {
    /// The id, as it is written.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where each request's id comes from.
pub(crate) struct Ids {
    /// Where it is read and answered.
    named: RequestIds,
    /// What a new one is drawn from, where the host gave a source.
    random: Option<Arc<dyn Random + Send>>,
    /// How many ids were counted out where nothing was drawn.
    counted: AtomicU64,
}

impl Ids {
    /// Ids read and answered in `x-request-id`, counted out until a source
    /// is given.
    pub(crate) fn new() -> Self {
        Self {
            named: RequestIds::new(),
            random: None,
            counted: AtomicU64::new(0),
        }
    }

    /// Reads and answers ids where `named` says.
    pub(crate) fn name(&mut self, named: RequestIds) {
        self.named = named;
    }

    /// Draws each new id from `random`.
    pub(crate) fn draw_from(&mut self, random: Arc<dyn Random + Send>) {
        self.random = Some(random);
    }

    /// The source each new id is drawn from, where its host gave one, for
    /// what else is drawn for a request.
    pub(crate) fn random(&self) -> Option<Arc<dyn Random + Send>> {
        self.random.clone()
    }

    /// The header an id is answered in.
    pub(crate) const fn header(&self) -> &HeaderName {
        self.named.header_name()
    }

    /// The id of the request with `headers`: its own where it has one that
    /// is kept, or else a new one.
    pub(crate) fn of(&self, headers: &HeaderMap) -> RequestId {
        if self.named.keeps_received()
            && let Some(id) = received(headers, self.named.header_name())
        {
            return id;
        }
        self.made()
    }

    /// A new id: drawn from the source where there is one and it gives
    /// bytes, and counted out otherwise, which is unique within the one
    /// application and serves a test; every host gives its own source.
    fn made(&self) -> RequestId {
        let mut bytes = [0_u8; DRAWN];
        if let Some(random) = &self.random
            && random.fill(&mut bytes).is_ok()
        {
            return RequestId(lower_hex(&bytes));
        }
        let count = self
            .counted
            .fetch_add(1, Ordering::Relaxed)
            .saturating_add(1);
        RequestId(count.to_string())
    }
}

/// `bytes` as lowercase hexadecimal digits, two for each: how a drawn id is
/// written, and the suffix an audit entry's key ends in.
pub(crate) fn lower_hex(bytes: &[u8]) -> String {
    lunarlight_encoding::encode_hex(bytes)
}

/// The id the request with `headers` names in `header`, where it has one
/// such header and its value is a token of at most [`MOST_ID_BYTES`].
fn received(headers: &HeaderMap, header: &HeaderName) -> Option<RequestId> {
    let mut values = headers.get_all(header).iter();
    let value = values.next()?;
    if values.next().is_some() {
        return None;
    }
    let text = value.to_str().ok()?;
    (text.len() <= MOST_ID_BYTES && is_token(text)).then(|| RequestId(text.to_owned()))
}

#[cfg(test)]
mod tests {
    use http::HeaderValue;
    use lunarlight_rand::RandomError;

    use super::*;

    /// A source that answers each byte as `byte`.
    struct Fixed(u8);

    impl Random for Fixed {
        fn fill(&self, bytes: &mut [u8]) -> Result<(), RandomError> {
            bytes.fill(self.0);
            Ok(())
        }
    }

    /// A host with nothing to give.
    struct Empty;

    impl Random for Empty {
        fn fill(&self, _: &mut [u8]) -> Result<(), RandomError> {
            Err(RandomError::Unavailable {
                detail: "no source".to_owned(),
            })
        }
    }

    /// Headers of `pairs`.
    fn headers(pairs: &[(&str, &str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.append(
                HeaderName::from_bytes(name.as_bytes()).unwrap(),
                HeaderValue::from_bytes(value.as_bytes()).unwrap(),
            );
        }
        map
    }

    #[test]
    fn a_request_s_own_id_is_kept_where_it_is_one_token_short_enough() {
        let ids = Ids::new();
        let longest = "a".repeat(MOST_ID_BYTES);
        for kept in [
            "abc-123",
            "1-5759e988-bd862e3fe1be46a994272793",
            longest.as_str(),
        ] {
            let id = ids.of(&headers(&[("x-request-id", kept)]));
            assert_eq!(id.as_str(), kept);
        }
        let longer = "a".repeat(MOST_ID_BYTES.saturating_add(1));
        for passed in ["two words", "a,b", "", "caf\u{e9}", longer.as_str()] {
            let id = ids.of(&headers(&[("x-request-id", passed)]));
            assert_ne!(id.as_str(), passed, "{passed:?}");
        }
        let twice = ids.of(&headers(&[("x-request-id", "a"), ("x-request-id", "b")]));
        assert!(!matches!(twice.as_str(), "a" | "b"));
    }

    #[test]
    fn a_new_id_is_drawn_from_the_source_or_counted_out() {
        let mut ids = Ids::new();
        assert_eq!(ids.of(&HeaderMap::new()).as_str(), "1");
        assert_eq!(ids.of(&HeaderMap::new()).as_str(), "2");
        ids.draw_from(Arc::new(Fixed(0xAB)));
        assert_eq!(ids.of(&HeaderMap::new()).as_str(), "ab".repeat(DRAWN));
        ids.draw_from(Arc::new(Empty));
        assert_eq!(ids.of(&HeaderMap::new()).as_str(), "3");
    }

    #[test]
    fn an_application_names_the_header_and_whether_an_own_id_is_kept() {
        let mut ids = Ids::new();
        let named = RequestIds::new().header(HeaderName::from_static("x-trace"));
        assert_eq!(named.header_name(), "x-trace");
        assert!(named.keeps_received());
        ids.name(named);
        assert_eq!(ids.header(), "x-trace");
        assert_eq!(ids.of(&headers(&[("x-trace", "kept")])).as_str(), "kept");
        assert_eq!(ids.of(&headers(&[("x-request-id", "other")])).as_str(), "1");
        ids.name(RequestIds::default().received(false));
        assert!(!RequestIds::default().received(false).keeps_received());
        assert_eq!(ids.of(&headers(&[("x-request-id", "kept")])).as_str(), "2");
    }

    #[test]
    fn an_id_is_shown_as_it_is_written() {
        let id = RequestId("abc".to_owned());
        assert_eq!(id.to_string(), "abc");
        assert_eq!(RequestIds::new(), RequestIds::default());
    }
}
