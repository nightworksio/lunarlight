//! A secret's value, held as a handle: the one way a secret crosses into
//! the bridge.
//!
//! A credential that crossed as text would be in a host's request, a
//! question or a log of either before anything could keep it from being
//! shown. So every operation that takes a secret takes the [`Secret`]s a
//! binding holds as handles, and its JSON names each by its place among
//! them, the first being 0: a value that is a secret whole, such as a key,
//! a token or a value a redactor knows, is written as its place, and a
//! text that may hold one, such as a header's value or a URL, as a plain
//! text or as its pieces, each `{ "plain": "…" }` or
//! `{ "secret": <place> }`. The value leaves only through
//! [`Secret::expose`], so every place it does is found by that name, and a
//! host that holds the handle in place of the bytes holds nothing a
//! printer of its own can show.
//!
//! A credential an operation makes leaves the same way: an [`Answer`]
//! names each by its place among the secrets beside its JSON, and an
//! operation whose answer is the credential alone answers its handle.
//!
//! A binding with no handle of its own, as the wasm module is, holds each
//! secret its host hands over beside the request as one of these for the
//! call, so a request's JSON holds no credential in any binding. It reads
//! each as a text of its own, which [`held`] makes the handle's value
//! without a copy, so the handle wipes the one copy the binding made when
//! it is dropped, and none is left in memory the allocator hands out again.
//!
//! A secret is bytes, as a key that is no text is; its name, which is shown
//! wherever its value would be, is text. A text that holds a secret takes
//! one whose value is UTF-8. When it expires, where it carries that, is no
//! secret, and crosses as a host's date gives it.
//!
//! The hosts a secret is bound to are no secret either, and [`hosts`] and
//! [`host`] read them as text: a binding whose secrets are values of its
//! host's own, which hold their own binding, asks the engine what a list
//! of hosts says and which host a request goes to, so every language takes
//! and refuses the same entries.
//!
//! They cross beside the value ([`Secret::bound_to`]) to every operation that
//! says a host may connect or send. The host sends what it was let send, so
//! the engine is the last that can refuse a secret to a host it is not bound
//! to. The refusal is a [`Failure`] of kind `misdirected`, whose detail is the
//! `reason`, `hostless`, `unlisted` or `plain`, the name of the `secret` and
//! the `host` it would have gone to, each `null` where there is none.

use std::fmt;

use jiff::{SignedDuration, Timestamp};

#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "redact",
    feature = "webhook"
))]
use serde::Deserialize;

use crate::failure::{self, Failure};

/// A secret's value, with the name its configuration gives it where it has
/// one. Its `Debug` writes what its redaction does, and nothing of its
/// value.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(lunarlight_secret::Secret<Vec<u8>>);

impl Secret {
    /// The secret whose value is `value`, named `name` where it has a name:
    /// the name is shown wherever the value would be, so it is never a part
    /// of the secret itself.
    #[must_use]
    pub fn new(value: &[u8], name: Option<&str>) -> Self {
        Self(lunarlight_secret::Secret::named_if(name, value))
    }

    /// The secret whose value is the text `value`, named `name` where it
    /// has a name, held as [`Secret::owned`] holds its bytes.
    #[must_use]
    pub fn of_text(value: String, name: Option<&str>) -> Self {
        Self::owned(value.into_bytes(), name)
    }

    /// The secret whose value is `value`, named `name` where it has a name.
    /// The bytes themselves become the value, with no copy made, so the
    /// handle wipes them when it is dropped: the way a binding holds a
    /// value it read from its host, a text or a key that is no text.
    #[must_use]
    pub fn owned(value: Vec<u8>, name: Option<&str>) -> Self {
        Self(lunarlight_secret::Secret::named_if(name, value))
    }

    /// The same secret, which expires `expires` milliseconds after the
    /// Unix epoch, as a host's date gives them. An invalid date's time,
    /// `NaN`, is the last instant there is: a secret is not taken for one
    /// that stopped being good by a date that cannot be read.
    #[must_use]
    pub fn with_expires(self, expires: f64) -> Self {
        Self(self.0.with_expires(expiry(expires)))
    }

