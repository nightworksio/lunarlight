//! What a name says about the value after it.
//!
//! A word is read by Unicode's classes, a letter, a small letter, a number
//! and white space, as `lunarlight-unicode` has them: the standard
//! library's are of the Unicode of the toolchain, and a twin in another
//! language has to read every word alike.

use lunarlight_unicode::{is_alphabetic, is_alphanumeric, is_lowercase, is_white_space};

/// The words that name a credential itself: a setting called by one is secret,
/// and a path segment after one is the credential it names.
///
/// With [`ACCOUNT_WORDS`] and [`WHOLE_WORDS`] they are the one rule for a
/// setting's name that holds a credential, which [`is_secret`] answers and
/// `lunarlight-redact` reads an application's settings by.
pub const CREDENTIAL_WORDS: &[&str] = &[
    "KEY",
    "PASS",
    "SECRET",
    "TOKEN",
    "PRIVATE",
    "CREDENTIAL",
    "BEARER",
];

/// The words that name the account or the sign-in a credential belongs to: a
/// setting called by one is secret too.
///
/// A path segment after one is not withheld, because a path names accounts and
/// sign-ins by their routes: what follows `/Users/` is an account and what
/// follows `/auth/` is `login`, and withholding either hides the route somebody
/// came to read.
pub const ACCOUNT_WORDS: &[&str] = &["AUTH", "USER", "SESSION", "COOKIE"];

/// Names that are a credential only as a whole word, being too short to look
/// for inside a longer one: a session cookie is called `SID`, and `INSIDE` is
/// not one; PHP calls its own `PHPSESSID`, which holds no word of the lists
/// above. A word of a name is what stands between characters that are no ASCII
/// letter or digit.
pub const WHOLE_WORDS: &[&str] = &["SID", "PHPSESSID"];

/// What the name of a credential ends with, whatever it is for: `DB_PASSWORD`,
/// `githubToken`, `PGPASSWORD`, `RAILS_MASTER_KEY`. An ending and not a word
/// within, so that `max_tokens`, `csrf_token_name` and `API_KEY_FILE` are none.
/// Each is read without its `_`, so `_master_key` is also `MASTER_KEY` whole.
pub const CREDENTIAL_ENDINGS: &[&str] = &[
    "_password",
    "_passwd",
    "_pwd",
    "_wachtwoord",
    "_passphrase",
    "_secret",
    "_token",
    "_api_key",
    "_access_key",
    "_auth_key",
    "_private_key",
    "_secret_key",
    "_signing_key",
    "_session_id",
    "_encryption_key",
    "_master_key",
    "_hmac_key",
    "_license_key",
];

/// The same, where the ending must be a word of its own: `DB_PASS` and
/// `dbPass`, and neither `bypass` nor `compass`.
pub const CREDENTIAL_LAST_WORDS: &[&str] = &["_pass"];

/// Words that name a credential where a path segment holds one whole, beside
/// [`CREDENTIAL_WORDS`] and what a credential's name ends with.
pub const SEGMENT_WORDS: &[&str] = &["PASSCODE", "PASSKEY"];

/// The names of a credential, whole: after a path's segment that names a
/// credential, what is one of these is a name too, and anything else is the
/// credential, though it ends in such a word.
pub const KEY_NAMES: &[&str] = &[
    "access_key",
    "access_token",
    "api_key",
    "api_token",
    "auth_key",
    "auth_token",
    "bearer",
    "bearer_token",
    "client_key",
    "client_secret",
    "credential",
    "csrf_token",
    "device_token",
    "id_token",
    "key",
    "pass",
    "passcode",
    "passkey",
    "passphrase",
    "passwd",
    "password",
    "personal_access_token",
    "private",
    "private_key",
    "pwd",
    "refresh_token",
    "secret",
    "secret_key",
    "session_token",
    "signing_key",
    "token",
    "wachtwoord",
    "webhook_secret",
];

/// The path segments after which forty hexadecimal digits are a commit's hash.
/// Anywhere else they are as likely a token, which several code hosts write so.
pub const COMMIT_WORDS: &[&str] = &[
    "archive",
    "blame",
    "blob",
    "blobs",
    "check-runs",
    "commit",
    "commits",
    "compare",
    "diff",
    "patch",
    "raw",
    "rev",
    "revision",
    "revisions",
    "statuses",
    "tree",
    "trees",
];

