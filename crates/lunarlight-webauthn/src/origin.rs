//! The forms a relying party's id and its origins are written in.
//!
//! A browser writes the origin of the page a ceremony ran on into the
//! client data, and the relying party compares it with the origins it
//! configured, byte for byte. An origin configured in a form no browser
//! writes, such as with the port 443 or a path, is one no ceremony ever
//! matches, so it is refused when the relying party is built.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

/// The most bytes of a domain name.
const MOST_DOMAIN_BYTES: usize = 253;

/// The most bytes of one label of a domain name.
const MOST_LABEL_BYTES: usize = 63;

/// What an Android app's origin starts with: the SHA-256 of its signing
/// certificate follows, in base64url.
const ANDROID: &str = "android:apk-key-hash:";

/// Whether `text` is a domain name as a relying party's id is one: labels
/// of lower-case letters, digits and hyphens, none empty, none starting or
/// ending with a hyphen, and the last not all digits, which would make it
/// an IPv4 address.
pub(crate) fn is_domain(text: &str) -> bool {
    let mut labels = text.split('.');
    let lettered = labels
        .next_back()
        .is_some_and(|last| !last.bytes().all(|byte| byte.is_ascii_digit()));
    lettered
        && text.len() <= MOST_DOMAIN_BYTES
        && text.split('.').all(|label| {
            (1..=MOST_LABEL_BYTES).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
}

/// Whether `text` is an origin as a browser writes one: `https://` and a
/// domain, `http://` and `localhost` or a name under it, each with a port
/// where it is not the scheme's own; and, where `apps` is, an Android
/// app's origin.
pub(crate) fn is_origin(text: &str, apps: bool) -> bool {
    if let Some(hash) = text.strip_prefix(ANDROID) {
        return apps
            && URL_SAFE_NO_PAD
                .decode(hash)
                .is_ok_and(|digest| digest.len() == 32);
    }
    let (authority, default_port, local) = if let Some(rest) = text.strip_prefix("https://") {
        (rest, "443", false)
    } else if let Some(rest) = text.strip_prefix("http://") {
        (rest, "80", true)
    } else {
        return false;
    };
    let (host, port) = authority
        .split_once(':')
        .map_or((authority, None), |(host, port)| (host, Some(port)));
    let ported = port.is_none_or(|port| {
        port != default_port
            && !port.starts_with('0')
            && port.len() <= 5
            && port.bytes().all(|byte| byte.is_ascii_digit())
            && port.parse::<u16>().is_ok()
    });
    ported && is_domain(host) && (!local || host == "localhost" || host.ends_with(".localhost"))
}

#[cfg(test)]
mod tests;
