//! The headers that carry a credential, and how the value of one is shown.
//!
//! A header's value is a [`SecretText`], so a secret in it is redacted
//! wherever it is shown. A caller may still give an `Authorization` as plain
//! text, and that is shown nowhere either: by its header's name it is known
//! for a credential. What says how it is sent, such as `Bearer `, stays.

use lunarlight_secret::withheld::{CREDENTIAL_ENDINGS, CREDENTIAL_LAST_WORDS, plain_name};
use lunarlight_secret::{REDACTED, REDACTED_PREFIX, SecretText};

/// Headers whose value is a credential.
///
/// It follows the headers an API is sent a credential in: HTTP's
/// `Authorization` and `Proxy-Authorization`, the cookies of RFC 6265, and
/// each vendor's own header for a key or a token. `lunarlight-redact`'s
/// `Keys::credentials` looks alike and follows the keys of any data, so the
/// two are kept apart, and what finds a fault in a redactor's scrubbing by
/// this list does not miss what the scrubbing misses.
pub const HEADERS: &[&str] = &[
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

/// Headers that carry a credential and end in none of [`CREDENTIAL_ENDINGS`]: Weeztix'
/// secret of a webhook, and the key an application of Gotify posts with.
pub const NAMED: &[&str] = &["openticket-identifier", "x-gotify-key"];

/// Headers whose value is a URL.
pub const ADDRESSES: &[&str] = &["content-location", "location", "referer"];

/// The longest name a marker has, in characters: what follows the front of
/// one and does not end within them is text.
pub const MOST_MARKER_CHARS: usize = 128;

/// Whether the header `name` carries a credential, however it is spelled:
/// in any case, and with `_` for `-`.
#[must_use]
pub fn carries(name: &str) -> bool {
    HEADERS.contains(&spelled(name).as_str())
}

/// Whether what shows the header `name` withholds its value: it [`carries`] a
/// credential, or its name says that it does, as one of [`NAMED`] or as a
/// credential's key says it ([`CREDENTIAL_ENDINGS`]): each vendor names its
/// own. A `key` alone says nothing: `Idempotency-Key` and `Sec-WebSocket-Key`
/// are read in a log, and open nothing.
#[must_use]
pub fn withholds(name: &str) -> bool {
    let name = spelled(name);
    let plain = plain_name(&name);
    let last = name.rsplit('-').next().unwrap_or_default();
    HEADERS.contains(&name.as_str())
        || NAMED.contains(&name.as_str())
        || CREDENTIAL_ENDINGS
            .iter()
            .any(|ending| plain.ends_with(&plain_name(ending)))
        || CREDENTIAL_LAST_WORDS
            .iter()
            .any(|word| last == plain_name(word))
}

/// `name` as the lists write one.
fn spelled(name: &str) -> String {
    name.trim().replace('_', "-").to_ascii_lowercase()
}

/// Whether `text` is what a secret is shown as, named or not, and nothing
/// else.
#[must_use]
pub fn is_marker(text: &str) -> bool {
    let Some(rest) = text.strip_prefix(REDACTED_PREFIX) else {
        return false;
    };
    let name = rest
        .strip_prefix(':')
        .and_then(|name| name.strip_suffix(']'));
    rest == "]"
        || name.is_some_and(|name| {
            !name.is_empty()
                && name.chars().count() <= MOST_MARKER_CHARS
                && !name.contains(|character: char| character == ']' || character.is_whitespace())
        })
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

/// `value`, that of the header `name`, which [`carries`] a credential, with
/// a marker for the credential in it. A marker that stands there stays.
#[must_use]
pub fn masked(name: &str, value: &str) -> String {
    pieces(name, value)
        .into_iter()
        .map(|(piece, secret)| {
            if secret && !piece.is_empty() && !is_marker(piece) {
                REDACTED
            } else {
                piece
            }
        })
        .collect()
}

/// The credentials in `value`, that of the header `name`, which
/// [`carries`] one: none where a marker stands in its place.
pub fn credentials<'v>(name: &str, value: &'v str) -> impl Iterator<Item = &'v str> {
    pieces(name, value)
        .into_iter()
        .filter(|(piece, secret)| *secret && !piece.is_empty() && !is_marker(piece))
        .map(|(piece, _)| piece)
}