/// Headers whose whole value is a credential, whatever it is written in.
///
/// A scheme comes first and the credential second (`Bearer …`, `Basic …`) and a
/// cookie line is a list of pairs, so neither reads as a setting with one value
/// after it. The rest of the line goes, rather than the next word.
pub const SECRET_HEADERS: &[&str] = &[
    "AUTHORIZATION",
    "PROXY-AUTHORIZATION",
    "COOKIE",
    "SET-COOKIE",
];

/// Whether a setting's value must be withheld when configuration is displayed:
/// its name holds one of [`CREDENTIAL_WORDS`] or [`ACCOUNT_WORDS`] anywhere,
/// read without its `_`, `-` and spaces, or one of [`WHOLE_WORDS`] as a word of
/// its own, without regard to case.
///
/// A name is read without what separates its words as `lunarlight-redact` reads
/// a key, so `TO_KEN` is withheld as it is redacted: the two answer alike, and
/// a name cut in two keeps its credential no more than one written whole.
#[must_use]
pub fn is_secret(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    let joined = plain_name(key).to_ascii_uppercase();
    CREDENTIAL_WORDS
        .iter()
        .chain(ACCOUNT_WORDS)
        .any(|marker| joined.contains(marker))
        || upper
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(|word| WHOLE_WORDS.contains(&word))
}

/// `name` as a setting's name or a key is compared: in lower case,
/// without the `_`, `-` and spaces that part its words, so `TO_KEN`,
/// `to-ken` and `token` are one name. [`is_secret`] and
/// `lunarlight-redact` both read a name through it, so a name is withheld
/// exactly where it is redacted.
#[must_use]
pub fn plain_name(name: &str) -> String {
    name.chars()
        .filter(|character| !matches!(character, '_' | '-' | ' '))
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

/// The bytes of [`plain_name`], for a comparison that needs no text of them.
fn plain_bytes(name: &str) -> impl DoubleEndedIterator<Item = u8> {
    name.bytes()
        .filter(|byte| !matches!(byte, b'_' | b'-' | b' '))
        .map(|byte| byte.to_ascii_lowercase())
}

/// Whether a name is a header whose whole value is a credential.
pub(super) fn hides_the_line(name: &str) -> bool {
    SECRET_HEADERS.contains(&name.to_ascii_uppercase().as_str())
}

/// Whether a run of text is written the way a setting is named.
///
/// One word: no whitespace, and nothing in it but the characters names are
/// built from, so `WORKER_API_KEY`, `api_key` and `X-Api-Key` are names and
/// `the indexer refused the key` is not. This is the whole of what separates
/// the two shapes that arrive here, and it is deliberately a question about the
/// *front* of the line rather than about the words in it: a sentence is not
/// made into a name by containing one.
pub(super) fn reads_as_name(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|character| is_alphanumeric(character) || matches!(character, '_' | '-' | '.'))
}

/// Whether a word reads as the name of a field rather than as a word in a
/// sentence.
///
/// The question only prose has to ask. A word in a sentence is letters,
/// capitalised at most at its front: `key`, `Passengers`, `Authentication`. A
/// field's name is spelled like nothing anybody writes in a sentence: it
/// carries a separator (`api_key`, `X-Api-Key`), it shouts (`APIKEY`), or it
/// changes case mid-word (`apiKey`).
///
/// Without this, every clause that happens to end on one of the marker words
/// takes the rest of its sentence with it, and the marker words are ordinary
/// English: a check that says "the indexer refused the key" says it about the
/// key.
pub(super) fn names_a_field(word: &str) -> bool {
    !word
        .char_indices()
        .all(|(at, character)| is_alphabetic(character) && (at == 0 || is_lowercase(character)))
}

/// Whether a name and what follows it read as a setting rather than as the
/// front of a sentence.
///
/// A name spelled like a field is a field wherever it appears. A name spelled
/// like a word (`Unauthorized`, `Authentication`) is one only where what
/// follows is a value rather than a clause, and a clause is several words:
/// English introduces one with a colon, and the marker words are ordinary
/// English.
///
/// Without the second half of this,
/// `Unauthorized: the request was refused by the indexer` comes back with
/// everything after its colon withheld: a sentence eaten by its own first word,
/// and every service that answers `401` writes that word.
///
/// Both halves are load-bearing. A credential is written under a lower-case
/// name often enough (`password: …`, `api_key: …`) that the first alone would
/// print one, and a value with a space in it is a value still, so the second
/// alone would print whatever part of it did not sit next to the separator.
///
/// A name that is, whole, a credential's and is written in small letters is a
/// setting whatever follows it: `password: correct horse battery` is a
/// passphrase, and nobody opens a sentence with a small letter. Capitalised,
/// the same name opens one, as in `Password: the account is locked`, and is
/// read by the words after it.
pub(super) fn reads_as_setting(name: &str, value: &str) -> bool {
    names_a_field(name) || words(value).count() == 1 || is_a_small_key_name(name)
}

