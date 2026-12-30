//! A text that may carry secrets, kept in pieces so the secret ones are never
//! shown.

use std::cmp::{Reverse, min_by_key};
use std::fmt;

use serde::{Serialize, Serializer};
use zeroize::{Zeroize, Zeroizing};

use crate::bound::{Bound, Carried};
use crate::secret::{REDACTED, Secret};
use crate::withheld::Withholder;

/// One piece of a [`SecretText`]: plain, or a secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    /// Plain text.
    Plain(String),
    /// A secret, redacted wherever the text is shown.
    Secret(Secret<String>),
}

/// A text that may carry secrets: a URL or a header value.
///
/// It is kept as its pieces rather than as one string, so showing it never
/// has to find the secret in it again: `Bot ` stays readable and the token
/// after it is redacted, with nothing guessed. Its `Debug`, its `Display` and
/// its `Serialize` write the redacted text, and the text with its values
/// leaves only through [`SecretText::expose`].
#[derive(Clone, PartialEq, Eq, Default)]
pub struct SecretText(Vec<Segment>);

impl SecretText {
    /// The plain text `text`.
    #[must_use]
    pub fn plain(text: impl Into<String>) -> Self {
        Self(vec![Segment::Plain(text.into())])
    }

    /// The secret `secret`, alone.
    #[must_use]
    pub fn secret(secret: Secret<String>) -> Self {
        Self(vec![Segment::Secret(secret)])
    }

    /// `text`, alone: a secret where `secret` says it is one, and plain
    /// where it does not. A value written from several, a header's lines
    /// joined or a parameter read out of one, is a secret where any of
    /// them is.
    #[must_use]
    pub fn secret_if(text: impl Into<String>, secret: bool) -> Self {
        if secret {
            Self::secret(Secret::new(text))
        } else {
            Self::plain(text)
        }
    }

    /// The text followed by the plain `text`.
    #[must_use]
    pub fn and(mut self, text: impl Into<String>) -> Self {
        self.0.push(Segment::Plain(text.into()));
        self
    }

    /// The text followed by `secret`.
    #[must_use]
    pub fn and_secret(mut self, secret: Secret<String>) -> Self {
        self.0.push(Segment::Secret(secret));
        self
    }

    /// The text with every secret's value, for the adapter that sends it.
    ///
    /// The text is zeroed when it is dropped, as each secret in it is. It is
    /// built in a buffer of its whole length, so no shorter copy of it is
    /// left behind by a buffer that grew.
    ///
    /// What it answers is plain text, held to no host: a bound secret in
    /// the text has left its binding where the text is exposed by hand, as
    /// [`Secret::expose`] says.
    #[must_use]
    pub fn expose(&self) -> Zeroizing<String> {
        let pieces = || {
            self.0.iter().map(|segment| match segment {
                Segment::Plain(text) => text.as_str(),
                Segment::Secret(secret) => secret.expose().as_str(),
            })
        };
        let mut text = Zeroizing::new(String::with_capacity(pieces().map(str::len).sum()));
        for piece in pieces() {
            text.push_str(piece);
        }
        text
    }

    /// The text with every secret redacted.
    #[must_use]
    pub fn redacted(&self) -> String {
        self.to_string()
    }

    /// The text with what `stand_in` answers for each secret written in its
    /// place, and every plain piece as it is.
    ///
    /// [`SecretText::redacted`] writes each secret as it redacts itself, by
    /// its name where it has one. A text shown where a name would mislead,
    /// or where nothing of a secret may stand, writes its own stand-in: the
    /// bare marker, or nothing at all. Whatever `stand_in` answers is
    /// written, so one that hands back a secret's value writes it, and says
    /// so with the `expose` it calls.
    #[must_use]
    pub fn redacted_with<S: AsRef<str>>(
        &self,
        mut stand_in: impl FnMut(&Secret<String>) -> S,
    ) -> String {
        let mut text = String::new();
        for segment in &self.0 {
            match segment {
                Segment::Plain(plain) => text.push_str(plain),
                Segment::Secret(secret) => text.push_str(stand_in(secret).as_ref()),
            }
        }
        text
    }

