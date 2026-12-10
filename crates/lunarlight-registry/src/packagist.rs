//! Packagist, and any Composer repository serving Composer 2's metadata:
//! a package's tagged versions or its development branches, minified, and
//! a vendor's packages.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use lunarlight_http::encode_segment;
use lunarlight_version::Scheme;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

use crate::answer::json;
use crate::error::{Error, Kind};
use crate::release::Release;

/// The format whose entries each give only what differs from the entry
/// before, which Composer 2 expands.
pub(crate) const MINIFIED: &str = "composer/2.0";

/// What a minified entry gives a key whose value the entry before had, to
/// say it has none.
pub(crate) const UNSET: &str = "__unset";

/// The path of a Composer repository's root, which may name its packages.
pub(crate) const ROOT: &str = "/packages.json";

/// The path of `name`'s metadata: its tagged versions, or with `dev` its
/// development branches, which Composer 2 serves apart at `~dev`.
pub(crate) fn path(name: &str, dev: bool) -> String {
    let segments: Vec<String> = name.split('/').map(encode_segment).collect();
    let branches = if dev { "~dev" } else { "" };
    format!("/p2/{}{branches}.json", segments.join("/"))
}

/// The page packagist.org shows `version` of `name` on.
pub(crate) fn page(name: &str, version: &str) -> String {
    format!(
        "https://packagist.org/packages/{name}#{}",
        encode_segment(version)
    )
}

#[derive(Deserialize)]
struct Metadata {
    minified: Option<String>,
    packages: BTreeMap<String, Vec<Entry>>,
}

/// One entry of a package's metadata, as it is written: of all it may
/// give, the version and when it was made, each told apart where it is
/// left out, and so taken from the entry before, from where it is written
/// as `null`.
#[derive(Deserialize)]
struct Entry {
    #[serde(default, deserialize_with = "given")]
    version: Option<Value>,
    #[serde(default, deserialize_with = "given")]
    time: Option<Value>,
}

/// A key's value, where the key is written, `null` among them.
fn given<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

/// What `held`, a key's value after the entry before, is after an entry
/// that gives it `written`, as Composer expands a minified entry: kept
/// where the key is left out, gone where it is [`UNSET`], and the value
/// written otherwise. Every key but the two read is passed over, so an
/// expansion holds no copy of what each entry leaves out.
fn carried(held: &mut Option<Value>, written: Option<Value>) {
    match written {
        None => {}
        Some(Value::String(text)) if text == UNSET => *held = None,
        Some(value) => *held = Some(value),
    }
}

/// The moment `time` writes, as Composer reads one: RFC 3339's, or a date
/// with or without a time of day, in UTC, as a repository other than
/// packagist.org may keep what a package's `composer.json` said. Nothing
/// where it writes none.
fn moment(time: &str) -> Option<Timestamp> {
    if let Ok(at) = time.parse::<Timestamp>() {
        return Some(at);
    }
    let civil = match time.parse::<DateTime>() {
        Ok(civil) => civil,
        Err(_) => time
            .parse::<Date>()
            .ok()?
            .to_datetime(jiff::civil::Time::midnight()),
    };
    TimeZone::UTC.to_timestamp(civil).ok()
}

/// Each version of `name` its metadata lists, the entries expanded where
/// they are minified, each with when it was made where its entry says.
/// The package is found under its name in any case, as Composer finds it.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no metadata, or an entry, once
/// expanded, gives no version as a text.
pub(crate) fn found(name: &str, body: &[u8]) -> Result<Vec<Release>, Error> {
    let metadata: Metadata = json(body)?;
    let minified = metadata.minified.as_deref() == Some(MINIFIED);
    let entries = metadata
        .packages
        .into_iter()
        .find(|(listed, _)| listed.eq_ignore_ascii_case(name))
        .map(|(_, entries)| entries)
        .unwrap_or_default();
    let mut version: Option<Value> = None;
    let mut time: Option<Value> = None;
    let mut found = Vec::with_capacity(entries.len());
    for entry in entries {
        if !minified {
            version = None;
            time = None;
        }
        carried(&mut version, entry.version);
        carried(&mut time, entry.time);
        let Some(Value::String(written)) = &version else {
            return Err(Error::new(Kind::Malformed));
        };
        let published = match &time {
            Some(Value::String(at)) => moment(at),
            _ => None,
        };
        found.push(Release::new(written.clone(), Scheme::Composer, published));
    }
    Ok(found)
}

/// The path that lists `vendor`'s packages on packagist.org.
pub(crate) fn vendor_path(vendor: &str) -> String {
    format!("/packages/list.json?vendor={}", encode_segment(vendor))
}

/// The packages packagist.org lists for a vendor.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no such listing.
pub(crate) fn vendor_packages(body: &[u8]) -> Result<Vec<String>, Error> {
    #[derive(Deserialize)]
    struct Vendor {
        #[serde(rename = "packageNames")]
        names: Vec<String>,
    }
    json::<Vendor>(body).map(|vendor| vendor.names)
}

/// The packages a Composer repository's root names as available.
///
/// # Errors
///
/// [`Kind::Malformed`] where the body is no root, and
/// [`Kind::Unsupported`] where it names none, as one that names its
/// packages by pattern does: each is then asked for by its name.
pub(crate) fn available_packages(body: &[u8]) -> Result<Vec<String>, Error> {
    #[derive(Deserialize)]
    struct Root {
        #[serde(rename = "available-packages")]
        available: Option<Vec<String>>,
    }
    json::<Root>(body)?
        .available
        .ok_or_else(|| Error::new(Kind::Unsupported))
}

#[cfg(test)]
mod tests;
