//! Which keyboard a person is at, as far as shortcuts differ by it.

use crate::Modifier;

/// The two families of keyboards: Apple's, whose own modifier is Command,
/// and every other, whose own is Control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Platform {
    /// macOS, iOS and iPadOS.
    Apple,
    /// Windows, Linux, `ChromeOS`, Android and any other.
    Other,
}

/// How the name of an Apple platform begins, as a browser's
/// `navigator.platform` and `navigator.userAgentData.platform` write it.
pub(crate) const APPLE: [&str; 6] = ["Mac", "iOS", "iPad", "iPhone", "iPod", "macOS"];

impl Platform {
    /// Both platforms: a list of shortcuts is held to its rules on each, so
    /// that a clash on one is found by whoever writes the list on the other.
    pub const ALL: [Self; 2] = [Self::Apple, Self::Other];

    /// The platform's name, in lower case: `apple` or `other`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Apple => "apple",
            Self::Other => "other",
        }
    }

    /// The platform a browser names `platform`: `MacIntel`, `iPhone`,
    /// `Windows`.
    #[must_use]
    pub fn of(platform: &str) -> Self {
        if APPLE.iter().any(|name| platform.starts_with(name)) {
            Self::Apple
        } else {
            Self::Other
        }
    }

    /// The modifier [`Modifier::Primary`] stands for here.
    #[must_use]
    pub const fn primary(self) -> Modifier {
        match self {
            Self::Apple => Modifier::Meta,
            Self::Other => Modifier::Control,
        }
    }
}

lunarlight_named::named!(Platform);
