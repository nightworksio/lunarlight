//! Why a Wrangler file was not read.

use std::fmt;

/// Why a Wrangler file was not read. What it writes never quotes the
/// file, a key path included, which [`WranglerError::at`] hands to a
/// caller that shows it where it chooses.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum WranglerError {
    /// A wrangler.toml that TOML's reader refuses.
    Toml(lunarlight_toml::Error),
    /// A wrangler.json or wrangler.jsonc that JSON's reader refuses, once
    /// its comments are blanked.
    Json(lunarlight_json::Error),
    /// A key that holds what Wrangler does not take there, such as a cron
    /// that is no text or a binding with no name: its key path, its steps
    /// joined by `.`, an index among them.
    Shape(String),
    /// A file named as none of the three Wrangler reads.
    Unnamed,
}

impl WranglerError {
    /// Its kind, in `snake_case`: `toml`, `json`, `shape` or `unnamed`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Toml(_) => "toml",
            Self::Json(_) => "json",
            Self::Shape(_) => "shape",
            Self::Unnamed => "unnamed",
        }
    }

    /// The key path of a key whose value has the wrong shape.
    #[must_use]
    pub fn at(&self) -> Option<&str> {
        match self {
            Self::Shape(at) => Some(at),
            _ => None,
        }
    }
}

impl fmt::Display for WranglerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Toml(error) => write!(f, "the file is not read as TOML: {error}"),
            Self::Json(error) => write!(f, "the file is not read as JSON: {error}"),
            Self::Shape(_) => f.write_str("a key holds what Wrangler does not take there"),
            Self::Unnamed => f.write_str(
                "a Wrangler file is named wrangler.toml, wrangler.json or wrangler.jsonc",
            ),
        }
    }
}

impl std::error::Error for WranglerError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Toml(error) => Some(error),
            Self::Json(error) => Some(error),
            Self::Shape(_) | Self::Unnamed => None,
        }
    }
}