/// Whether `name` is, whole, a credential's name and opens with a small letter:
/// of a name that names no field, every letter is small then.
fn is_a_small_key_name(name: &str) -> bool {
    name.chars().next().is_some_and(is_lowercase) && is_a_key_name(name)
}

/// The words of `text`: what stands between its runs of white space.
pub(super) fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(is_white_space).filter(|word| !word.is_empty())
}

/// `text` without the white space at either end.
pub(super) fn trimmed(text: &str) -> &str {
    text.trim_matches(is_white_space)
}

/// Whether a path segment names a credential, so the segment after it is that
/// credential: one of its words does, whole. `/keys/` and `/accessTokens/` do,
/// while `/keyboard/` and `/monkey/` only hold the letters, and what follows
/// them is a route somebody came to read.
#[must_use]
pub fn names_a_key(segment: &str) -> bool {
    segment_words(segment).any(is_credential)
}

/// Whether a path segment holds one of [`CREDENTIAL_WORDS`] anywhere, read as
/// [`is_secret`] reads a name: `rsskey` and `tokenauth` do, and `keyboard` does
/// too.
pub(super) fn holds_a_credential_word(segment: &str) -> bool {
    let joined = plain_name(segment).to_ascii_uppercase();
    CREDENTIAL_WORDS.iter().any(|word| joined.contains(word))
}

/// Whether `text` is, whole, the name of a credential, `access_token` or
/// `API-Keys`, and not a text that holds such a word or ends in one: after a
/// name, `my-secret-9f2` and `hunter2token` are the credential the name
/// announced. A route's placeholder, `{key}`, is a name too.
#[must_use]
pub fn is_a_key_name(text: &str) -> bool {
    let name = text
        .strip_prefix('{')
        .and_then(|name| name.strip_suffix('}'))
        .unwrap_or(text);
    KEY_NAMES.iter().any(|known| {
        let mut left = plain_bytes(name);
        plain_bytes(known).all(|byte| left.next() == Some(byte))
            && matches!((left.next(), left.next()), (None | Some(b's'), None))
    })
}

/// Whether forty hexadecimal digits after `segment` are a commit's hash.
pub(super) fn names_a_commit(segment: &str) -> bool {
    COMMIT_WORDS
        .iter()
        .any(|word| word.eq_ignore_ascii_case(segment))
}

/// Whether `word`, in any case, or the one it is the plural of, is a
/// credential's name or ends with one.
fn is_credential(word: &str) -> bool {
    let names_one = |one: &str| {
        CREDENTIAL_WORDS
            .iter()
            .chain(SEGMENT_WORDS)
            .any(|known| known.eq_ignore_ascii_case(one))
            || CREDENTIAL_ENDINGS.iter().any(|ending| {
                let mut from_its_end = one.bytes().rev();
                plain_bytes(ending).rev().all(|byte| {
                    from_its_end
                        .next()
                        .is_some_and(|own| own.eq_ignore_ascii_case(&byte))
                })
            })
    };
    names_one(word) || word.strip_suffix(['S', 's']).is_some_and(names_one)
}

/// The words of a path segment, each written in one case or with a capital
/// first: what stands between digits, separators and changes of case, so
/// `APIKeys2` is `API` and `Keys`. A letter outside ASCII is part of a word,
/// and has no case here.
pub(super) fn segment_words(segment: &str) -> impl Iterator<Item = &str> {
    let mut rest = segment;
    std::iter::from_fn(move || {
        let at =
            rest.find(|character: char| character.is_ascii_uppercase() || is_small(character))?;
        let (_, from) = rest.split_at(at);
        let raised = run(from, |character| character.is_ascii_uppercase());
        let small = run(from.get(raised..).unwrap_or_default(), is_small);
        let ends = if raised > 1 && small > 0 {
            // The last capital opens the next word.
            raised.saturating_sub(1)
        } else {
            raised.saturating_add(small)
        };
        let (word, after) = from.split_at(ends);
        rest = after;
        Some(word)
    })
}

/// Whether a character of a segment's word is no capital.
fn is_small(character: char) -> bool {
    character.is_ascii_lowercase() || !character.is_ascii()
}

/// The length of what `text` opens with that `holds` takes.
fn run(text: &str, holds: impl Fn(char) -> bool) -> usize {
    text.find(|character| !holds(character))
        .unwrap_or(text.len())
}