    /// The same secret, which expires as [`Secret::with_expires`] reads
    /// `expires` where it is given one, and as it is where it is not: how
    /// a host that may leave the expiry out hands one over.
    #[must_use]
    pub fn with_expires_if(self, expires: Option<f64>) -> Self {
        match expires {
            Some(expires) => self.with_expires(expires),
            None => self,
        }
    }

    /// The same secret, sent only to `hosts`, over plain `http` too where
    /// `plain`, and only where what it was bound to before lets it go too.
    ///
    /// # Errors
    ///
    /// As [`hosts`].
    pub fn bound_to<S: AsRef<str>>(self, hosts: &[S], plain: bool) -> Result<Self, Failure> {
        let hosts = bound(hosts)?;
        let bound = if plain { hosts.over_plain() } else { hosts };
        Ok(Self(self.0.bound_to(bound)))
    }

    /// The same secret, bound to the hosts the JSON list of texts at `hosts`
    /// writes, as [`bound_to`](Self::bound_to) binds it: how a binding that
    /// hands a list over as one text does.
    ///
    /// # Errors
    ///
    /// As [`listed`].
    pub fn bound_to_listed(self, hosts: &str, plain: bool) -> Result<Self, Failure> {
        let given: Vec<String> = failure::read(hosts)?;
        self.bound_to(&given, plain)
    }

    /// The hosts it is bound to, in the order [`hosts`] lists
    /// them, and whether it goes to them over plain `http` too, where it is
    /// bound to any.
    #[must_use]
    pub fn bound(&self) -> Option<(Vec<String>, bool)> {
        self.0.bound().map(|bound| {
            let hosts = bound.hosts().map(ToString::to_string).collect();
            (hosts, bound.takes_plain())
        })
    }

    /// What [`bound`](Self::bound) answers, as JSON, `{ "hosts", "plain" }`:
    /// for a binding that hands it back as one text.
    #[must_use]
    pub fn bound_written(&self) -> Option<String> {
        let (hosts, plain) = self.bound()?;
        Some(failure::written(
            &serde_json::json!({ "hosts": hosts, "plain": plain }),
        ))
    }

    /// The whole of `text` as one secret, in bytes, as
    /// [`SecretText::derived`](lunarlight_secret::SecretText::derived) names
    /// it and binds it.
    #[cfg(feature = "trace")]
    pub(crate) fn of_whole(text: &lunarlight_secret::SecretText) -> Self {
        Self(text.derived(text.expose().as_bytes()))
    }

    /// The crate's own, for what keeps its name and its hosts.
    #[cfg(feature = "egress")]
    pub(crate) const fn held(&self) -> &lunarlight_secret::Secret<Vec<u8>> {
        &self.0
    }

    /// What the configuration calls it, where it has a name.
    #[must_use]
    pub fn name(&self) -> Option<&str> {
        self.0.name()
    }

    /// The value, for the code that sends it and nothing else: whatever is
    /// done with what it answers, writing it to a log included, is done by
    /// a caller that wrote `expose`.
    #[must_use]
    pub fn expose(&self) -> &[u8] {
        self.0.expose()
    }

    /// How it is shown wherever its value would be: `[REDACTED:NAME]`, or
    /// `[REDACTED]` where it has no name.
    #[must_use]
    pub fn redacted(&self) -> String {
        self.0.redacted()
    }

