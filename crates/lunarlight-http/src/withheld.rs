//! The headers that carry a credential, and how the value of one is shown.
//!
//! A header's value is a [`SecretText`], so a secret in it is redacted
//! wherever it is shown. A caller may still give an `Authorization` as plain
//! text, and that is shown nowhere either: by its header's name it is known
//! for a credential. What says how it is sent, such as `Bearer `, stays.

use lunarlight_secret::{REDACTED, REDACTED_PREFIX, SecretText};
use lunarlight_withheld::{is_a_key_name, names_a_key, path_without_credentials};

use crate::field::tchar;
use crate::percent::decode_text;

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

/// Headers that carry a credential, which no word of their name says: Weeztix'
/// secret of a webhook.
pub const NAMED: &[&str] = &["openticket-identifier"];

/// Words of a header's name that say its value is a credential, beside those
/// that name one anywhere, `token` and `key` among them. A number at the end of a
/// word is none of it: `Session1` is a session.
pub const WORDS: &[&str] = &[
    "assertion",
    "auth",
    "cookie",
    "csrf",
    "jwt",
    "mfa",
    "otp",
    "phpsessid",
    "session",
    "sessionid",
    "sid",
    "signature",
    "ticket",
    "totp",
    "xsrf",
];

/// Last words of a header's name that say its value is a number, a time or a
/// choice about the credential that is named in front of them, as those of
/// `X-Token-Count` and `X-Token-Expires` do. In front of the credential's name
/// they say nothing of it, as the value of `X-Reset-Token` is a token, and nor do
/// they in front of another word: that of `X-Token-Reset-Code` is a code.
pub const OPEN_WORDS: &[&str] = &[
    "algorithm",
    "allow",
    "count",
    "expires",
    "limit",
    "ratelimit",
    "remaining",
    "reset",
    "status",
    "timestamp",
    "type",
    "used",
];

/// What may stand behind one of [`OPEN_WORDS`] and say no more than it, as in
/// `X-Token-Expires-At`.
pub const OPEN_ENDS: &[&str] = &["after", "at", "in", "on"];

/// The schemes an `Authorization` is written in: those that are registered, and
/// those that real services ask for. What stands first in one of another scheme
/// may be the credential itself, so nothing of it is shown.
pub const SCHEMES: &[&str] = &[
    "ApiKey",
    "AWS",
    "AWS4-HMAC-SHA256",
    "Basic",
    "Bearer",
    "Bot",
    "Concealed",
    "Digest",
    "DPoP",
    "GenieKey",
    "GNAP",
    "GoogleLogin",
    "Hawk",
    "HMAC",
    "HOBA",
    "Key",
    "Klaviyo-API-Key",
    "MAC",
    "Mutual",
    "Negotiate",
    "NTLM",
    "OAuth",
    "PrivateToken",
    "SCRAM-SHA-1",
    "SCRAM-SHA-256",
    "SharedAccessSignature",
    "SharedKey",
    "SharedKeyLite",
    "Signature",
    "Splunk",
    "SSWS",
    "Token",
    "vapid",
    "Zoho-oauthtoken",
];

/// What a sub-protocol announces a credential by, beside a credential's name.
pub const PROTOCOL_NAMES: &[&str] = &["auth", "authorization", "jwt", "session", "ticket"];

/// What opens nothing though a word of it names a credential, as a header's name
/// writes it, by its whole words: the name of a request, of what a cache holds, of
/// a key and of a handshake's nonce, a key that is published or sorted by, how many
/// tokens a model reads and writes, what a signature covers, and a vendor. The
/// choice about credentials of a request across origins is one of them. A name is
/// read cut where its capitals cut it, and `WebSocket` is.
pub const OPEN_KEYS: &[&str] = &[
    "accept-signature",
    "access-control-allow-credentials",
    "auth0",
    "cache-key",
    "completion-tokens",
    "idempotency-key",
    "input-tokens",
    "key-id",
    "max-tokens",
    "output-tokens",
    "prompt-tokens",
    "public-key",
    "sec-web-socket-key",
    "sec-websocket-key",
    "signature-input",
    "sort-key",
    "surrogate-key",
    "total-tokens",
];

/// Headers whose value is a URL, beside those whose name ends with one of
/// [`ADDRESS_LAST_WORDS`].
pub const ADDRESSES: &[&str] = &[
    "azure-asyncoperation",
    "destination",
    "origin",
    "referer",
    "sourcemap",
];

/// What a limit of a rate counts, as `X-RateLimit-Remaining-Tokens` does, and
/// what a header of one says in its name.
const COUNTED: &str = "tokens";
const RATES: &[&str] = &["rate-limit", "ratelimit"];

