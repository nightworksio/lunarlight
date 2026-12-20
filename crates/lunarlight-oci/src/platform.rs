//! The platform an image is built to run on, as an index lists it and a
//! caller asks for one.

use std::fmt;

use serde::Deserialize;

use crate::error::{Error, Kind};

/// The most bytes of a platform read, as `os/architecture/variant`.
pub const MOST_PLATFORM: usize = 128;

/// An operating system, an architecture and any variant of it, such as
/// `linux/arm64` or `linux/arm/v7`.
///
/// Held in the one form each is matched in, as containerd writes it: names
/// in lower case, `x86_64` as `amd64`, `aarch64` as `arm64`, `i386` as
/// `386`, `armhf` as `arm/v7` and `armel` as `arm/v6`, `macos` as
/// `darwin`. A variant that is the architecture's own is none for `arm64`
/// (`v8`) and `amd64` (`v1`), and `v7` for `arm`, which an index may write
/// either way. So two platforms that are the same machine are equal.
///
/// The operating system's version and features are not matched: an index
/// for Windows tells its images apart by them, and choosing among those is
/// the caller's, from [`Index::images`](crate::Index::images).
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Platform {
    os: String,
    architecture: String,
    variant: Option<String>,
}

impl Platform {
    /// The platform `os` on `architecture`, with `variant` where it names
    /// one, each held in the form it is matched in.
    #[must_use]
    pub fn new(os: &str, architecture: &str, variant: Option<&str>) -> Self {
        let os = os.to_ascii_lowercase();
        let os = if os == "macos" {
            "darwin".to_owned()
        } else {
            os
        };
        let architecture = architecture.to_ascii_lowercase();
        let variant = variant
            .map(str::to_ascii_lowercase)
            .filter(|variant| !variant.is_empty());
        let (architecture, variant) = normal(architecture, variant);
        Self {
            os,
            architecture,
            variant,
        }
    }

    /// `text` read as `os/architecture`, with any variant after a third
    /// `/`, such as `linux/arm/v7`.
    ///
    /// # Errors
    ///
    /// [`Kind::Empty`] for no text, [`Kind::TooLong`] past
    /// [`MOST_PLATFORM`] as written or in normal form, and
    /// [`Kind::BadPlatform`] where it has fewer than two parts or more than
    /// three, or a part that is empty or holds something other than ASCII
    /// letters, digits, `.`, `_` and `-`.
    pub fn parse(text: &str) -> Result<Self, Error> {
        if text.is_empty() {
            return Err(Error::new(Kind::Empty));
        }
        if text.len() > MOST_PLATFORM {
            return Err(Error::new(Kind::TooLong));
        }
        let parts: Vec<&str> = text.split('/').collect();
        let written = |part: &&str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        };
        if !parts.iter().all(written) {
            return Err(Error::new(Kind::BadPlatform));
        }
        let platform = match parts.as_slice() {
            [os, architecture] => Self::new(os, architecture, None),
            [os, architecture, variant] => Self::new(os, architecture, Some(variant)),
            _ => return Err(Error::new(Kind::BadPlatform)),
        };
        // Normal form can be longer than what was written, `arm` being
        // `arm/v7`, and it is held to the bound too, so that what is read
        // writes back within it.
        if platform.to_string().len() > MOST_PLATFORM {
            return Err(Error::new(Kind::TooLong));
        }
        Ok(platform)
    }

    /// The operating system, such as `linux`.
    #[must_use]
    pub fn os(&self) -> &str {
        &self.os
    }

    /// The architecture, such as `amd64`.
    #[must_use]
    pub fn architecture(&self) -> &str {
        &self.architecture
    }

    /// The variant, such as `v7`, where it is not the architecture's own.
    #[must_use]
    pub fn variant(&self) -> Option<&str> {
        self.variant.as_deref()
    }

    /// Whether it is an entry that stands for no machine: `unknown`, which
    /// an index gives the attestations it lists beside its images.
    pub(crate) fn unknown(&self) -> bool {
        self.os == UNKNOWN || self.architecture == UNKNOWN
    }
}

/// What an index's entry for something other than an image says of its
/// platform.
const UNKNOWN: &str = "unknown";

/// `os/architecture`, and `/variant` where it has one.
impl fmt::Display for Platform {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.os, self.architecture)?;
        if let Some(variant) = &self.variant {
            write!(f, "/{variant}")?;
        }
        Ok(())
    }
}

