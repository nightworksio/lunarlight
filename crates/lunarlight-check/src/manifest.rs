//! The manifest of the tools' pins, which the kit's install script installs
//! from and the checks hold what they run to.

use std::collections::BTreeMap;

use lunarlight_bytes::is_lower_hex;
use lunarlight_said::Message;
use serde_json::Value;

use crate::refusals;

/// A tool's pin: the version it is held to, and the SHA-256 of the release
/// asset it is installed from, which is what makes the version one that was
/// checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    version: String,
    sha256: String,
}

impl Pin {
    /// The version the tool is held to, as its release names it.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// The SHA-256 of the release asset, in lower-case hexadecimal.
    #[must_use]
    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

/// The kit's own manifest, `.github/tools.json` at the commit the command
/// was built from, which the command carries so it holds a tool to the pin
/// the kit's install script installs it by, with no checkout of the kit.
pub const KIT: &str = include_str!("../../../.github/tools.json");

/// Every tool's pin, by the tool's name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    pins: BTreeMap<String, Pin>,
}

impl Manifest {
    /// The manifest `text` holds, `{"tools": {"<tool>": {"version": …,
    /// "sha256": …}}}`, each pin with whatever else the install script
    /// reads, or why it is not one. A pin with no version, or with no
    /// SHA-256 of 64 lower-case hexadecimal digits, is refused: a tool held
    /// to it would be held to nothing that was checked. So is a build of
    /// another system, in the pin's `platforms` object, with no SHA-256 of
    /// its own.
    ///
    /// # Errors
    ///
    /// [`ManifestError`] where `text` is not JSON, has no `tools` object, or
    /// holds a pin that lacks one of the two, or a build that lacks its
    /// SHA-256.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let value: Value =
            serde_json::from_str(text).map_err(|error| ManifestError::Json(error.to_string()))?;
        let tools = value
            .get("tools")
            .and_then(Value::as_object)
            .ok_or(ManifestError::NoTools)?;
        let mut pins = BTreeMap::new();
        for (tool, pin) in tools {
            let field = |key: &str| pin.get(key).and_then(Value::as_str);
            let lacks = |lacks| ManifestError::Incomplete {
                tool: tool.clone(),
                lacks,
            };
            let version = field("version")
                .filter(|version| !version.is_empty())
                .ok_or_else(|| lacks(Lacks::Version))?;
            let sha256 = field("sha256")
                .filter(|sha256| is_digest(sha256))
                .ok_or_else(|| lacks(Lacks::Digest))?;
            if let Some(platforms) = pin.get("platforms") {
                let platforms = platforms
                    .as_object()
                    .ok_or_else(|| lacks(Lacks::Platforms))?;
                for (platform, build) in platforms {
                    build
                        .get("sha256")
                        .and_then(Value::as_str)
                        .filter(|sha256| is_digest(sha256))
                        .ok_or_else(|| ManifestError::Build {
                            tool: tool.clone(),
                            platform: platform.clone(),
                        })?;
                }
            }
            pins.insert(
                tool.clone(),
                Pin {
                    version: version.to_owned(),
                    sha256: sha256.to_owned(),
                },
            );
        }
        Ok(Self { pins })
    }

    /// The pin of `tool`, where the manifest holds one.
    #[must_use]
    pub fn pin(&self, tool: &str) -> Option<&Pin> {
        self.pins.get(tool)
    }
}

/// Whether `text` is a SHA-256 as the manifest writes one.
fn is_digest(text: &str) -> bool {
    text.len() == 64 && is_lower_hex(text)
}

/// Why a manifest could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ManifestError {
    /// It is not JSON; the parser's reason.
    Json(String),
    /// It has no `tools` object.
    NoTools,
    /// A tool's pin lacks what it must hold.
    Incomplete {
        /// The tool.
        tool: String,
        /// What the pin lacks.
        lacks: Lacks,
    },
    /// A build of a tool for another system lacks its SHA-256.
    Build {
        /// The tool.
        tool: String,
        /// The system, as `<os>-<arch>`.
        platform: String,
    },
}

/// What a pin lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Lacks {
    /// It has no version.
    Version,
    /// Its digest is missing or malformed.
    Digest,
    /// Its `platforms` is no object of builds.
    Platforms,
}

impl Lacks {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Version => refusals::lacks_version(),
            Self::Digest => refusals::lacks_digest(),
            Self::Platforms => refusals::lacks_platforms(),
        }
    }
}

impl ManifestError {
    /// The reason's name, in `snake_case`, whatever the sentence is worded
    /// as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Json(_) => "json",
            Self::NoTools => "no_tools",
            Self::Incomplete { .. } => "incomplete",
            Self::Build { .. } => "build",
        }
    }
}

impl ManifestError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Json(reason) => refusals::manifest_json(reason),
            Self::NoTools => refusals::manifest_no_tools(),
            Self::Incomplete { tool, lacks } => {
                refusals::manifest_incomplete(tool, &lacks.message()).into_owned()
            }
            Self::Build { tool, platform } => {
                refusals::manifest_build(tool, platform, &refusals::lacks_digest()).into_owned()
            }
        }
    }
}

lunarlight_said::says!(ManifestError);

impl std::error::Error for ManifestError {}

#[cfg(test)]
mod tests;
