//! The headers that carry credentials, and what of their value is one.
//!
//! A list of this crate's own, beside the keys of `lunarlight-redact`: the leak
//! gate asks it, and what is to find a fault in the scrubbing cannot have the
//! same one.

use lunarlight_secret::REDACTED;

use crate::marker::alone;

/// Headers whose value is a credential.
///
/// It follows the headers an API is sent a credential in: HTTP's
/// `Authorization` and `Proxy-Authorization`, the cookies of RFC 6265, and
/// each vendor's own header for a key or a token. `lunarlight-redact`'s
/// `Keys::credentials` looks alike and follows the keys of any data, so the
/// two are kept apart, and the gate does not miss what the scrubbing
/// misses.
pub(crate) const HEADERS: &[&str] = &[
    "api-key",
    "apikey",
    "authorization",
    "cookie",
    "private-token",
    "proxy-authorization",
    "set-cookie",
    "x-access-token",
    "x-amz-security-token",
    "x-api-key",
    "x-auth-token",
    "x-goog-api-key",
    "x-vault-token",
];

/// How long a credential is that nobody said was a secret, before it is looked
/// for elsewhere. A cookie may say `nl`, and that is in every other word.
pub(crate) const TELLING: usize = 16;

/// Whether the header `name` carries a credential.
pub(crate) fn carries(name: &str) -> bool {
    let name = name.trim().replace('_', "-");
    HEADERS
        .iter()
        .any(|header| name.eq_ignore_ascii_case(header))
}

/// One piece of a header's value, and whether it is a credential.
type Piece<'v> = (&'v str, bool);

/// The value of the header `name`, which [`carries`] a credential, in pieces:
/// what says how it is sent, such as `Bearer `, stays.
fn pieces<'v>(name: &str, value: &'v str) -> Vec<Piece<'v>> {
    let name = name.to_ascii_lowercase();
    let after = |text: &'v str, sign: char| text.find(sign).map_or(0, |at| at.saturating_add(1));
    let pair = |text: &'v str| {
        let (name, held) = text.split_at(after(text, '='));
        [(name, false), (held, true)]
    };
    match name.as_str() {
        "authorization" | "proxy-authorization" => {
            let (scheme, held) = value.split_at(after(value, ' '));
            vec![(scheme, false), (held, true)]
        }
        "set-cookie" => {
            let (cookie, rest) = value.split_at(value.find(';').unwrap_or(value.len()));
            pair(cookie).into_iter().chain([(rest, false)]).collect()
        }
        "cookie" => value
            .split_inclusive(';')
            .flat_map(|cookie| {
                let held = cookie.trim_end_matches(';');
                let (held, end) = cookie.split_at(held.len());
                pair(held).into_iter().chain([(end, false)])
            })
            .collect(),
        _ => vec![(value, true)],
    }
}

/// The value of the header `name` with a marker for the credential in it.
pub(crate) fn masked(name: &str, value: &str) -> String {
    pieces(name, value)
        .into_iter()
        .map(|(piece, secret)| {
            if secret && !piece.is_empty() && !alone(piece) {
                REDACTED
            } else {
                piece
            }
        })
        .collect()
}

/// The credentials in the value of the header `name` that are long enough to be
/// told from other text.
pub(crate) fn held<'v>(name: &str, value: &'v str) -> impl Iterator<Item = &'v str> {
    pieces(name, value)
        .into_iter()
        .filter(|(piece, secret)| *secret && piece.len() >= TELLING && !alone(piece))
        .map(|(piece, _)| piece)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_header_is_known_however_it_is_spelled() {
        for name in ["Authorization", "X_API_KEY", " set-cookie "] {
            assert!(carries(name), "{name}");
        }
        assert!(!carries("accept"));
    }

    #[test]
    fn the_credential_goes_and_what_is_around_it_stays() {
        for (name, value, masked_as) in [
            ("Authorization", "Bearer a b", "Bearer [REDACTED]"),
            ("proxy-authorization", "a", "[REDACTED]"),
            ("Authorization", "Bot [REDACTED:KEY]", "Bot [REDACTED:KEY]"),
            ("Set-Cookie", "a=b=c; Path=/", "a=[REDACTED]; Path=/"),
            ("Set-Cookie", "a=; Max-Age=0", "a=; Max-Age=0"),
            ("Set-Cookie", "a", "[REDACTED]"),
            ("Cookie", "a=1; b=2", "a=[REDACTED]; b=[REDACTED]"),
            ("X-Api-Key", "a b=c", "[REDACTED]"),
        ] {
            assert_eq!(masked(name, value), masked_as, "{value}");
        }
    }

    #[test]
    fn a_short_credential_is_not_looked_for_elsewhere() {
        let long = "0123456789abcdef";
        let value = format!("a=nl; b={long}; c=[REDACTED:LONG_ENOUGH]");
        assert_eq!(held("Cookie", &value).collect::<Vec<_>>(), [long]);
        assert_eq!(held("Cookie", "b=0123456789abcde").count(), 0);
    }
}