/// The last word of a header's name that says its value is a URL or a path, as
/// `Location`, `X-Original-URL` and `X-Forwarded-Path` do.
pub const ADDRESS_LAST_WORDS: &[&str] = &["location", "path", "redirect", "uri", "url"];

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
/// credential, or its name says that it does, as one of [`NAMED`] or by a word
/// of it, whole, as a path's segment says it ([`names_a_key`]) or as one of
/// [`WORDS`] does: each vendor names its own. The few names that open nothing,
/// such as `Idempotency-Key`, are [`OPEN_KEYS`], and are read in a log, and so
/// is what one of [`OPEN_WORDS`] at the end says is no credential, and a number
/// of `tokens` a limit of a rate counts.
#[must_use]
pub fn withholds(name: &str) -> bool {
    let whole = spelled(name);
    if HEADERS.contains(&whole.as_str()) || NAMED.contains(&whole.as_str()) {
        return true;
    }
    cuts(name).iter().any(|name| names_one(name))
}

/// Whether a word of `name`, as one of its [`cuts`] writes it, says that its value
/// is a credential.
fn names_one(name: &str) -> bool {
    let words: Vec<&str> = name.split('-').filter(|word| !word.is_empty()).collect();
    let rated = RATES.iter().any(|rate| name.contains(rate));
    let named = (0..words.len()).any(|at| says(&words, at, rated) && !is_open(&words, at));
    authorizes(name) || named && !ends_open(&words)
}

/// Whether the word at `at` of `words`, a header's name, names a credential. A
/// limit of a rate counts `tokens`, but for those that are named, as access tokens
/// are.
fn says(words: &[&str], at: usize, rated: bool) -> bool {
    let word = words.get(at).copied().unwrap_or_default();
    let before = at.checked_sub(1).and_then(|at| words.get(at)).copied();
    let counted = rated
        && word == COUNTED
        && !before.is_some_and(|before| is_a_key_name(&format!("{before}-{word}")));
    let plain = word.trim_end_matches(|character: char| character.is_ascii_digit());
    let one = plain.strip_suffix('s').unwrap_or(plain);
    (names_a_key(word) || WORDS.contains(&one)) && !counted
}

/// Whether the word at `at` of `words` is a word of one of [`OPEN_KEYS`].
fn is_open(words: &[&str], at: usize) -> bool {
    OPEN_KEYS.iter().any(|open| {
        let length = open.split('-').count();
        words.windows(length).enumerate().any(|(starts, held)| {
            (starts..starts.saturating_add(length)).contains(&at)
                && open.split('-').eq(held.iter().copied())
        })
    })
}

/// Whether `words`, a header's name, end with one of [`OPEN_WORDS`], whichever of
/// [`OPEN_ENDS`] stands behind it.
fn ends_open(words: &[&str]) -> bool {
    let last = match words {
        [front @ .., last] if OPEN_ENDS.contains(last) => front.last(),
        _ => words.last(),
    };
    last.is_some_and(|last| OPEN_WORDS.contains(last))
}

/// Whether the header `name`, as one of its [`cuts`] writes it, is an `Authorization`,
/// whoever hands it on.
fn authorizes(name: &str) -> bool {
    name.split('-')
        .any(|word| matches!(word, "authorization" | "authorizations"))
}

/// The last word of `name`, as one of its [`cuts`] writes it.
fn last_word(name: &str) -> &str {
    name.rsplit('-').next().unwrap_or_default()
}