    /// Whether `other` has the same name, the same value, the same expiry and
    /// the same hosts. The values are compared in time that does not depend on where
    /// they differ, so the time taken says nothing of either.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self == other
    }

    /// The secret as one held in a text, with its name, its hosts and when it
    /// expires.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where its value is not UTF-8. It
    /// quotes nothing of it.
    #[cfg(any(
        feature = "doctor",
        feature = "egress",
        feature = "hls",
        feature = "openid",
        feature = "redact",
        feature = "session",
        feature = "token",
        feature = "webhook"
    ))]
    pub(crate) fn text(&self) -> Result<lunarlight_secret::Secret<String>, Failure> {
        let text: lunarlight_secret::Secret<String> = self.0.derived(self.as_text()?);
        Ok(match self.0.expires() {
            Some(expires) => text.with_expires(expires),
            None => text,
        })
    }

    /// A secret of `value`, made from this one: under its name, bound to
    /// its hosts and expiring when it does, so what is made of a secret,
    /// such as a spelling of it, goes where the secret may, for as long as
    /// it may, and nowhere else.
    #[cfg(feature = "redact")]
    pub(crate) fn derived(&self, value: impl Into<Vec<u8>>) -> Self {
        let derived: lunarlight_secret::Secret<Vec<u8>> = self.0.derived(value.into());
        Self(match self.0.expires() {
            Some(expires) => derived.with_expires(expires),
            None => derived,
        })
    }

    /// When it expires, where it does: for a test of what is made from it.
    #[cfg(all(test, feature = "redact"))]
    pub(crate) fn expires(&self) -> Option<Timestamp> {
        self.0.expires()
    }

    /// Its value, read as the text it holds.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where its value is not UTF-8. It
    /// quotes nothing of it.
    #[cfg(any(
        feature = "doctor",
        feature = "egress",
        feature = "hls",
        feature = "openid",
        feature = "redact",
        feature = "session",
        feature = "token",
        feature = "webhook"
    ))]
    pub(crate) fn as_text(&self) -> Result<&str, Failure> {
        std::str::from_utf8(self.expose())
            .map_err(|_| Failure::new(Failure::REQUEST, "a secret held in a text is not UTF-8"))
    }
}

/// What an operation answers that holds a credential it made: its JSON,
/// which names each secret by its place among [`secrets`](Self::secrets),
/// the first being 0, as `{ "secret": n }`, the way a request names those
/// it is handed. A token or a code minted, a session's id drawn, or a value
/// a redactor took out leaves as a handle, so no credential is written into
/// an answer's JSON, and the one copy of it is wiped when the handle that
/// holds it is dropped.
#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    json: String,
    secrets: Vec<Secret>,
}

#[cfg(any(feature = "redact", feature = "session", feature = "token"))]
impl Answer {
    /// The answer `json` writes, the secrets it names by their place in
    /// `secrets`.
    #[cfg(any(feature = "session", feature = "token"))]
    pub(crate) fn of(json: &serde_json::Value, secrets: Vec<Secret>) -> Self {
        Self {
            json: failure::written(json),
            secrets,
        }
    }

    /// Its JSON, which holds no credential.
    #[must_use]
    pub fn json(&self) -> &str {
        &self.json
    }

    /// The secrets its JSON names, each at its place.
    #[must_use]
    pub fn secrets(&self) -> &[Secret] {
        &self.secrets
    }

    /// Its JSON and its secrets, for a binding that hands each over on its
    /// own.
    #[must_use]
    pub fn into_parts(self) -> (String, Vec<Secret>) {
        (self.json, self.secrets)
    }
}

/// A secret of the crate's, whole: for a binding whose secrets are the crate's
/// own, so that its name, its expiry and its hosts all cross.
impl From<lunarlight_secret::Secret<Vec<u8>>> for Secret {
    fn from(secret: lunarlight_secret::Secret<Vec<u8>>) -> Self {
        Self(secret)
    }
}

/// The secret as the crate's, whole.
impl From<Secret> for lunarlight_secret::Secret<Vec<u8>> {
    fn from(secret: Secret) -> Self {
        secret.0
    }
}

/// The instant `millis` milliseconds after the Unix epoch, as a host's
/// date gives it, or none where a timestamp holds no such instant: before
/// the first there is, past the last, or an invalid date's `NaN`.
#[must_use]
pub(crate) fn instant(millis: f64) -> Option<Timestamp> {
    SignedDuration::try_from_secs_f64(millis / 1000.0)
        .ok()
        .and_then(|since| Timestamp::UNIX_EPOCH.checked_add(since).ok())
}

