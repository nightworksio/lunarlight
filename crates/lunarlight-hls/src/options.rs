//! How much of a playlist is read, where it was fetched from, and the
//! variables it may import.

use std::fmt;

use lunarlight_secret::SecretText;

use crate::variables::Variables;

/// The most a reader takes on, and a rewrite gives back.
///
/// By default 16 MiB, 262,144 lines, and 16 MiB added by variables. A
/// media playlist of a whole film in two-second segments is a few hundred
/// kilobytes and a few thousand lines; an event that has run for days, a
/// few megabytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Limits {
    bytes: usize,
    lines: usize,
    expanded: usize,
}

impl Limits {
    /// The reader's own limits: 16 MiB and 262,144 lines, read or written,
    /// and 16 MiB added by replacing variable references.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            bytes: 16 << 20,
            lines: 1 << 18,
            expanded: 16 << 20,
        }
    }

    /// The same limits, reading and writing at most `bytes` bytes.
    #[must_use]
    pub const fn bytes(mut self, bytes: usize) -> Self {
        self.bytes = bytes;
        self
    }

    /// The same limits, reading at most `lines` lines.
    #[must_use]
    pub const fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    /// The same limits, with every variable reference together adding at
    /// most `expanded` bytes when it is replaced.
    #[must_use]
    pub const fn expanded(mut self, expanded: usize) -> Self {
        self.expanded = expanded;
        self
    }

    /// The most bytes of the text, and of a rewrite of it.
    #[must_use]
    pub const fn most_bytes(self) -> usize {
        self.bytes
    }

    /// The most lines of the text. The empty line after a last line end is
    /// not counted.
    #[must_use]
    pub const fn most_lines(self) -> usize {
        self.lines
    }

    /// The most bytes every variable reference together adds when it is
    /// replaced.
    #[must_use]
    pub const fn most_expanded(self) -> usize {
        self.expanded
    }
}

/// 16 MiB, 262,144 lines, 16 MiB added by variables.
impl Default for Limits {
    fn default() -> Self {
        Self::new()
    }
}

/// What a playlist is read within, where it was fetched from, and what it
/// may import.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub(crate) limits: Limits,
    pub(crate) address: Option<SecretText>,
    pub(crate) imported: Option<Variables>,
}

impl fmt::Debug for Options {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Options")
            .field("limits", &self.limits)
            .field(
                "address",
                &self.address.as_ref().map(SecretText::without_credentials),
            )
            .field("imported", &self.imported)
            .finish()
    }
}

impl Options {
    /// The default [`Limits`], no address and nothing to import.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With `limits` in place of the default ones.
    #[must_use]
    pub fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// The address the playlist was fetched from: every relative address
    /// in it is resolved against it, and a `QUERYPARAM` variable is read
    /// from its query. A playlist fetched by redirect was fetched from
    /// where the redirect led, as §4.4.2.3 of the second edition says.
    ///
    /// It must have a scheme. It may carry a credential, as a signed
    /// address does in its query, so it is held as a [`SecretText`]. RFC
    /// 3986 carries its user and password into a relative address, and its
    /// query into an empty one: a caller that must not pass them on takes
    /// them off first.
    #[must_use]
    pub fn address(self, address: impl Into<SecretText>) -> Self {
        Self {
            address: Some(address.into()),
            ..self
        }
    }

    /// The variables of the multivariant playlist this media playlist was
    /// reached from, which its `EXT-X-DEFINE:IMPORT` tags read. Without
    /// them, an `IMPORT` is refused, as §4.4.2.3 asks of a media playlist
    /// that was not loaded from a multivariant one.
    #[must_use]
    pub fn imported(self, variables: Variables) -> Self {
        Self {
            imported: Some(variables),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_secret::Secret;

    use super::*;

    #[test]
    fn the_defaults_take_a_long_playlist_and_no_address() {
        let limits = Limits::default();
        assert_eq!(Limits::new(), limits);
        assert_eq!(
            (
                limits.most_bytes(),
                limits.most_lines(),
                limits.most_expanded()
            ),
            (16 << 20, 1 << 18, 16 << 20)
        );
        let options = Options::new();
        assert_eq!(options.limits, limits);
        assert_eq!(options.address, None);
        assert_eq!(options.imported, None);
    }

    #[test]
    fn each_setting_changes_only_itself() {
        let imported = Variables::new().with("a", "1").unwrap();
        let set = Limits::default().bytes(1).lines(2).expanded(3);
        assert_eq!(
            (set.most_bytes(), set.most_lines(), set.most_expanded()),
            (1, 2, 3)
        );
        let bytes = Limits::default().bytes(1);
        assert_eq!(
            (
                bytes.most_bytes(),
                bytes.most_lines(),
                bytes.most_expanded()
            ),
            (1, 1 << 18, 16 << 20)
        );
        let options = Options::new()
            .limits(set)
            .address("https://a.example/p.m3u8")
            .imported(imported.clone());
        assert_eq!(options.limits, set);
        assert_eq!(
            options.address,
            Some(SecretText::plain("https://a.example/p.m3u8"))
        );
        assert_eq!(options.imported, Some(imported));
    }

    #[test]
    fn an_address_or_a_variable_with_a_secret_in_it_is_never_shown() {
        let address =
            SecretText::plain("https://a.example/p.m3u8?token=").and_secret(Secret::new("hush"));
        let imported = Variables::new().with("token", "quiet").unwrap();
        let shown = format!("{:?}", Options::new().address(address).imported(imported));
        assert!(!shown.contains("hush"), "{shown}");
        assert!(!shown.contains("quiet"), "{shown}");
        assert!(
            shown.contains("https://a.example/p.m3u8?[REDACTED]"),
            "{shown}"
        );
        let plain = Options::new().address("https://a.example/p.m3u8?token=given");
        assert!(!format!("{plain:?}").contains("given"), "{plain:?}");
    }
}