/// `name` as the lists write one, cut where a capital begins a word too, in the two
/// ways one does. `X-SessionId` is `x-session-id` in both, for a capital behind a
/// small letter. For one behind two others, `X-OTPCode` is `x-otp-code` in the second
/// alone, and `X-JWTs` is `x-jwts` in the first alone: a header is withheld where
/// either says so. Behind one capital none begins a word, so `X-OAuth-Scopes` holds
/// no `auth`.
fn cuts(name: &str) -> [String; 2] {
    let mut cuts = [String::new(), String::new()];
    let (mut small, mut raised) = (false, 0_usize);
    let mut characters = name.chars().peekable();
    while let Some(character) = characters.next() {
        let capital = character.is_ascii_uppercase();
        let opens = characters.peek().is_some_and(char::is_ascii_lowercase);
        let [first, second] = &mut cuts;
        if capital && small {
            first.push('-');
        }
        if capital && (small || raised > 1 && opens) {
            second.push('-');
        }
        small = character.is_ascii_lowercase() || character.is_ascii_digit();
        raised = if capital { raised.saturating_add(1) } else { 0 };
        first.push(character);
        second.push(character);
    }
    cuts.map(|cut| spelled(&cut))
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
/// plain text withheld too. One that holds a URL, such as `Location` or any
/// whose whole value reads as one, or that holds some between other words, as
/// `Link` and `Report-To` do, shows each as a URL is shown ([`SecretText::without_credentials`]), and what does not read as
/// one is withheld. A sub-protocol that carries a credential is withheld by
/// [`shown_protocols`], and of an `Authorization` no more is shown than its
/// scheme, where that is one of [`SCHEMES`].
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
    let (spelled, cuts) = (spelled(name), cuts(name));
    let addressed = |name: &String| ADDRESS_LAST_WORDS.contains(&last_word(name));
    let bare = value.redacted_with(|_| REDACTED);
    match spelled.as_str() {
        name if ADDRESSES.contains(&name) || cuts.iter().any(addressed) => address(&bare),
        "link" => links(&bare).unwrap_or_else(|| REDACTED.to_owned()),
        "refresh" => refresh(&bare),
        "sec-websocket-protocol" => offered.value(&bare),
        _ if cuts.iter().any(|name| authorizes(name)) => authorization(&value.redacted()),
        _ if withholds(name) => masked(name, &value.redacted()),
        _ => {
            let shown = if is_a_url(&bare) {
                address(&bare)
            } else {
                urls_within(&bare)
            };
            Some(shown)
                .filter(|shown| *shown != bare)
                .unwrap_or_else(|| value.redacted())
        }
    }
}

/// `value` of an `Authorization` with its credential withheld, and all of it
/// where it opens with none of [`SCHEMES`]. A marker that stands there stays.
fn authorization(value: &str) -> String {
    let scheme = value.split_once(' ').map(|(scheme, _)| scheme);
    if scheme.is_some_and(is_a_scheme) {
        masked("authorization", value)
    } else if value.is_empty() || is_marker(value) {
        value.to_owned()
    } else {
        REDACTED.to_owned()
    }
}

/// Whether `word` is one of [`SCHEMES`].
fn is_a_scheme(word: &str) -> bool {
    SCHEMES.iter().any(|known| known.eq_ignore_ascii_case(word))
}

/// Whether `value`, of a header that is no `Authorization`, is written as one
/// is: one of [`SCHEMES`], and white space and more after it.
pub(crate) fn opens_with_a_scheme(value: &str) -> bool {
    let mut words = value.split(BLANK).filter(|word| !word.is_empty());
    words.next().is_some_and(is_a_scheme) && words.next().is_some()
}

/// Whether `value` is, whole, a URL, or a path with a query.
fn is_a_url(value: &str) -> bool {
    let schemed = value.split_once("://").is_some_and(|(scheme, _)| {
        scheme.starts_with(|first: char| first.is_ascii_alphabetic())
            && scheme.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
            })
    });
    (schemed || value.starts_with('/') && value.contains('?'))
        && !value.contains(char::is_whitespace)
}

/// `value`, a text, with each URL in it as a URL is shown. What parts one from
/// what is around it is white space, a quote, a `<` or a `>`, none of which a URL
/// holds. A `,` or a `;` may be a part of its query, and goes with it.
fn urls_within(value: &str) -> String {
    let parts =
        |character: char| character.is_whitespace() || matches!(character, '"' | '\'' | '<' | '>');
    let mut shown = String::with_capacity(value.len());
    for piece in value.split_inclusive(parts) {
        let held = piece.trim_end_matches(parts);
        shown.push_str(&word(held));
        shown.push_str(piece.strip_prefix(held).unwrap_or_default());
    }
    shown
}

/// Whether `text`, a word with no `/` in it, would be withheld as the segment
/// of a path.
pub(crate) fn reads_as_key(text: &str) -> bool {
    let path = format!("/{text}");
    path_without_credentials(&path) != path
}

