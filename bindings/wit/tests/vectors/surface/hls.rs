//! `hls`, over the component.

use lunarlight_encoding::encode_hex;
use serde_json::{Value, json};

use super::secret::Secret;
use super::{Failure, failed, typed, written};
use crate::caller::nightworksio::lunarlight::hls as wit;
use crate::caller::nightworksio::lunarlight::secret::Text;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        // A case holds where it is, as the bridge's detail says it.
        failed(&failure.kind, failure.message, |place| place)
    }
}

/// What `options` writes, with the limits it may leave out.
fn reading<'a>(options: &str, secrets: &[&'a Secret]) -> wit::Reading<'a> {
    let mut given: Value = serde_json::from_str(options).unwrap();
    if given["limits"].is_null() {
        given["limits"] = json!({});
    }
    typed(&given.to_string(), secrets).unwrap()
}

pub fn read(bytes: &[u8], options: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    Ok(written(&wit::read(bytes, &reading(options, secrets))?))
}

pub fn rewrite(
    bytes: &[u8],
    options: &str,
    replace: &str,
    secrets: &[&Secret],
) -> Result<String, Failure> {
    let replace: Vec<Option<Text<'_>>> = typed(replace, secrets).unwrap();
    Ok(wit::rewrite(bytes, &reading(options, secrets), &replace)?)
}

pub fn every(bytes: &[u8], options: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    Ok(written(&wit::every(bytes, &reading(options, secrets))?))
}

pub fn rewrite_every(
    bytes: &[u8],
    options: &str,
    replace: &str,
    secrets: &[&Secret],
) -> Result<String, Failure> {
    let replace: Vec<Option<Text<'_>>> = typed(replace, secrets).unwrap();
    Ok(wit::rewrite_every(
        bytes,
        &reading(options, secrets),
        &replace,
    )?)
}

pub fn value(value: &str) -> String {
    let read = wit::value(value).map(|value| {
        json!({
            "quoted": value.quoted,
            "list": value.list,
            "enumerated": value.enumerated,
            "integer": value.integer.map(|integer| integer.to_string()),
            "hex": value.hex,
            "hex_bytes": value.hex_bytes.map(|bytes| encode_hex(&bytes)),
            "float": value.float,
            "signed_float": value.signed_float,
            "resolution": value
                .resolution
                .map(|(width, height)| [width.to_string(), height.to_string()]),
        })
    });
    json!(read).to_string()
}