/// `value` as the header `name` is shown with it: each secret in it by its
/// redaction, and where the header [`withholds`] its value, what was given as
/// plain text withheld too. One that holds a URL, such as `Location`, or
/// several, as `Link` does, shows each as a URL is shown
/// ([`SecretText::without_credentials`]), and what does not read as one is
/// withheld.
#[must_use]
pub fn shown(name: &str, value: &SecretText) -> String {
    let spelled = spelled(name);
    let bare = value.redacted_with(|_| REDACTED);
    match spelled.as_str() {
        name if ADDRESSES.contains(&name) => address(&bare),
        "link" => links(&bare).unwrap_or_else(|| REDACTED.to_owned()),
        "refresh" => refresh(&bare),
        _ if withholds(name) => masked(name, &value.redacted()),
        _ => value.redacted(),
    }
}

/// `value` of a `Link`, with the target of each link in it, which stands
/// between `<` and `>`, shown as a URL is, or nothing where it is no list of
/// links: a target is never told from what is beside it then.
fn links(value: &str) -> Option<String> {
    let mut parts = value.split('<');
    let before = parts.next().filter(|before| before.trim().is_empty())?;
    parts.try_fold(before.to_owned(), |shown, part| {
        let (target, rest) = part.split_once('>')?;
        let next = rest.trim_start();
        (next.is_empty() || next.starts_with([';', ',']))
            .then(|| format!("{shown}<{}>{rest}", address(target)))
    })
}

/// `value` of a `Refresh`, with the URL after its time shown as a URL is, by
/// the steps the HTML standard reads one in ("shared declarative refresh
/// steps"): a time, a `;`, a `,` or white space, and the URL, after `url=` or
/// not and in quotes or not. What follows the closing quote is read by nobody
/// and withheld. A value that is none is shown as a URL whole.
fn refresh(value: &str) -> String {
    let Some(rest) = after_time(value) else {
        return address(value);
    };
    let url = named_url(rest).unwrap_or(rest);
    let opens = value.strip_suffix(url).unwrap_or_default();
    let Some(quote) = ['"', '\'']
        .into_iter()
        .find(|quote| url.starts_with(*quote))
    else {
        return format!("{opens}{}", address(url));
    };
    let mut quoted = url.splitn(3, quote).skip(1);
    let shown = address(quoted.next().unwrap_or_default());
    match quoted.next() {
        Some(after) if after.trim().is_empty() => format!("{opens}{quote}{shown}{quote}{after}"),
        Some(_) => format!("{opens}{quote}{shown}{quote}{REDACTED}"),
        None => format!("{opens}{quote}{shown}"),
    }
}

/// What follows the time of `value`, a `Refresh`, and what parts the two, or
/// nothing where it opens with no time or nothing parts them.
fn after_time(value: &str) -> Option<&str> {
    let time = value.trim_start_matches(WHITE);
    let rest =
        time.trim_start_matches(|character: char| character.is_ascii_digit() || character == '.');
    let parted = rest.trim_start_matches(WHITE);
    let url = parted.strip_prefix([';', ',']).unwrap_or(parted);
    (time.len() != rest.len() && url.len() != rest.len()).then(|| url.trim_start_matches(WHITE))
}

/// The white space of ASCII, as the HTML standard has it.
const WHITE: [char; 5] = ['\t', '\n', '\x0c', '\r', ' '];

/// What follows the `url=` that `text` opens with, in any case and with white
/// space around its `=`.
fn named_url(text: &str) -> Option<&str> {
    let (name, rest) = text.split_at_checked("url".len())?;
    let rest = rest.trim_start_matches(WHITE).strip_prefix('=')?;
    name.eq_ignore_ascii_case("url")
        .then(|| rest.trim_start_matches(WHITE))
}

/// `url`, in which every secret is a marker, as a URL is shown. One with
/// white space within it is no URL, and what it holds is withheld.
fn address(url: &str) -> String {
    if url.trim().contains(char::is_whitespace) {
        return REDACTED.to_owned();
    }
    SecretText::plain(url).without_credentials()
}

#[cfg(test)]
mod tests;
