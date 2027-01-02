//! The tools a build runs, each at one version, and where that version is
//! downloaded from, held to its SHA-256.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::failed::{Failed, Step};

/// The pins the command carries, of the versions this repository builds with.
const OWN: &str = include_str!("pins.json");

/// One tool's pin.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Pin {
    /// Its version, a word of what it answers `--version` with.
    pub version: String,
    /// The archive of it for each system, by `<os>-<arch>`: `linux-x86_64`,
    /// `darwin-aarch64`.
    pub builds: BTreeMap<String, Build>,
}

/// A tool's archive for one system.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Build {
    /// Where it is downloaded from, over `https`.
    pub url: String,
    /// The SHA-256 of it, in lower-case hexadecimal digits.
    pub sha256: String,
    /// The path of the tool in it.
    pub member: String,
}

/// The pin of each tool a build runs.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
#[non_exhaustive]
pub struct Pins {
    /// `wasm-bindgen`, whose version is the one of the library in the crate's
    /// lock file: it writes glue for that library alone.
    #[serde(rename = "wasm-bindgen")]
    pub wasm_bindgen: Pin,
    /// `wasm-opt`, of binaryen.
    #[serde(rename = "wasm-opt")]
    pub wasm_opt: Pin,
}

impl Pins {
    /// The pins the command carries.
    ///
    /// # Errors
    ///
    /// None but a fault of this crate's own.
    pub fn own() -> Result<Self, Failed> {
        Self::read(OWN)
    }

    /// The pins `text` holds, JSON as `src/pins.json` of this crate is.
    ///
    /// # Errors
    ///
    /// [`Step::Tools`] where it is none, where a build is downloaded by
    /// anything but `https`, or where a SHA-256 or a member is not written
    /// as one.
    pub fn read(text: &str) -> Result<Self, Failed> {
        let refused = |why: String| Failed::at(Step::Tools, why);
        let pins: Self = serde_json::from_str(text)
            .map_err(|error| refused(format!("the pins cannot be read: {error}")))?;
        for pin in [&pins.wasm_bindgen, &pins.wasm_opt] {
            for (system, build) in &pin.builds {
                let digest = build.sha256.len() == 64
                    && build
                        .sha256
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
                if !(digest
                    && build.url.starts_with("https://")
                    && crate::assemble::is_below(&build.member))
                {
                    let why = format!("the build of {} for {system} is no pin", pin.version);
                    return Err(refused(why));
                }
            }
        }
        Ok(pins)
    }
}

/// This system, as a pin names it, of what Rust calls its `os` and its
/// `arch`.
pub(crate) fn system(os: &str, arch: &str) -> String {
    let os = if os == "macos" { "darwin" } else { os };
    format!("{os}-{arch}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_carries_the_pins_the_repository_builds_with() {
        let kit = include_str!("../../../.github/tools.json");
        let kit: serde_json::Value = serde_json::from_str(kit).unwrap();
        let own = Pins::own().unwrap();
        let said =
            |tool: &str, member: &str| kit["tools"][tool][member].as_str().unwrap().to_owned();
        assert_eq!(own.wasm_bindgen.version, said("wasm-bindgen", "version"));
        // The release is `134.a`, and the tool says `134`.
        let release = said("wasm-opt", "version");
        assert_eq!(own.wasm_opt.version, release.split('.').next().unwrap());
        for (tool, pin) in [
            ("wasm-bindgen", &own.wasm_bindgen),
            ("wasm-opt", &own.wasm_opt),
        ] {
            let version = said(tool, "version");
            let whole = |text: String| text.replace("{version}", &version);
            let linux = &pin.builds["linux-x86_64"];
            assert_eq!(linux.url, whole(said(tool, "url")));
            assert_eq!(linux.member, whole(said(tool, "member")));
            assert_eq!(linux.sha256, said(tool, "sha256"));
            assert!(pin.builds.contains_key("darwin-aarch64"), "{tool}");
            assert!(pin.builds.contains_key("linux-aarch64"), "{tool}");
        }
    }

    #[test]
    fn pins_that_hold_nothing_to_a_hash_are_refused() {
        let with = |from: &str, to: &str| {
            let text = OWN.replacen(from, to, 1);
            assert_ne!(text, OWN, "{from}");
            let failed = Pins::read(&text).unwrap_err();
            assert_eq!(failed.step(), Step::Tools);
            failed.why().to_owned()
        };
        let none = "the build of 0.2.130 for darwin-aarch64 is no pin";
        // The builds are read in the order of their systems' names.
        let own = Pins::own().unwrap();
        let first = &own.wasm_bindgen.builds["darwin-aarch64"];
        assert_eq!(with(&first.sha256, "00"), none);
        assert_eq!(with(&first.sha256, &"G".repeat(64)), none);
        assert_eq!(with(&first.url, "http://a.example/a.tar.gz"), none);
        assert_eq!(with(&first.member, "../wasm-bindgen"), none);
        assert!(with("\"builds\"", "\"built\"").contains("cannot be read"));
    }

    #[test]
    fn a_system_is_named_as_a_pin_names_it() {
        assert_eq!(system("macos", "aarch64"), "darwin-aarch64");
        assert_eq!(system("linux", "x86_64"), "linux-x86_64");
    }
}
