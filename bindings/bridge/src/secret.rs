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

use std::fmt;

use jiff::{SignedDuration, Timestamp};

#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "redact",
    feature = "webhook"
))]
use serde::Deserialize;

#[cfg(any(
    feature = "doctor",
    feature = "egress",
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
use crate::failure::Failure;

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
    /// has a name. The text's own bytes become the value, with no copy
    /// made, so the handle wipes them when it is dropped: the way a binding
    /// holds a text it read from its host.
    #[must_use]
    pub fn of_text(value: String, name: Option<&str>) -> Self {
        Self(lunarlight_secret::Secret::named_if(name, value))
    }

    /// The same secret, which expires `expires` milliseconds after the
    /// Unix epoch, as a host's date gives them. An invalid date's time,
    /// `NaN`, is the last instant there is: a secret is not taken for one
    /// that stopped being good by a date that cannot be read.
    #[must_use]
    pub fn with_expires(self, expires: f64) -> Self {
        Self(self.0.with_expires(instant(expires, Timestamp::MAX)))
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

    /// Whether `other` has the same name, the same value and the same
    /// expiry. The values are compared in time that does not depend on where
    /// they differ, so the time taken says nothing of either.
    #[must_use]
    pub fn same(&self, other: &Self) -> bool {
        self == other
    }

    /// The secret as one held in a text, with its name and when it expires.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where its value is not UTF-8. It
    /// quotes nothing of it.
    #[cfg(any(
        feature = "doctor",
        feature = "egress",
        feature = "redact",
        feature = "session",
        feature = "token",
        feature = "webhook"
    ))]
    pub(crate) fn text(&self) -> Result<lunarlight_secret::Secret<String>, Failure> {
        let value = std::str::from_utf8(self.expose())
            .map_err(|_| Failure::new(Failure::REQUEST, "a secret held in a text is not UTF-8"))?;
        let text = lunarlight_secret::Secret::named_if(self.name(), value);
        Ok(match self.0.expires() {
            Some(expires) => text.with_expires(expires),
            None => text,
        })
    }
}

/// The instant `millis` milliseconds after the Unix epoch, as a host's
/// date gives it, or the first or the last there is where it is before or
/// after every one. An invalid date's time, `NaN`, is `unread`: what is safe
/// depends on what the instant is for.
#[must_use]
pub(crate) fn instant(millis: f64, unread: Timestamp) -> Timestamp {
    if millis.is_nan() {
        return unread;
    }
    SignedDuration::try_from_secs_f64(millis / 1000.0)
        .ok()
        .and_then(|since| Timestamp::UNIX_EPOCH.checked_add(since).ok())
        .unwrap_or(if millis.is_sign_negative() {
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

/// The secrets a host hands beside a request, each the text at its place in
/// `values`, named the name at the same place in `names` where it is given
/// one, held as [`Secret::of_text`] holds a text: each value the binding
/// read is wiped when its handle is dropped.
#[must_use]
pub fn held(values: Vec<String>, names: &[Option<String>]) -> Vec<Secret> {
    values
        .into_iter()
        .enumerate()
        .map(|(place, value)| {
            let name = names.get(place).and_then(Option::as_deref);
            Secret::of_text(value, name)
        })
        .collect()
}

/// `held`, lent to a call, which takes each secret by reference.
#[must_use]
pub fn lent(held: &[Secret]) -> Vec<&Secret> {
    held.iter().collect()
}

/// A text as a request writes one: plain, or its pieces, where a secret is
/// one of them.
#[cfg(any(
    feature = "doctor",
    feature = "egress",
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
        assert_eq!(held(Vec::new(), &[]), Vec::<Secret>::new());
        let one = Secret::of_text("hunter2".to_owned(), Some("TOKEN"));
        assert_eq!(format!("{one:?}"), "[REDACTED:TOKEN]");
        assert_eq!(one.expose(), b"hunter2");
    }

    #[test]
    fn two_secrets_are_the_same_where_their_names_and_values_are() {
        let one = Secret::new(KEY, Some("A"));
        assert!(one.same(&Secret::new(KEY, Some("A"))));
        assert!(!one.same(&Secret::new(b"other", Some("A"))));
        assert!(!one.same(&Secret::new(KEY, Some("B"))));
        assert!(!one.same(&Secret::new(KEY, None)));
    }

    #[cfg(any(
        feature = "doctor",
        feature = "egress",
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