/// The instant `millis` names as an expiry: one before the first instant
/// there is has passed, and one past the last never comes. `NaN` never comes
/// either, as a secret is not taken for one that stopped being good by a
/// date that cannot be read.
#[must_use]
pub(crate) fn expiry(millis: f64) -> Timestamp {
    instant(millis).unwrap_or(if millis < 0.0 {
        Timestamp::MIN
    } else {
        Timestamp::MAX
    })
}

/// The redaction, as the secret's own `Debug` writes it.
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, f)
    }
}

/// The secrets a host hands beside a request, each the value at its place
/// in `values`, a text or bytes, named the name at the same place in
/// `names` where it is given one, held as [`Secret::owned`] holds its
/// bytes: each value the binding read is wiped when its handle is dropped.
#[must_use]
pub fn held<V: Into<Vec<u8>>>(values: Vec<V>, names: &[Option<String>]) -> Vec<Secret> {
    values
        .into_iter()
        .enumerate()
        .map(|(place, value)| {
            let name = names.get(place).and_then(Option::as_deref);
            Secret::owned(value.into(), name)
        })
        .collect()
}

/// `held`, lent to a call, which takes each secret by reference.
#[must_use]
pub fn lent(held: &[Secret]) -> Vec<&Secret> {
    held.iter().collect()
}

/// The hosts a secret is bound to, `hosts` as they are written, each once
/// in the form it is matched in, in the order `lunarlight_secret::Bound`
/// lists them: the names, then the addresses.
///
/// # Errors
///
/// A [`Failure`] of kind `not_a_host` where an entry is no host on its
/// own, whose detail says where the entry stands as `place`, the first
/// being 1, the name of its fault as `reason`, and the byte of the entry
/// the fault is at as `at`. Its message says the same and nothing of the
/// entry, which may be a URL that carries a credential.
pub fn hosts<S: AsRef<str>>(hosts: &[S]) -> Result<Vec<String>, Failure> {
    Ok(bound(hosts)?.hosts().map(ToString::to_string).collect())
}

/// `hosts` as what a secret is bound to, refused as [`hosts`] says.
fn bound<S: AsRef<str>>(hosts: &[S]) -> Result<lunarlight_secret::Bound, Failure> {
    lunarlight_secret::Bound::new(hosts).map_err(|error| {
        Failure::new(error.kind(), error)
            .said_by(&error)
            .with("place", error.place())
            .with("reason", error.reason().name())
            .with("at", error.at())
    })
}

/// The failure of a secret that would go where it may not: its kind is
/// `misdirected`, and it names the secret and the host and never the value.
#[cfg(any(feature = "egress", feature = "trace"))]
pub(crate) fn misdirected(refusal: &lunarlight_secret::Misdirected) -> Failure {
    Failure::new("misdirected", refusal)
        .said_by(refusal)
        .with("reason", refusal.kind())
        .with("secret", refusal.secret())
        .with("host", refusal.host())
}

/// The hosts the JSON list of texts at `hosts` writes, as [`hosts`] reads
/// them, as a JSON list: how a binding that hands a list over as one text
/// asks.
///
/// # Errors
///
/// As [`hosts`], and a [`Failure`] of kind `request` where `hosts` is not
/// a JSON list of texts.
pub fn listed(hosts: &str) -> Result<String, Failure> {
    let given: Vec<String> = failure::read(hosts)?;
    Ok(failure::written(&self::hosts(&given)?))
}

/// The host `text` names, in the form it is matched in, as the host of a
/// request's URL is read before a bound secret is sent to it. Nothing
/// where `text` is written neither as a host name nor as an address is: a
/// host on no list, which a bound secret does not go to.
#[must_use]
pub fn host(text: &str) -> Option<String> {
    let read = lunarlight_secret::Host::read(text).ok()?;
    Some(read.to_string())
}

/// A text as a request writes one: plain, or its pieces, where a secret is
/// one of them.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "redact",
    feature = "webhook"
))]
#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Written {
    /// Plain text, all of it.
    Plain(String),
    /// Its pieces, in order.
    Pieces(Vec<Piece>),
}

