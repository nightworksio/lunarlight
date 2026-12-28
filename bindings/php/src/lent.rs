//! The secrets a request lends the bridge beside its JSON, which names each
//! by its place.

use std::borrow::Cow;
use std::ops::Deref;

use lunarlight_bridge::secret::Secret;
#[cfg(any(feature = "cassette", feature = "doctor"))]
use lunarlight_secret::Segment;
#[cfg(any(feature = "cassette", feature = "doctor"))]
use serde_json::{Value, json};

/// The secrets a request names by their places, the first being 0, in the
/// order it names them: each a handle the extension holds, lent, or one
/// made for the call from what PHP handed it. The bridge is handed them
/// beside the request, so no credential is written into its JSON, and a
/// held one is lent and never copied.
#[derive(Default)]
pub(crate) struct Lent<'a>(Vec<Cow<'a, Secret>>);

impl<'a> Lent<'a> {
    /// The place of `secret`, a handle the extension holds. Only webhook's
    /// classes hold one.
    #[cfg(feature = "webhook")]
    pub(crate) fn lend(&mut self, secret: &'a Secret) -> usize {
        self.add(Cow::Borrowed(secret))
    }

    /// The place of `secret`, made for this call.
    pub(crate) fn hand(&mut self, secret: Secret) -> usize {
        self.add(Cow::Owned(secret))
    }

    /// `text` as a request writes a text that may hold a secret: its pieces,
    /// a plain one as its text and a secret as its place.
    #[cfg(any(feature = "cassette", feature = "doctor"))]
    pub(crate) fn pieces(&mut self, text: &lunarlight_secret::SecretText) -> Value {
        let pieces = text.segments().iter().map(|segment| match segment {
            Segment::Plain(plain) => json!({ "plain": plain }),
            Segment::Secret(secret) => {
                json!({ "secret": self.hand(crate::secret::Secret::of_text(secret).0.into()) })
            }
        });
        pieces.collect()
    }

    /// Every secret, in its place, as the bridge is handed them.
    pub(crate) fn all(&self) -> Vec<&Secret> {
        self.0.iter().map(Deref::deref).collect()
    }

    fn add(&mut self, secret: Cow<'a, Secret>) -> usize {
        let place = self.0.len();
        self.0.push(secret);
        place
    }
}