    /// The text of a URL as a log or an error shows it: each secret as the
    /// bare marker, and then every place a URL can carry a credential in
    /// withheld, as [`without_credentials`] withholds them. The
    /// whole query goes, the login in front of the host, a fragment of
    /// parameters and a path segment that is a key.
    ///
    /// A piece is plain because the caller called it so, and a URL is where
    /// a credential is called so by mistake: `?token=` arrives in a setting
    /// or in another service's answer. So a type that holds a URL shows it
    /// by this, and [`redacted`](Self::redacted), which writes every plain
    /// piece as it is, is for a text that is no URL.
    ///
    /// No secret is written by its name: one such as `API_TOKEN` standing in
    /// a path would read as announcing the segment after it, and that would
    /// be withheld too.
    ///
    /// The text is read as a URL whatever it looks like, so one without its
    /// scheme, such as `//host/path`, a path alone or a setting written
    /// wrongly, loses the same places.
    ///
    /// [`without_credentials`]: crate::withheld::without_credentials
    ///
    /// ```
    /// use lunarlight_secret::{Secret, SecretText};
    ///
    /// let hook: Secret<String> = Secret::named("HOOK", "hunter2");
    /// let url = SecretText::plain("https://api.example/hooks/")
    ///     .and_secret(hook)
    ///     .and("?token=given-as-plain-text");
    /// assert_eq!(
    ///     url.without_credentials(),
    ///     "https://api.example/hooks/[REDACTED]?[REDACTED]"
    /// );
    /// ```
    #[must_use]
    pub fn without_credentials(&self) -> String {
        Withholder::default().url_without_credentials(&self.redacted_with(|_| REDACTED))
    }

    /// The pieces of the text.
    #[must_use]
    pub fn segments(&self) -> &[Segment] {
        &self.0
    }

    /// The secrets of the text, in their order.
    pub fn secrets(&self) -> impl Iterator<Item = &Secret<String>> {
        self.0.iter().filter_map(|segment| match segment {
            Segment::Secret(secret) => Some(secret),
            Segment::Plain(_) => None,
        })
    }

    /// The bound secrets of the text, each by its name and its hosts
    /// alone, in their order: what a request keeps of a text it writes out
    /// as bytes, so that the bytes are held to where their secrets may go.
    pub fn carried(&self) -> impl Iterator<Item = Carried> + '_ {
        self.secrets().filter_map(Secret::carried)
    }

    /// Where the whole text may be sent: what every bound secret in it
    /// lets through, [narrowed](Bound::narrowed) to what all of them do.
    /// Nothing where none of its secrets is bound, and the text may go
    /// anywhere.
    ///
    /// It is the binding of a secret made from the whole text, as
    /// [`whole`](Self::whole) and [`derived`](Self::derived) make one.
    #[must_use]
    pub fn bound(&self) -> Option<Bound> {
        self.secrets()
            .filter_map(Secret::bound)
            .cloned()
            .reduce(|held, next| held.narrowed(&next))
    }

    /// The whole text as one secret: its plain pieces and the values of its
    /// secrets, under the name and held to the hosts that
    /// [`derived`](Self::derived) gives what is made from it.
    ///
    /// It is for a text no part of which may be shown, such as an address
    /// whose path is a credential too.
    ///
    /// ```
    /// use lunarlight_secret::{Secret, SecretText};
    ///
    /// let token: Secret<String> = Secret::named("HOOK", "hunter2");
    /// let url = SecretText::plain("https://api.example/")
    ///     .and_secret(token.only_to(["api.example"])?);
    /// let whole = url.whole();
    /// assert_eq!(whole.expose(), "https://api.example/hunter2");
    /// assert_eq!(whole.redacted(), "[REDACTED:HOOK]");
    /// assert_eq!(whole.bound(), url.bound().as_ref());
    /// # Ok::<(), lunarlight_secret::BoundError>(())
    /// ```
    #[must_use]
    pub fn whole(&self) -> Secret<String> {
        self.derived(self.expose().as_str())
    }

    /// A secret whose value is `value`, made from the whole text: a URL
    /// spelled again, or its bytes. It is held to the hosts every bound
    /// secret of the text may go to, so what is made from the text goes
    /// where the text may ([`bound`](Self::bound)) and nowhere else.
    ///
    /// It keeps the name of the one bound secret of the text, so that a
    /// refusal still says which secret it is, and where none is bound the
    /// name of the one secret. Of several, no one name is the right one, and
    /// it has none. When a secret of the text expires is not kept, as
    /// [`Secret::derived`] does not keep it.
    #[must_use]
    pub fn derived<U: Zeroize>(&self, value: impl Into<U>) -> Secret<U> {
        let bound = self.bound();
        let mut naming = self
            .secrets()
            .filter(|secret| bound.is_none() || secret.bound().is_some());
        let name = match (naming.next(), naming.next()) {
            (Some(only), None) => only.name(),
            _ => None,
        };
        let made = Secret::named_if(name, value);
        match bound {
            Some(bound) => made.bound_to(bound),
            None => made,
        }
    }

    /// Whether any piece of the text is a secret, whatever its value.
    ///
    /// It is what a guard asks before a text leaves in clear, and what
    /// decides whether a text made from this one is held as a secret too.
    /// An empty secret is a secret all the same: what it is was the
    /// caller's to say.
    #[must_use]
    pub fn holds_secret(&self) -> bool {
        self.secrets().next().is_some()
    }
}

