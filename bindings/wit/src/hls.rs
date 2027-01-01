//! HLS playlists, read and written again.

use lunarlight_bridge::secret::Secret;
use lunarlight_bridge::{Failure as Failed, hls};
use lunarlight_encoding::decode_hex;
use serde_json::Value;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::hls::{
    Address, Failure, Guest, Playlist, Reading, Refusal, TypedValue,
};
use crate::bindings::exports::nightworksio::lunarlight::secret::Text;
use crate::crossing::{Answer, Request, answered, kind, quiet};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        // Every case a playlist is refused for holds where it is, which
        // holds nothing where the detail says nothing.
        let place = failure.detail.clone().into();
        Self {
            kind: kind(&failure, Some(place), Refusal::Other),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// The value the bridge read as `answer`, by each type.
fn typed(mut answer: Answer) -> Result<TypedValue, Failed> {
    let integer: Option<String> = answer.field("integer")?;
    let bytes: Option<String> = answer.field("hex_bytes")?;
    let resolution: Option<(String, String)> = answer.field("resolution")?;
    Ok(TypedValue {
        quoted: answer.field("quoted")?,
        list: answer.field("list")?,
        enumerated: answer.field("enumerated")?,
        integer: integer.and_then(|digits| digits.parse().ok()),
        hex: answer.field("hex")?,
        hex_bytes: bytes.and_then(|hex| decode_hex(&hex)),
        float: answer.field("float")?,
        signed_float: answer.field("signed_float")?,
        resolution: resolution
            .and_then(|(width, height)| Some((width.parse().ok()?, height.parse().ok()?))),
    })
}

/// What the bridge's `rewrite` answers of `bytes`, read with `reading`, with
/// each of `replace` in its place.
fn rewritten(
    rewrite: impl Fn(&[u8], &str, &str, &[&Secret]) -> Result<String, Failed>,
    bytes: &[u8],
    reading: Reading<'_>,
    replace: Vec<Option<Text<'_>>>,
) -> Result<String, Failure> {
    // Written as one, so each secret has a place of its own among those of
    // both.
    let request = Request::of(&(reading, replace))?;
    let part = |place: usize| request.json.get(place).unwrap_or(&Value::Null).to_string();
    Ok(rewrite(bytes, &part(0), &part(1), &request.secrets())?)
}

impl Guest for Component {
    fn read(bytes: Vec<u8>, reading: Reading<'_>) -> Result<Playlist, Failure> {
        let request = Request::of(&reading)?;
        let playlist = hls::read(&bytes, &request.text(), &request.secrets())?;
        Ok(answered(&playlist)?)
    }

    fn rewrite(
        bytes: Vec<u8>,
        reading: Reading<'_>,
        replace: Vec<Option<Text<'_>>>,
    ) -> Result<String, Failure> {
        rewritten(hls::rewrite, &bytes, reading, replace)
    }

    fn every(bytes: Vec<u8>, reading: Reading<'_>) -> Result<Vec<Address>, Failure> {
        let request = Request::of(&reading)?;
        let every = hls::every(&bytes, &request.text(), &request.secrets())?;
        Ok(answered(&every)?)
    }

    fn rewrite_every(
        bytes: Vec<u8>,
        reading: Reading<'_>,
        replace: Vec<Option<Text<'_>>>,
    ) -> Result<String, Failure> {
        rewritten(hls::rewrite_every, &bytes, reading, replace)
    }

    fn value(value: String) -> Option<TypedValue> {
        quiet();
        // What is no attribute's value is answered as none, and is no object.
        typed(Answer::of(&hls::value(&value)).ok()?).ok()
    }
}
