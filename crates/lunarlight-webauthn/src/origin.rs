//! The forms a relying party's id and its origins are written in.
//!
//! A browser writes the origin of the page a ceremony ran on into the
//! client data, and the relying party compares it with the origins it
//! configured, byte for byte. An origin configured in a form no browser
//! writes, such as with the port 443 or a path, is one no ceremony ever
//! matches, so it is refused when the relying party is built.

use lunarlight_encoding::decode_base64url;
use lunarlight_idna::host::is_host_name;

/// What an Android app's origin starts with: the SHA-256 of its signing
/// certificate follows, in base64url.
const ANDROID: &str = "android:apk-key-hash:";

/// Whether `text` is a domain name as a relying party's id is one: a host
/// name as `lunarlight_idna::host` reads one, with no root's dot, in lower
/// case. A browser writes a page's host in lower case, so an id with a
/// capital matches no ceremony; and a name whose last label is a number,
/// such as `127.0.0.1` or `api.0x7f`, is read by a browser as an address,
/// which no relying party's id is.
pub(crate) fn is_domain(text: &str) -> bool {
    !text.bytes().any(|byte| byte.is_ascii_uppercase()) && is_host_name(text)
}

/// Whether `text` is an origin as a browser writes one: `https://` and a
/// domain, `http://` and `localhost` or a name under it, each with a port
/// where it is not the scheme's own; and, where `apps` is, an Android
/// app's origin.
pub(crate) fn is_origin(text: &str, apps: bool) -> bool {
    if let Some(hash) = text.strip_prefix(ANDROID) {
        return apps && decode_base64url(hash).is_some_and(|digest| digest.len() == 32);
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