/// One piece of a text: plain, or the secret at a place among those the
/// call is handed.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "redact",
    feature = "webhook"
))]
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(crate) enum Piece {
    /// Plain text.
    Plain(String),
    /// The secret at this place, the first being 0.
    Secret(usize),
}

/// The text `written` writes, each secret it names taken from `secrets`.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where a piece names a place `secrets`
/// has no secret at, or a secret whose value is not UTF-8.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "redact",
    feature = "webhook"
))]
pub(crate) fn text(
    written: Written,
    secrets: &[&Secret],
) -> Result<lunarlight_secret::SecretText, Failure> {
    use lunarlight_secret::SecretText;
    let pieces = match written {
        Written::Plain(text) => return Ok(SecretText::plain(text)),
        Written::Pieces(pieces) => pieces,
    };
    pieces
        .into_iter()
        .try_fold(SecretText::default(), |text, piece| match piece {
            Piece::Plain(plain) => Ok(text.and(plain)),
            Piece::Secret(place) => Ok(text.and_secret(whole(secrets, place)?)),
        })
}

/// The secret at `place` among `secrets`, which a request names.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the call was handed none there.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
pub(crate) fn handed<'a>(secrets: &[&'a Secret], place: usize) -> Result<&'a Secret, Failure> {
    secrets.get(place).copied().ok_or_else(|| {
        Failure::new(
            Failure::REQUEST,
            format_args!("the request names the secret at {place}, which the call was not handed"),
        )
    })
}

/// The text of the secret at `place` among `secrets`, with its name: a
/// value a request names whole, such as a key or a token.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where the call was handed none there,
/// or its value is not UTF-8.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "hls",
    feature = "openid",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
