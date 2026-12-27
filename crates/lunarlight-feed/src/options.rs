//! How much of a feed is read, and where it was fetched from.

use std::fmt;

use lunarlight_secret::SecretText;

/// The most a reader takes on: how many bytes, and how deep.
///
/// The bytes are the whole text, and everything read from it is a bounded
/// multiple of them: no entity expands and nothing is fetched. The depth is
/// that of the XML elements, the root counting as one, or of the JSON arrays
/// and objects. A feed's own parts are a few levels deep; what is deeper is
/// the markup of an entry's XHTML, nested as its author wrote it.
///
/// By default 4 MiB, nested 128 deep. A feed with the full text of its
/// latest entries is a few hundred kilobytes, and the largest, a podcast's
/// whole archive, a few megabytes. 128 holds every document written by hand
/// or by a tool, and takes little of a thread's stack.
pub type Limits = lunarlight_lines::Limits<{ 4 * 1024 * 1024 }, 128>;

/// The most entries a feed may hold by default. A feed holds its latest
/// entries, a few dozen most often; a podcast's whole archive holds a few
/// thousand.
const ENTRIES: usize = 10_000;

/// What a feed is read within, and the address it was fetched from.
#[derive(Clone, PartialEq, Eq)]
pub struct Options {
    pub(crate) limits: Limits,
    pub(crate) entries: usize,
    pub(crate) address: Option<SecretText>,
}

impl fmt::Debug for Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Options")
            .field("limits", &self.limits)
            .field("entries", &self.entries)
            .field(
                "address",
                &self.address.as_ref().map(SecretText::without_credentials),
            )
            .finish()
    }
}

impl Options {
    /// The default [`Limits`], at most 10,000 entries, and no address.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With `limits` in place of the default ones.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// At most `most` entries. A feed with more is refused rather than cut
    /// short: which of its entries are the newest is not known until all of
    /// them are read.
    #[must_use]
    pub fn entries(self, most: usize) -> Self {
        Self {
            entries: most,
            ..self
        }
    }

    /// The address the feed was fetched from, which its relative links are
    /// read against, as RFC 3986 reads a link against the address of the
    /// document it is in. A feed fetched by redirect was fetched from where
    /// the redirect led.
    ///
    /// The address may carry a credential, as a private feed's often does,
    /// so it is held as a [`SecretText`], and its user, password, query and
    /// fragment are never carried into a link. Its path is: a link read
    /// against it keeps what RFC 3986 keeps of it. An address that is not a
    /// whole URL is no base, and the feed's own word for where it is, if
    /// any, is read in its place.
    #[must_use]
    pub fn address(self, address: impl Into<SecretText>) -> Self {
        Self {
            address: Some(address.into()),
            ..self
        }
    }
}

/// The default [`Limits`], at most 10,000 entries, and no address.
impl Default for Options {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            entries: ENTRIES,
            address: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    #[test]
    fn the_defaults_take_a_large_feed_and_no_address() {
        let options = Options::new();
        assert_eq!(
            options.limits,
            Limits::default().bytes(4 * 1024 * 1024).depth(128)
        );
        assert_eq!(options.entries, 10_000);
        assert_eq!(options.address, None);
        assert_eq!(options, Options::default());
    }

    #[test]
    fn each_setting_changes_only_itself() {
        let options = Options::new()
            .limits(Limits::default().bytes(10).depth(2))
            .entries(3)
            .address("https://example.org/feed");
        assert_eq!(options.limits, Limits::default().bytes(10).depth(2));
        assert_eq!(options.entries, 3);
        assert_eq!(
            options.address,
            Some(SecretText::plain("https://example.org/feed"))
        );
    }

    #[test]
    fn an_address_with_a_secret_in_it_is_never_shown() {
        let address =
            SecretText::plain("https://example.org/feed?token=").and_secret(Secret::new("hush"));
        let shown = format!("{:?}", Options::new().address(address));
        assert!(shown.contains("entries: 10000"), "{shown}");
        let plain = Options::new().address("https://example.org/feed?token=given");
        assert!(!format!("{plain:?}").contains("given"), "{plain:?}");
        assert!(!shown.contains("hush"), "{shown}");
        assert!(shown.contains("[REDACTED]"), "{shown}");
    }
}