/// An architecture and its variant in the form they are matched in.
fn normal(architecture: String, variant: Option<String>) -> (String, Option<String>) {
    let v = |text: &str| Some(text.to_owned());
    match (architecture.as_str(), variant.as_deref()) {
        ("aarch64" | "arm64", Some("8" | "v8" | "v8.0") | None) => ("arm64".to_owned(), None),
        ("aarch64" | "arm64", _) => ("arm64".to_owned(), variant),
        ("armhf", _) | ("arm", None | Some("7")) => ("arm".to_owned(), v("v7")),
        ("armel", _) => ("arm".to_owned(), v("v6")),
        ("arm", Some(digit @ ("5" | "6" | "8"))) => ("arm".to_owned(), Some(format!("v{digit}"))),
        ("x86_64" | "x86-64" | "amd64", Some("v1") | None) => ("amd64".to_owned(), None),
        ("x86_64" | "x86-64" | "amd64", _) => ("amd64".to_owned(), variant),
        ("i386", _) => ("386".to_owned(), None),
        _ => (architecture, variant),
    }
}

/// A platform as a manifest writes it.
#[derive(Deserialize)]
pub(crate) struct Written {
    #[serde(default)]
    architecture: String,
    #[serde(default)]
    os: String,
    #[serde(default)]
    variant: Option<String>,
}

impl From<Written> for Platform {
    fn from(written: Written) -> Self {
        Self::new(
            &written.os,
            &written.architecture,
            written.variant.as_deref(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> String {
        Platform::parse(text).unwrap().to_string()
    }

    #[test]
    fn each_platform_is_held_in_the_form_it_is_matched_in() {
        for (text, normal) in [
            ("linux/amd64", "linux/amd64"),
            ("linux/x86_64", "linux/amd64"),
            ("linux/x86-64", "linux/amd64"),
            ("linux/amd64/v1", "linux/amd64"),
            ("linux/amd64/v3", "linux/amd64/v3"),
            ("linux/x86_64/v3", "linux/amd64/v3"),
            ("Linux/AMD64", "linux/amd64"),
            ("linux/arm64", "linux/arm64"),
            ("linux/aarch64", "linux/arm64"),
            ("linux/arm64/v8", "linux/arm64"),
            ("linux/arm64/8", "linux/arm64"),
            ("linux/arm64/v8.0", "linux/arm64"),
            ("linux/arm64/v9", "linux/arm64/v9"),
            ("linux/aarch64/v9", "linux/arm64/v9"),
            ("linux/arm", "linux/arm/v7"),
            ("linux/arm/7", "linux/arm/v7"),
            ("linux/arm/v7", "linux/arm/v7"),
            ("linux/arm/6", "linux/arm/v6"),
            ("linux/arm/5", "linux/arm/v5"),
            ("linux/arm/8", "linux/arm/v8"),
            ("linux/arm/v6", "linux/arm/v6"),
            ("linux/armhf", "linux/arm/v7"),
            ("linux/armel", "linux/arm/v6"),
            ("linux/i386", "linux/386"),
            ("macos/arm64", "darwin/arm64"),
            ("windows/amd64", "windows/amd64"),
            ("linux/riscv64", "linux/riscv64"),
            ("linux/ppc64le", "linux/ppc64le"),
        ] {
            assert_eq!(read(text), normal, "{text}");
        }
        let platform = Platform::parse("linux/arm/v7").unwrap();
        assert_eq!(platform.os(), "linux");
        assert_eq!(platform.architecture(), "arm");
        assert_eq!(platform.variant(), Some("v7"));
        assert_eq!(Platform::new("linux", "arm64", Some("")).variant(), None);
        // As long as the bound allows, as written and in normal form.
        let most = format!("linux/{}", "a".repeat(MOST_PLATFORM - 6));
        assert_eq!(read(&most), most);
    }

    #[test]
    fn refuses_what_is_not_a_platform() {
        let long = format!("linux/{}", "a".repeat(MOST_PLATFORM));
        // Within the bound as written, past it as `arm/v7`.
        let long_normal = format!("{}/arm", "a".repeat(124));
        for (text, kind) in [
            ("", Kind::Empty),
            (long.as_str(), Kind::TooLong),
            (long_normal.as_str(), Kind::TooLong),
            ("linux", Kind::BadPlatform),
            ("linux/", Kind::BadPlatform),
            ("/amd64", Kind::BadPlatform),
            ("linux/arm/v7/x", Kind::BadPlatform),
            ("linux/arm//", Kind::BadPlatform),
            ("linux/am d64", Kind::BadPlatform),
            ("linux/amd64+", Kind::BadPlatform),
        ] {
            assert_eq!(
                Platform::parse(text).map_err(|error| error.reason()),
                Err(kind),
                "{text}"
            );
        }
    }

    #[test]
    fn an_attestation_s_platform_is_unknown() {
        assert!(Platform::new("unknown", "unknown", None).unknown());
        assert!(Platform::new("linux", "unknown", None).unknown());
        assert!(Platform::new("unknown", "amd64", None).unknown());
        assert!(!Platform::new("linux", "amd64", None).unknown());
    }
}