pub(crate) fn whole(
    secrets: &[&Secret],
    place: usize,
) -> Result<lunarlight_secret::Secret<String>, Failure> {
    handed(secrets, place)?.text()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &[u8] = b"hunter2-hunter2";

    #[test]
    fn a_secret_is_shown_as_its_redaction_and_leaves_only_through_expose() {
        let named = Secret::new(KEY, Some("DATABASE"));
        assert_eq!(named.name(), Some("DATABASE"));
        assert_eq!(named.redacted(), "[REDACTED:DATABASE]");
        assert_eq!(format!("{named:?}"), "[REDACTED:DATABASE]");
        assert_eq!(named.expose(), KEY);
        let bytes = Secret::new(&[0, 0xff], None);
        assert_eq!(bytes.name(), None);
        assert_eq!(bytes.redacted(), "[REDACTED]");
        assert_eq!(format!("{bytes:?}"), "[REDACTED]");
        assert_eq!(bytes.expose(), [0, 0xff]);
    }

    #[test]
    fn the_texts_a_host_hands_are_held_each_under_the_name_at_its_place() {
        let texts = vec!["hunter2".to_owned(), "second".to_owned()];
        let kept = held(texts, &[Some("TOKEN".to_owned())]);
        let handed = lent(&kept);
        assert_eq!(handed.len(), 2);
        assert!(handed[0].same(&Secret::new(b"hunter2", Some("TOKEN"))));
        assert!(handed[1].same(&Secret::new(b"second", None)));
        assert_eq!(held(Vec::<Vec<u8>>::new(), &[]), Vec::<Secret>::new());
        let keys = held(vec![vec![0, 0xff]], &[]);
        assert!(keys[0].same(&Secret::new(&[0, 0xff], None)));
        let one = Secret::of_text("hunter2".to_owned(), Some("TOKEN"));
        assert_eq!(format!("{one:?}"), "[REDACTED:TOKEN]");
        assert_eq!(one.expose(), b"hunter2");
    }

    #[cfg(any(feature = "session", feature = "token"))]
    #[test]
    fn an_answer_hands_over_its_json_and_each_secret_at_its_place() {
        let made = [b"one".as_slice(), b"two"].map(|value| Secret::new(value, None));
        let answer = Answer::of(&serde_json::json!({ "secret": 1 }), made.to_vec());
        let (json, secrets) = answer.into_parts();
        assert_eq!(json, r#"{"secret":1}"#);
        assert_eq!(secrets.len(), 2);
        assert!(
            secrets
                .iter()
                .zip(&made)
                .all(|(one, other)| one.same(other))
        );
    }

    #[test]
    fn two_secrets_are_the_same_where_their_names_and_values_are() {
        let one = Secret::new(KEY, Some("A"));
        assert!(one.same(&Secret::new(KEY, Some("A"))));
        assert!(!one.same(&Secret::new(b"other", Some("A"))));
        assert!(!one.same(&Secret::new(KEY, Some("B"))));
        assert!(!one.same(&Secret::new(KEY, None)));
    }

    #[test]
    fn a_secret_carries_the_hosts_it_is_bound_to_and_is_narrowed_by_more() {
        let key = || Secret::new(KEY, Some("API_KEY"));
        let here = key()
            .bound_to(&["API.example", "cdn.example"], true)
            .unwrap();
        assert!(!here.same(&key()), "its hosts are a part of it");
        let listed = key().bound_to_listed(r#"["cdn.example", "api.example"]"#, true);
        assert!(here.same(&listed.unwrap()));
        let goes = |secret: &Secret, host: &str, secure: bool| {
            secret.0.misdirected(Some(host), secure).is_none()
        };
        assert!(goes(&here, "api.example", false));
        assert!(!goes(&here, "evil.example", true));
        let narrowed = here
            .bound_to(&["api.example", "evil.example"], false)
            .unwrap();
        assert!(goes(&narrowed, "api.example", true));
        assert!(!goes(&narrowed, "api.example", false));
        assert!(!goes(&narrowed, "cdn.example", true));
        assert!(!goes(&narrowed, "evil.example", true));

        let refused = key()
            .bound_to(&["https://u:p@a.example"], false)
            .unwrap_err();
        assert_eq!(refused.kind, "not_a_host");
        assert_eq!(
            key().bound_to_listed("{}", false).unwrap_err().kind,
            "request"
        );
        let whole = lunarlight_secret::Secret::named("API_KEY", KEY);
        assert!(Secret::from(whole.clone()).same(&key()));
        assert_eq!(lunarlight_secret::Secret::from(key()), whole);
    }

    #[test]
    fn a_secret_says_the_hosts_it_is_bound_to_and_nothing_where_it_is_not() {
        let key = Secret::new(KEY, Some("API_KEY"));
        assert_eq!((key.bound(), key.bound_written()), (None, None));
        let nowhere = key.clone().bound_to::<&str>(&[], false).unwrap();
        assert_eq!(nowhere.bound(), Some((Vec::new(), false)));
        let here = key.bound_to(&["cdn.example", "API.example"], true).unwrap();
        assert_eq!(
            here.bound_written().unwrap(),
            r#"{"hosts":["api.example","cdn.example"],"plain":true}"#
        );
    }

    #[test]
    fn the_hosts_a_secret_is_bound_to_are_read_each_once_in_their_order() {
        let written = [
            "cdn.example.",
            "192.88.99.10",
            "API.example",
            "api.example",
            "[2000:0::7]",
            "10.0.0.1",
        ];
        assert_eq!(
            hosts(&written).unwrap(),
            [
                "api.example",
                "cdn.example",
                "10.0.0.1",
                "192.88.99.10",
                "[2000::7]"
            ]
        );
        assert_eq!(hosts::<String>(&[]).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_list_of_hosts_written_as_json_is_read_as_the_list_is() {
        assert_eq!(
            listed(r#"["cdn.example.", "API.example", "[2000:0::7]"]"#).unwrap(),
            r#"["api.example","cdn.example","[2000::7]"]"#
        );
        assert_eq!(listed("[]").unwrap(), "[]");
        let refused = listed(r#"["api.example", "a..b"]"#).unwrap_err();
        assert_eq!(refused.kind, "not_a_host");
        assert_eq!(refused.detail["place"], 2);
        assert_eq!(refused.detail["reason"], "empty_label");
        for unread in ["", "{}", r#""api.example""#, r#"["api.example", 7]"#] {
            assert_eq!(listed(unread).unwrap_err().kind, "request", "{unread}");
        }
    }

    #[test]
    fn an_entry_that_is_no_host_is_refused_by_its_place_and_never_quoted() {
        let refused = hosts(&["api.example", "https://user:hunter2@api.example"]).unwrap_err();
        assert_eq!(refused.kind, "not_a_host");
        assert_eq!(
            refused.detail,
            serde_json::json!({ "place": 2, "reason": "character", "at": 5 })
                .as_object()
                .unwrap()
                .clone()
        );
        assert!(
            refused
                .message
                .starts_with("host number 2 a secret is bound to is not a name or an address"),
            "{}",
            refused.message
        );
        assert!(
            refused.message.ends_with(", at byte 5"),
            "{}",
            refused.message
        );
        assert!(!refused.json().contains("hunter2"));
        let unreached = hosts(&["xn--a.example"]).unwrap_err();
        assert_eq!(unreached.detail["reason"], "unreached");
        assert_eq!(unreached.detail["place"], 1);
        assert_eq!(hosts(&["127.1"]).unwrap_err().detail["reason"], "address");
    }

    #[test]
    fn a_host_is_read_into_the_form_it_is_matched_in_or_is_none() {
        assert_eq!(host("API.Example.").as_deref(), Some("api.example"));
        assert_eq!(host("192.88.99.10").as_deref(), Some("192.88.99.10"));
        assert_eq!(host("[2000:0:0:0:0:0:0:7]").as_deref(), Some("[2000::7]"));
        assert_eq!(host("2000::A").as_deref(), Some("[2000::a]"));
        for none in [
            "",
            "127.1",
            "api.example:443",
            "a_b.example",
            "xn--a.example",
        ] {
            assert_eq!(host(none), None, "{none}");
        }
    }

    #[cfg(any(
        feature = "doctor",
        feature = "egress",
        feature = "hls",
        feature = "redact",
        feature = "webhook"
    ))]
    #[test]
    fn a_text_takes_each_secret_it_names_by_its_place() {
        let read =
            |json: &str, secrets: &[&Secret]| text(serde_json::from_str(json).unwrap(), secrets);
        let named = Secret::new(KEY, Some("TOKEN"));
        let unnamed = Secret::new(b"second-secret", None);
        let plain = read(r#""Bearer x""#, &[]).unwrap();
        assert_eq!(plain.redacted(), "Bearer x");
        assert!(!plain.holds_secret());
        let pieces = r#"[{ "plain": "Bearer " }, { "secret": 1 }, { "secret": 0 }]"#;
        let held = read(pieces, &[&named, &unnamed]).unwrap();
        assert_eq!(held.redacted(), "Bearer [REDACTED][REDACTED:TOKEN]");
        let exposed = held.expose();
        assert_eq!(exposed.as_str(), "Bearer second-secrethunter2-hunter2");
        let beyond = read(r#"[{ "secret": 2 }]"#, &[&named, &unnamed]).unwrap_err();
        assert_eq!(
            (beyond.kind, beyond.message.as_str()),
            (
                "request",
                "the request names the secret at 2, which the call was not handed"
            )
        );
        let bytes = Secret::new(&[0xff], None);
        let unread = read(r#"[{ "secret": 0 }]"#, &[&bytes]).unwrap_err();
        assert_eq!(unread.message, "a secret held in a text is not UTF-8");
        assert!(serde_json::from_str::<Written>(r#"[{ "plain": "a", "secret": 0 }]"#).is_err());
        let key = whole(&[&unnamed, &named], 1).unwrap();
        assert_eq!(
            (key.expose().as_str(), key.name()),
            ("hunter2-hunter2", Some("TOKEN"))
        );
        assert!(handed(&[&named], 0).unwrap().same(&named));
        assert_eq!(whole(&[], 0).unwrap_err().kind, "request");
    }
}
