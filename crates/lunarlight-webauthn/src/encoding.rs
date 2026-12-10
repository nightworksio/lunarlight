//! Bytes in base64url without padding, the one way Web Authentication's
//! JSON writes them.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// `bytes` in base64url without padding.
pub(crate) fn encoded(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// The bytes `text` writes, where it is base64url without padding as an
/// encoder writes it: no padding, no other character and no bit left over
/// set, so that no value has two spellings.
pub(crate) fn decoded(text: &str) -> Option<Vec<u8>> {
    URL_SAFE_NO_PAD.decode(text).ok()
}

/// Where the text of a UUID has its hyphens.
const HYPHENS: [usize; 4] = [8, 13, 18, 23];

/// The AAGUID `bytes` as the text of a UUID, in lower case.
pub(crate) fn uuid(bytes: &[u8; 16]) -> String {
    let mut text = base16ct::lower::encode_string(bytes);
    for at in HYPHENS {
        text.insert(at, '-');
    }
    text
}

/// The AAGUID the text of a UUID in lower case writes.
pub(crate) fn from_uuid(text: &str) -> Option<[u8; 16]> {
    let hyphened = text.len() == 36
        && text
            .char_indices()
            .all(|(at, character)| HYPHENS.contains(&at) == (character == '-'));
    let digits: String = text.chars().filter(|character| *character != '-').collect();
    let mut bytes = [0; 16];
    let read = base16ct::lower::decode(digits, &mut bytes).ok()?.len();
    (hyphened && read == 16).then_some(bytes)
}

#[cfg(test)]
mod tests;