/// The sub-protocols of a WebSocket handshake as they are shown. Some services
/// take a credential as one, since a browser sends no header of its own: after
/// a name that says so, `api-key.<key>`, `token-<token>` or
/// `access_token, <token>`, or as it is. Each such one is withheld, and what names it stays.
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
        if after && !is_a_name(protocol) {
            return REDACTED.to_owned();
        }
        if let Some(held) = held_after_a_name(protocol) {
            let (name, _) = protocol.split_at(held);
            // What stands in front may hold a key of its own.
            let name = if reads_as_key(name) {
                String::new()
            } else {
                without_front(name)
            };
            // A name at its end may still announce the next.
            self.after_a_name = protocol.rsplit(SIGNS).next().is_some_and(announces);
            return format!("{name}{REDACTED}");
        }
        if reads_as_key(protocol) {
            return REDACTED.to_owned();
        }
        self.after_a_name = announces(protocol);
        if self.after_a_name {
            without_front(protocol)
        } else {
            protocol.to_owned()
        }
    }

    /// `value` of a `Sec-WebSocket-Protocol`, a list of the next ones, with each
    /// shown in its place.
    fn value(&mut self, value: &str) -> String {
        value
            .split(',')
            .map(|element| {
                let protocol = element.trim_matches(BLANK);
                element.replacen(protocol, &self.shown(protocol), 1)
            })
            .collect::<Vec<_>>()
            .join(",")
    }
}

/// What stands between the words of a sub-protocol.
const SIGNS: [char; 5] = ['.', ':', '=', '-', '_'];

/// Where in `protocol` the credential begins that a part of it announces, or
/// nothing where none does, or where it announces the next one. Its parts stand
/// between a `.`, a `:` and a `=`, and a word of a part between a `-` and a `_`:
/// `api-key.<key>` and `token-<token>`, while `openai-api-key` and
/// `session-refresh-token` are names to their end.
fn held_after_a_name(protocol: &str) -> Option<usize> {
    let mut starts = 0_usize;
    for part in protocol.split(['.', ':', '=']) {
        let ends = starts.saturating_add(part.len());
        let mut at = starts;
        for word in part.split(['-', '_']) {
            at = at.saturating_add(word.len()).saturating_add(1);
            if announces(word) {
                // Nothing is joined to the last word of a part.
                let named = protocol.get(at..ends).is_none_or(goes_on_as_a_name);
                let next = ends.saturating_add(1);
                return if named {
                    (ends < protocol.len()).then_some(next)
                } else {
                    Some(at)
                };
            }
        }
        starts = ends.saturating_add(1);
    }
    None
}

/// `protocol`, which names a credential, with what stands in front of that name
/// withheld where it may be the credential itself: a `:` or a `=` stands behind it,
/// as in `given:token` and `given:access-token`, or a word of it holds letters and
/// digits, as `hunter2` does, and is no version. `openai-api-key` is shown whole.
fn without_front(protocol: &str) -> String {
    let mut starts = 0_usize;
    for word in protocol.split(SIGNS) {
        if announces(word) {
            break;
        }
        starts = starts.saturating_add(word.len()).saturating_add(1);
    }
    let front = protocol.get(..starts).unwrap_or_default();
    let ends = if front.split(SIGNS).any(is_mixed) {
        // The sign in front of the name stays.
        front.len().checked_sub(1)
    } else {
        front.rfind([':', '='])
    };
    match ends.and_then(|ends| protocol.get(ends..)) {
        Some(rest) => format!("{REDACTED}{rest}"),
        None => protocol.to_owned(),
    }
}

/// Whether `word` holds letters and digits, and is no version, as `v2` is.
fn is_mixed(word: &str) -> bool {
    let number = word.strip_prefix(['v', 'V']).unwrap_or(word);
    number.contains(|character: char| character.is_ascii_digit())
        && number.contains(|character: char| !character.is_ascii_digit())
}

/// Whether `more`, what a `-` or a `_` joins to a word that announces a
/// credential, is a part of its name: such names, of which the last may be of
/// several words.
fn goes_on_as_a_name(more: &str) -> bool {
    let mut rest = more;
    while let Some((word, after)) = rest.split_once(['-', '_']) {
        if !is_a_name(word) {
            break;
        }
        rest = after;
    }
    is_a_name(rest)
}

/// Whether a word of `text` says that a credential follows.
fn announces(text: &str) -> bool {
    names_a_key(text)
        || text
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(is_a_protocol_name)
}

/// Whether `text` is, whole, what announces a credential.
fn is_a_name(text: &str) -> bool {
    is_a_key_name(text) || is_a_protocol_name(text)
}

/// Whether `word` is one of [`PROTOCOL_NAMES`].
fn is_a_protocol_name(word: &str) -> bool {
    PROTOCOL_NAMES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(word))
}

/// `value` of a `Link`, read by RFC 8288, with the target of each link in it
/// and each parameter that holds a URL shown as a URL is, or nothing where it
/// is no list of links: where a credential stands is not told then.
fn links(value: &str) -> Option<String> {
    let mut links = Links::new(value);
    links.read()?;
    Some(links.shown)
}

/// The white space of a header's grammar.
const BLANK: [char; 2] = [' ', '\t'];

