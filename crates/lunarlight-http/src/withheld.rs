//! The headers that carry a credential, and how the value of one is shown.
//!
//! A header's value is a [`SecretText`], so a secret in it is redacted
//! wherever it is shown. A caller may still give an `Authorization` as plain
//! text, and that is shown nowhere either: by its header's name it is known
//! for a credential. What says how it is sent, such as `Bearer `, stays.

use lunarlight_secret::withheld::{
    CREDENTIAL_ENDINGS, CREDENTIAL_LAST_WORDS, is_a_key_name, names_a_key,
    path_without_credentials, plain_name,
};
use lunarlight_secret::{REDACTED, REDACTED_PREFIX, SecretText};

use crate::field::tchar;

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

/// Headers that carry a credential, which no ending of their name says: Weeztix'
/// secret of a webhook.
pub const NAMED: &[&str] = &["openticket-identifier"];

/// What the few headers end with that end in `-key` and open nothing: the name
/// of a request, of what a cache holds, of a handshake's nonce, and a key that
/// is published.
pub const OPEN_KEYS: &[&str] = &[
    "cache-key",
    "idempotency-key",
    "public-key",
    "sec-websocket-key",
    "surrogate-key",
];

/// Headers whose value is a URL, beside those whose name ends with one of
/// [`ADDRESS_LAST_WORDS`].
pub const ADDRESSES: &[&str] = &[
    "azure-asyncoperation",
    "content-location",
    "destination",
    "location",
    "operation-location",
    "referer",
];

/// The last word of a header's name that says its value is a URL, as
/// `X-Original-URL` and `X-Forwarded-Uri` do.
pub const ADDRESS_LAST_WORDS: &[&str] = &["uri", "url"];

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
/// credential's key says it ([`CREDENTIAL_ENDINGS`]), or as a `-key` at its end
/// does: each vendor names its own. The few keys that open nothing, such as
/// `Idempotency-Key`, are [`OPEN_KEYS`], and are read in a log.
#[must_use]
pub fn withholds(name: &str) -> bool {
    let name = spelled(name);
    let plain = plain_name(&name);
    let last = last_word(&name);
    HEADERS.contains(&name.as_str())
        || NAMED.contains(&name.as_str())
        || CREDENTIAL_ENDINGS
            .iter()
            .any(|ending| plain.ends_with(&plain_name(ending)))
        || CREDENTIAL_LAST_WORDS
            .iter()
            .any(|word| last == plain_name(word))
        || last == "key" && !OPEN_KEYS.iter().any(|open| name.ends_with(open))
}

/// The last word of `name`, spelled as the lists write one.
fn last_word(name: &str) -> &str {
    name.rsplit('-').next().unwrap_or_default()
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
/// withheld. A sub-protocol that carries a credential is withheld by
/// [`shown_protocols`], and an `Authorization` whose scheme reads as a key is
/// withheld whole.
#[must_use]
pub fn shown(name: &str, value: &SecretText) -> String {
    shown_after(name, value, &mut Offered::default())
}

/// Each of `headers` as it is [`shown`], where the lines of one header are read
/// as the one list they are: a credential may stand in another line than its
/// name.
pub fn shown_each<'h>(
    headers: impl IntoIterator<Item = &'h (String, SecretText)>,
) -> impl Iterator<Item = (&'h str, String)> {
    let mut offered = Offered::default();
    headers
        .into_iter()
        .map(move |(name, value)| (name.as_str(), shown_after(name, value, &mut offered)))
}

/// `value` as the header `name` is shown with it, after the sub-protocols
/// `offered` has read.
fn shown_after(name: &str, value: &SecretText, offered: &mut Offered) -> String {
    let spelled = spelled(name);
    let bare = value.redacted_with(|_| REDACTED);
    match spelled.as_str() {
        name if ADDRESSES.contains(&name) || ADDRESS_LAST_WORDS.contains(&last_word(name)) => {
            address(&bare)
        }
        "link" => links(&bare).unwrap_or_else(|| REDACTED.to_owned()),
        "refresh" => refresh(&bare),
        "sec-websocket-protocol" => offered.value(&bare),
        "authorization" | "proxy-authorization" if keyed_scheme(&bare) => REDACTED.to_owned(),
        _ if withholds(name) => masked(name, &value.redacted()),
        _ => value.redacted(),
    }
}

/// Whether the first word of `value`, where its scheme stands, reads as a key.
fn keyed_scheme(value: &str) -> bool {
    let scheme = value.split(' ').next().unwrap_or_default();
    path_without_credentials(&format!("/{scheme}")) != format!("/{scheme}")
}

/// The sub-protocols of a WebSocket handshake as they are shown. Some services
/// take a credential as one, since a browser sends no header of its own: after
/// a name that says so, `api-key.<key>` or `access_token, <token>`, or as it
/// is. Each such one is withheld, and what names it stays.
#[must_use]
pub fn shown_protocols<S: AsRef<str>>(offered: &[S]) -> Vec<String> {
    let mut read = Offered::default();
    offered
        .iter()
        .map(|protocol| read.shown(protocol.as_ref()))
        .collect()
}

/// What the sub-protocols read so far say of the next.
#[derive(Default)]
struct Offered {
    /// Whether the last of them names a credential, which the next one is.
    after_a_name: bool,
}