/// `text` with the value of each of `secrets` replaced by what `stand_in`
/// answers for it, wherever it stands.
///
/// It is for a text that was never held in pieces, such as a client's
/// account of a failure that quotes the URL it failed on, or a recording of
/// what was sent: the secrets known to be in it are found again by their
/// values. A secret whose value is empty stands everywhere and in nothing,
/// and is passed over.
///
/// Where values overlap in the text, two secrets or one secret twice, the
/// run they cover together is taken out whole as one stand-in, so no end of
/// either is left in clear. It is the stand-in of the longest of them,
/// counted in bytes, so a secret that holds another is named as itself; of
/// two as long, the one handed over first. Values that only touch are each
/// taken out on their own.
///
/// The text is read once, and what `stand_in` answers is written as it is
/// and never read again: a value that stands in a stand-in, such as `E` in
/// `[REDACTED]`, is not taken out of it. Nothing but the answer holds the
/// text as it is read, so no copy with a value still in it is left behind.
#[must_use]
pub fn without_secrets<'s, S: AsRef<str>>(
    text: &str,
    secrets: impl IntoIterator<Item = &'s Secret<String>>,
    mut stand_in: impl FnMut(&Secret<String>) -> S,
) -> String {
    let mut secrets: Vec<&Secret<String>> = secrets
        .into_iter()
        .filter(|secret| !secret.expose().is_empty())
        .collect();
    secrets.sort_by_key(|secret| Reverse(secret.expose().len()));
    let mut said = String::with_capacity(text.len());
    // The run being taken out: how much of the text is left after it, and
    // the place in `secrets` of the one it stands in for, with that secret.
    let mut open: Option<(usize, usize, &Secret<String>)> = None;
    let mut chars = text.chars();
    loop {
        let rest = chars.as_str();
        if let Some((after, _, secret)) = open
            && rest.len() == after
        {
            said.push_str(stand_in(secret).as_ref());
            open = None;
        }
        let Some(character) = chars.next() else {
            break;
        };
        // Sorted longest first, the first value that starts here reaches
        // furthest and is the one to name.
        let found = secrets
            .iter()
            .enumerate()
            .find(|(_, secret)| rest.starts_with(secret.expose().as_str()));
        open = match (open, found) {
            (None, None) => {
                said.push(character);
                None
            }
            (Some(run), None) => Some(run),
            (None, Some((rank, secret))) => {
                Some((rest.len() - secret.expose().len(), rank, *secret))
            }
            (Some((after, open_rank, open_secret)), Some((rank, secret))) => {
                let after = after.min(rest.len() - secret.expose().len());
                let (rank, secret) =
                    min_by_key((open_rank, open_secret), (rank, *secret), |&(rank, _)| rank);
                Some((after, rank, secret))
            }
        };
    }
    said
}

/// The redacted text, so a URL written into a message with `{}` shows where
/// it went and not what it was signed with.
impl fmt::Display for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|segment| match segment {
            Segment::Plain(text) => f.write_str(text),
            Segment::Secret(secret) => fmt::Display::fmt(secret, f),
        })
    }
}

/// The redacted text, the same as `Display` writes, as `Secret`'s is: a
/// text that reaches a log through `{:?}` reads as one that reaches it
/// through `{}`, and as the TypeScript inspector prints it.
impl fmt::Debug for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

/// Serialises the redacted text, as one string. The text with its values is
/// serialised only by a caller that hands a serialiser what
/// [`SecretText::expose`] answers.
impl Serialize for SecretText {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl From<&str> for SecretText {
    fn from(text: &str) -> Self {
        Self::plain(text)
    }
}

impl From<String> for SecretText {
    fn from(text: String) -> Self {
        Self::plain(text)
    }
}

impl From<Secret<String>> for SecretText {
    fn from(secret: Secret<String>) -> Self {
        Self::secret(secret)
    }
}

#[cfg(test)]
mod tests;