/// A `Link` as it is read, from its start to its end and never back: how long
/// that takes grows with its length alone.
struct Links<'v> {
    /// What is not read yet.
    rest: &'v str,
    /// What was read, as it is shown.
    shown: String,
    /// How many bytes were looked at.
    #[cfg(test)]
    looked: usize,
}

impl<'v> Links<'v> {
    fn new(value: &'v str) -> Self {
        Self {
            rest: value,
            shown: String::with_capacity(value.len()),
            #[cfg(test)]
            looked: 0,
        }
    }

    /// Reads every link, or nothing where one is none.
    fn read(&mut self) -> Option<()> {
        loop {
            // An empty element of a list is passed over.
            self.keep(|character| BLANK.contains(&character) || character == ',');
            if self.rest.is_empty() {
                return Some(());
            }
            self.sign('<')?;
            let target = self.run(|character| character != '>');
            self.shown.push_str(&address(target));
            self.sign('>')?;
            self.keep(|character| BLANK.contains(&character));
            while !self.rest.is_empty() && !self.rest.starts_with(',') {
                self.sign(';')?;
                self.keep(|character| BLANK.contains(&character));
                self.parameter()?;
                self.keep(|character| BLANK.contains(&character));
            }
        }
    }

    /// Reads a parameter, or nothing where its quotes do not close. A `;` with
    /// no parameter after it is passed over, and what else stands there is no
    /// link, which whoever reads on finds. A value that is not quoted may hold
    /// any character that ends none.
    fn parameter(&mut self) -> Option<()> {
        let name = self.keep(tchar);
        self.keep(|character| BLANK.contains(&character));
        if name.is_empty() || self.sign('=').is_none() {
            return Some(());
        }
        self.keep(|character| BLANK.contains(&character));
        if self.sign('"').is_none() {
            let held = self.run(|character| !matches!(character, ' ' | '\t' | ';' | ',' | '"'));
            self.shown.push_str(&parameter_value(name, held));
            return Some(());
        }
        // The quote that closes it is the first that no backslash stands in
        // front of.
        let mut escaped = false;
        let held = self.run(|character| {
            let closes = character == '"' && !escaped;
            escaped = character == '\\' && !escaped;
            !closes
        });
        self.shown.push_str(&parameter_value(name, held));
        self.sign('"')
    }

    /// Reads `sign`, which is shown, or nothing where another stands there.
    fn sign(&mut self, sign: char) -> Option<()> {
        self.rest = self.rest.strip_prefix(sign)?;
        self.shown.push(sign);
        Some(())
    }

    /// Reads the characters `holds` takes, which are shown.
    fn keep(&mut self, holds: impl FnMut(char) -> bool) -> &'v str {
        let read = self.run(holds);
        self.shown.push_str(read);
        read
    }

    /// Reads the characters `holds` takes.
    fn run(&mut self, mut holds: impl FnMut(char) -> bool) -> &'v str {
        let ends = self
            .rest
            .find(|character| !holds(character))
            .unwrap_or(self.rest.len());
        let (read, rest) = self.rest.split_at(ends);
        self.rest = rest;
        #[cfg(test)]
        {
            self.looked = self.looked.saturating_add(ends).saturating_add(1);
        }
        read
    }
}

/// `held`, the value of a link's parameter `name`, as it is shown: `anchor` is
/// a URL, and so may each word of another be. One whose name says it is a
/// credential is withheld, and so is one that is written with escapes, by a
/// backslash or as RFC 8187 has it after a `*`, where it would lose something
/// written without them.
fn parameter_value(name: &str, held: &str) -> String {
    if names_a_key(name) {
        return REDACTED.to_owned();
    }
    let extended = name.strip_suffix('*');
    let shown = |held: &str| {
        if extended.unwrap_or(name).eq_ignore_ascii_case("anchor") {
            address(held)
        } else {
            held.split(' ').map(word).collect::<Vec<_>>().join(" ")
        }
    };
    let read = if extended.is_some() {
        decode_text(held).ok()
    } else {
        held.contains('\\').then(|| held.replace('\\', ""))
    };
    match read {
        Some(read) if shown(&read) == read => held.to_owned(),
        None if extended.is_none() => shown(held),
        _ => REDACTED.to_owned(),
    }
}

/// `word` of a text, as a URL is shown where it is one: it holds a `://`, or a
/// query with a parameter in it.
fn word(word: &str) -> String {
    let given = word
        .split_once('?')
        .is_some_and(|(_, query)| query.contains('='));
    if given || word.contains("://") {
        address(word)
    } else {
        word.to_owned()
    }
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