impl Offered {
    /// `protocol`, the next, as it is shown. An empty one is none, as RFC 9110
    /// has it of a list, and stands between a name and its credential. After a
    /// name, one is the credential whatever it says, but for another name.
    fn shown(&mut self, protocol: &str) -> String {
        if protocol.is_empty() {
            return String::new();
        }
        let after = std::mem::replace(&mut self.after_a_name, false);
        if after && !is_a_key_name(protocol) {
            return REDACTED.to_owned();
        }
        if let Some(held) = held_after_a_name(protocol) {
            let (name, _) = protocol.split_at(held);
            return format!("{name}{REDACTED}");
        }
        self.after_a_name = names_a_key(protocol);
        let path = format!("/{protocol}");
        if self.after_a_name || path_without_credentials(&path) == path {
            protocol.to_owned()
        } else {
            REDACTED.to_owned()
        }
    }

    /// `value` of a `Sec-WebSocket-Protocol`, a list of the next ones, with each
    /// shown in its place.
    fn value(&mut self, value: &str) -> String {
        value
            .split(',')
            .map(|element| {
                let protocol = element.trim_matches(is_blank);
                element.replacen(protocol, &self.shown(protocol), 1)
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// Where in `protocol` what follows the part that names a credential begins,
/// its parts being what stands between its dots.
fn held_after_a_name(protocol: &str) -> Option<usize> {
    protocol
        .match_indices('.')
        .map(|(at, _)| (at, at.saturating_add(1)))
        .find(|&(at, _)| {
            let part = protocol.get(..at).unwrap_or_default();
            names_a_key(part.rsplit('.').next().unwrap_or_default())
        })
        .map(|(_, held)| held)
}

/// `value` of a `Link`, read by RFC 8288, with the target of each link in it
/// and each parameter that holds a URL shown as a URL is, or nothing where it
/// is no list of links: where a credential stands is not told then.
fn links(value: &str) -> Option<String> {
    let mut shown = String::with_capacity(value.len());
    let mut rest = value;
    loop {
        // An empty element of a list is passed over.
        rest = kept(&mut shown, rest, |character| {
            is_blank(character) || character == ','
        });
        if rest.is_empty() {
            return Some(shown);
        }
        let (target, after) = rest.strip_prefix('<')?.split_once('>')?;
        shown.push('<');
        shown.push_str(&address(target));
        shown.push('>');
        rest = after;
        loop {
            rest = kept(&mut shown, rest, is_blank);
            if rest.is_empty() || rest.starts_with(',') {
                break;
            }
            rest = rest.strip_prefix(';')?;
            shown.push(';');
            rest = kept(&mut shown, rest, is_blank);
            rest = parameter(&mut shown, rest)?;
        }
    }
}

/// Whether `character` is the white space of a header's grammar.
fn is_blank(character: char) -> bool {
    matches!(character, ' ' | '\t')
}

/// What follows the characters `text` opens with that `holds` takes, which are
/// added to `shown`.
fn kept<'t>(shown: &mut String, text: &'t str, holds: impl Fn(char) -> bool) -> &'t str {
    let after = text.trim_start_matches(holds);
    shown.push_str(text.strip_suffix(after).unwrap_or_default());
    after
}

/// The parameter of a link that `text` opens with, added to `shown`, and what
/// follows it, or nothing where it is none. A `;` with no parameter after it
/// is passed over, and a value that is not quoted may hold any character that
/// ends none.
fn parameter<'t>(shown: &mut String, text: &'t str) -> Option<&'t str> {
    let after = text.trim_start_matches(tchar);
    let name = text.strip_suffix(after)?;
    shown.push_str(name);
    let after = kept(shown, after, is_blank);
    let Some(value) = after.strip_prefix('=') else {
        return (!name.is_empty() || after.is_empty() || after.starts_with([';', ',']))
            .then_some(after);
    };
    if name.is_empty() {
        return None;
    }
    shown.push('=');
    let value = kept(shown, value, is_blank);
    if let Some(quoted) = value.strip_prefix('"') {
        let end = closing(quoted)?;
        let (held, after) = quoted.split_at(end);
        shown.push('"');
        shown.push_str(&parameter_value(name, held));
        shown.push('"');
        return after.strip_prefix('"');
    }
    let end = value
        .find(|character| is_blank(character) || matches!(character, ';' | ',' | '"'))
        .unwrap_or(value.len());
    let (held, after) = value.split_at(end);
    shown.push_str(&parameter_value(name, held));
    Some(after)
}

/// Where the quote that closes `quoted` is: the first that no backslash stands
/// in front of.
fn closing(quoted: &str) -> Option<usize> {
    let mut escaped = false;
    quoted.char_indices().find_map(|(at, character)| {
        let closes = character == '"' && !escaped;
        escaped = character == '\\' && !escaped;
        closes.then_some(at)
    })
}

/// `held`, the value of a link's parameter `name`, as it is shown: `anchor` is
/// a URL, and so is each word of another that holds a `://`. One with an
/// escape in it is no URL as it is written, and is withheld where it is one
/// without.
fn parameter_value(name: &str, held: &str) -> String {
    let anchor = name.eq_ignore_ascii_case("anchor");
    if held.contains('\\') && (anchor || held.replace('\\', "").contains("://")) {
        return REDACTED.to_owned();
    }
    if anchor {
        return address(held);
    }
    held.split(' ')
        .map(|word| {
            if word.contains("://") {
                address(word)
            } else {
                word.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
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
