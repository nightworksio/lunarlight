//! The npm registry: a package's packument, and an organization's
//! packages.

use std::collections::BTreeMap;
use std::fmt;

use lunarlight_http::encode_segment;
use lunarlight_version::Scheme;
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::answer::json;
use crate::error::{Error, Kind};
use crate::release::Release;

/// The path of `name`'s packument: `/name`, or `/@scope%2Fname`, as the
/// registry takes a scoped package as one segment after its `@`.
pub(crate) fn path(name: &str) -> String {
    match name.strip_prefix('@') {
        Some(scoped) => format!("/@{}", encode_segment(scoped)),
        None => format!("/{}", encode_segment(name)),
    }
}

/// The page npmjs.com shows `version` of `name` on.
pub(crate) fn page(name: &str, version: &str) -> String {
    format!(
        "https://www.npmjs.com/package/{name}/v/{}",
        encode_segment(version)
    )
}

/// The packument's versions and their times; everything else in it, each
/// version's manifest among it, is passed over as it is read.
#[derive(Deserialize)]
struct Packument {
    #[serde(default, deserialize_with = "keys")]
    versions: Vec<String>,
    #[serde(default)]
    time: BTreeMap<String, Value>,
}

/// The keys of a JSON object, each value passed over as it is read, so a
/// packument of thousands of manifests holds none of them.
fn keys<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<String>, D::Error> {
    struct Keys;

    impl<'de> Visitor<'de> for Keys {
        type Value = Vec<String>;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("an object of versions")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Vec<String>, A::Error> {
            let mut keys = Vec::new();
            while let Some((key, IgnoredAny)) = map.next_entry::<String, IgnoredAny>()? {
                keys.push(key);
            }
            Ok(keys)
        }
    }

    deserializer.deserialize_map(Keys)
}

/// Each published version of a packument, with its time where `time` gives
/// one. A version unpublished since keeps its time but leaves `versions`,
/// and is not found; `time`'s `created`, `modified` and `unpublished` name
/// no version, and are not read.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no packument, or the time of a
/// version it lists is not a moment.
pub(crate) fn found(body: &[u8]) -> Result<Vec<Release>, Error> {
    let packument: Packument = json(body)?;
    let time = packument.time;
    packument
        .versions
        .into_iter()
        .map(|version| {
            let published = match time.get(&version) {
                None => None,
                Some(Value::String(at)) => {
                    Some(at.parse().map_err(|_| Error::new(Kind::Malformed))?)
                }
                Some(_) => return Err(Error::new(Kind::Malformed)),
            };
            Ok(Release::new(version, Scheme::SemVer, published))
        })
        .collect()
}

/// The path that lists the packages of the organization behind `scope`.
pub(crate) fn org_path(scope: &str) -> String {
    format!("/-/org/{}/package", encode_segment(scope))
}

/// The packages an organization's listing names, each with what the
/// organization may do with it, which is passed over as it is read.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no such listing.
pub(crate) fn org_packages(body: &[u8]) -> Result<Vec<String>, Error> {
    #[derive(Deserialize)]
    #[serde(transparent)]
    struct Org {
        #[serde(deserialize_with = "keys")]
        names: Vec<String>,
    }
    json::<Org>(body).map(|org| org.names)
}

#[cfg(test)]
mod tests;
