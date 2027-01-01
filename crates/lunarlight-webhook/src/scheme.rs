//! How a vendor proves that a delivery is its own, as data.

use std::cmp::Ordering;

use jiff::SignedDuration;

/// How one vendor proves that a delivery is its own.
///
/// It is a description and does nothing: which header, what was signed, with
/// what algorithm and in what encoding. [`verify`](crate::verify) reads it.
/// The vendors that are known are in [`vendors`](crate::vendors). For one
/// that is not, its scheme is usually one of the three made here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scheme<'a> {
    pub(crate) name: &'a str,
    pub(crate) carried: Carried<'a>,
    pub(crate) encoding: Encoding,
    pub(crate) algorithm: Algorithm,
    pub(crate) key: KeyForm<'a>,
    pub(crate) content: &'a [Part<'a>],
    pub(crate) time: Option<Time<'a>>,
    /// The header the signed id of the delivery is in.
    pub(crate) id: Option<&'a str>,
    /// The header that names the key and the algorithm of a delivery, where
    /// the vendor lets its customer choose them.
    pub(crate) settings: Option<&'a str>,
    /// The most signatures a delivery may carry, where the caller bounds
    /// them; where it does not, the first [`MOST_SIGNATURES`] are tried.
    pub(crate) most_signatures: Option<usize>,
}

/// The most signatures of one delivery that are tried, and the most a
/// caller may let one carry. A vendor sends one for each key it is
/// replacing, and everything past that only costs time.
pub const MOST_SIGNATURES: usize = 16;

/// The most a caller may let a signed time differ from now, to either
/// side: twenty minutes. A captured delivery is good for as long as its
/// time is accepted, and is refused only by being remembered for that
/// long; no vendor documents a window wider than a few minutes.
pub const MOST_TOLERANCE: SignedDuration = SignedDuration::from_mins(20);

/// What the signatures of a stamped scheme are named, where nothing else is
/// asked: the name most of the vendors that stamp a delivery use.
pub const STAMP_LABEL: &str = "v1";

/// Whether `label` can name the signatures of a stamped delivery. An empty
/// one would take an entry with no name for a signature, `t` would take the
/// time, and one holding a `,` or a `=` is split apart before it is read.
pub(crate) fn names_a_signature(label: &str) -> bool {
    !label.is_empty() && label != "t" && !label.contains([',', '='])
}

/// How many seconds a signed time may differ from now, where the vendor
/// documents no other number.
pub(crate) const FIVE_MINUTES: i64 = 300;

/// An HMAC-SHA256 of the body in hex, which most of the rows begin from.
pub(crate) const SIGNED_BODY: Scheme<'static> = Scheme {
    name: "",
    carried: Carried::Whole {
        header: "",
        prefix: "",
    },
    encoding: Encoding::Hex,
    algorithm: Algorithm::Hmac(Hash::Sha256),
    key: KeyForm::Text,
    content: &[Part::Body],
    time: None,
    id: None,
    settings: None,
    most_signatures: None,
};

/// An HMAC-SHA256 in hex of the time, a full stop and the body. Where the
/// two are written differs by vendor, so every row says it.
pub(crate) const STAMPED: Scheme<'static> = Scheme {
    content: &[Part::Time, Part::Text("."), Part::Body],
    time: Some(Time {
        header: None,
        unit: Unit::Seconds,
        tolerance: FIVE_MINUTES,
    }),
    ..SIGNED_BODY
};

impl<'a> Scheme<'a> {
    /// An HMAC of the body, keyed by a shared secret and written in `header`
    /// after `prefix`, which may be empty.
    ///
    /// No time is signed, so a delivery that was captured stays valid for as
    /// long as its key does. [`Verified::once`](crate::Verified::once)
    /// refuses it the second time.
    #[must_use]
    pub const fn body(header: &'a str, prefix: &'a str, hash: Hash, encoding: Encoding) -> Self {
        Self {
            name: header,
            carried: Carried::Whole { header, prefix },
            encoding,
            algorithm: Algorithm::Hmac(hash),
            ..SIGNED_BODY
        }
    }

    /// An HMAC-SHA256 of the time and the body, written in `header` as
    /// `t=<unix seconds>,v1=<hex>` over `<unix seconds>.<body>`.
    #[must_use]
    pub const fn stamped(header: &'a str) -> Self {
        Self::stamped_labelled(header, STAMP_LABEL)
    }

    /// The same, with the signature named `label` in place of `v1`:
    /// `t=<unix seconds>,<label>=<hex>`, as a sender that names its
    /// signatures by their hash, `sha256=`, writes it.
    ///
    /// A label is a name and not a value: one that is empty, is `t`, or
    /// holds a `,` or a `=` names no signature a delivery can carry, so
    /// every delivery is refused under it.
    #[must_use]
    pub const fn stamped_labelled(header: &'a str, label: &'a str) -> Self {
        Self {
            name: header,
            carried: Carried::Stamped { header, label },
            ..STAMPED
        }
    }

    /// A token both sides know, sent in `header` as it is.
    ///
    /// Nothing is signed. Whoever reads one delivery can write the next, so
    /// what it says happened is asked of the vendor before it is acted on.
    /// A token covers no content, so the one the scheme names is never read.
    #[must_use]
    pub const fn token(header: &'a str) -> Self {
        Self {
            name: header,
            carried: Carried::Whole { header, prefix: "" },
            encoding: Encoding::Text,
            algorithm: Algorithm::Token,
            ..SIGNED_BODY
        }
    }

    /// The same scheme, with a signed time accepted as far as `tolerance`
    /// from now to either side, in place of the vendor's own: a caller that
    /// takes a delivery late, from a queue, or holds its senders to less.
    ///
    /// It is taken in whole seconds, from none to [`MOST_TOLERANCE`]: one
    /// below none is none, and one past the bound is the bound, so no
    /// caller lets a captured delivery be good for longer. A scheme that
    /// signs no time is the same with any.
    #[must_use]
    pub const fn tolerance(self, tolerance: SignedDuration) -> Self {
        const MOST: i64 = MOST_TOLERANCE.as_secs();
        let seconds = match tolerance.as_secs() {
            i64::MIN..0 => 0,
            seconds @ 0..=MOST => seconds,
            _ => MOST,
        };
        let time = match self.time {
            Some(time) => Some(Time {
                tolerance: seconds,
                ..time
            }),
            None => None,
        };
        Self { time, ..self }
    }

    /// The same as [`tolerance`](Self::tolerance), of a number of seconds as
    /// a language with one kind of number hands one over.
    ///
    /// Its fraction is dropped. One past what a duration holds is the longest
    /// or the shortest there is, so it is held to the nearer end of the bound
    /// however far it is past it, and what is no number is held to the bound.
    #[must_use]
    pub fn tolerance_in_seconds(self, seconds: f64) -> Self {
        self.tolerance(SignedDuration::try_from_secs_f64(seconds).unwrap_or(
            match seconds.partial_cmp(&0.0) {
                Some(Ordering::Less) => SignedDuration::MIN,
                _ => SignedDuration::MAX,
            },
        ))
    }

    /// The same scheme, refusing a delivery that carries more than `most`
    /// signatures as malformed, before any is checked.
    ///
    /// A vendor sends a signature for each key it is replacing, so a
    /// caller that knows how many keys its senders hold at once refuses
    /// what no sender of its own would send. Without it, the first
    /// [`MOST_SIGNATURES`] are tried and the rest passed over, as a
    /// receiver that does not know is asked to. Only the signatures the
    /// scheme reads are counted: those of another version are passed over
    /// before. It is taken from one to [`MOST_SIGNATURES`]: none would
    /// refuse every delivery, and more would try more than any is tried.
    #[must_use]
    pub const fn most_signatures(self, most: usize) -> Self {
        let most = match most {
            0 => 1,
            1..=MOST_SIGNATURES => most,
            _ => MOST_SIGNATURES,
        };
        Self {
            most_signatures: Some(most),
            ..self
        }
    }

    /// The same as [`most_signatures`](Self::most_signatures), of a number as
    /// a language with one kind of number hands one over: its fraction is
    /// dropped, and one below one, or that is no number, is one.
    #[must_use]
    pub fn most_signatures_of(self, most: f64) -> Self {
        let whole = (1..=MOST_SIGNATURES)
            .rev()
            .find(|&count| u32::try_from(count).is_ok_and(|count| most >= f64::from(count)));
        self.most_signatures(whole.unwrap_or_default())
    }

    /// The name of the scheme: the vendor's, or the header of one made here.
    #[must_use]
    pub const fn name(&self) -> &'a str {
        self.name
    }
}

/// The hash of an HMAC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hash {
    /// SHA-1. As the hash of an HMAC it is not broken, and it is only for a
    /// vendor that offers nothing else.
    Sha1,
    /// SHA-256.
    Sha256,
}

/// How a signature or a token is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// As it is.
    Text,
    /// In hex, in either case.
    Hex,
    /// In padded, standard base64.
    Base64,
}

/// What proves the delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Algorithm {
    Hmac(Hash),
    Ed25519,
    /// Ed25519 over the SHA-256 of the content, not over the content.
    Ed25519OfSha256,
    /// The key itself, sent along.
    Token,
}

/// Where in the delivery the proof is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Carried<'a> {
    /// One, after `prefix`.
    Whole { header: &'a str, prefix: &'a str },
    /// One, after `prefix`, in `header`, or in `or` where the delivery
    /// carries no `header`: two vendors that sign alike, each in a header of
    /// its own name.
    Either {
        header: &'a str,
        or: &'a str,
        prefix: &'a str,
    },
    /// One or more, each after `prefix`, in as many copies of the header or
    /// separated by commas: HTTP says the two are the same.
    Several { header: &'a str, prefix: &'a str },
    /// One or more, separated by spaces, each after its version. The ones of
    /// another version are passed over.
    Labelled { header: &'a str, label: &'a str },
    /// `t=<time>,<label>=<signature>`, with further signatures of the label
    /// while a key is replaced. Every other entry is passed over, as vendors
    /// ask.
    Stamped { header: &'a str, label: &'a str },
    /// `<time>;<signature>`.
    Paired { header: &'a str },
    /// The token68 of the credentials of the auth-scheme `name` in the one
    /// `Authorization`, read as `http` reads credentials: the scheme in any
    /// case (RFC 9110, section 11.1), and space around the whole passed
    /// over. What it holds is the scheme's name, and never a credential.
    AuthScheme { name: &'a str },
    /// A field of the body, which is JSON.
    Field(&'a str),
}

/// How the vendor writes its keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum KeyForm<'a> {
    /// The text is the key.
    Text,
    Hex,
    /// Base64, after a prefix its users may have left out.
    Base64 {
        prefix: &'a str,
    },
}

/// One piece of what was signed, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part<'a> {
    Text(&'a str),
    /// The body, byte for byte as it was received.
    Body,
    /// The time, as it was written.
    Time,
    Id,
    KeyId,
    Method,
    Url,
    /// The URL with the characters `HubSpot` lists decoded in its query.
    DecodedUrl,
    /// The fields of a form, sorted; nothing where the URL holds the hash of
    /// the body, which is then checked instead.
    Fields,
}

/// The signed time, and how far it may be from now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Time<'a> {
    /// The header it is in, or nothing where the signature's own holds it.
    pub(crate) header: Option<&'a str>,
    pub(crate) unit: Unit,
    /// In seconds, to either side.
    pub(crate) tolerance: i64,
}

/// What a signed time counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    Seconds,
    Milliseconds,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scheme_made_here_is_named_by_its_header() {
        let made = [
            Scheme::body("x-body", "", Hash::Sha256, Encoding::Hex),
            Scheme::stamped("x-stamped"),
            Scheme::token("x-token"),
        ];
        let names: Vec<&str> = made.iter().map(Scheme::name).collect();
        assert_eq!(names, ["x-body", "x-stamped", "x-token"]);
    }

    /// The tolerance of `scheme`, in seconds, where it signs a time.
    fn tolerance(scheme: Scheme<'_>) -> Option<i64> {
        scheme.time.map(|time| time.tolerance)
    }

    #[test]
    fn a_tolerance_the_caller_sets_is_taken_in_whole_seconds_within_its_bound() {
        let stamped = Scheme::stamped("x-stamped");
        assert_eq!(tolerance(stamped), Some(FIVE_MINUTES));
        let set = |given: SignedDuration| tolerance(stamped.tolerance(given));
        assert_eq!(set(SignedDuration::from_secs(600)), Some(600));
        assert_eq!(set(SignedDuration::from_millis(1_999)), Some(1));
        assert_eq!(set(SignedDuration::ZERO), Some(0));
        assert_eq!(set(SignedDuration::from_secs(-1)), Some(0));
        assert_eq!(set(MOST_TOLERANCE), Some(1_200));
        assert_eq!(set(SignedDuration::from_secs(1_201)), Some(1_200));
        assert_eq!(set(SignedDuration::MAX), Some(1_200));
        assert_eq!(set(SignedDuration::MIN), Some(0));
        let body = Scheme::body("x-body", "", Hash::Sha256, Encoding::Hex);
        assert_eq!(body.tolerance(MOST_TOLERANCE), body);
        // The rest of the scheme is as it was.
        let mut back = stamped.tolerance(SignedDuration::from_secs(1));
        back.time = stamped.time;
        assert_eq!(back, stamped);
    }

    #[test]
    fn a_bound_on_the_signatures_is_from_one_to_the_most_that_are_tried() {
        let stamped = Scheme::stamped("x-stamped");
        assert_eq!(stamped.most_signatures, None);
        let bound = |most: usize| stamped.most_signatures(most).most_signatures;
        assert_eq!(bound(4), Some(4));
        assert_eq!(bound(0), Some(1));
        assert_eq!(bound(1), Some(1));
        assert_eq!(bound(MOST_SIGNATURES), Some(16));
        assert_eq!(bound(17), Some(16));
        assert_eq!(bound(usize::MAX), Some(16));
    }

    #[test]
    fn a_number_with_a_fraction_bounds_a_scheme_as_a_whole_one_does() {
        let stamped = Scheme::stamped("x-stamped");
        let set = |given: f64| tolerance(stamped.tolerance_in_seconds(given));
        for (given, taken) in [
            (600.0, 600),
            (1.9, 1),
            (0.0, 0),
            (-0.5, 0),
            (-1.0, 0),
            (1_200.9, 1_200),
            (1_201.0, 1_200),
            (1e300, 1_200),
            (-1e300, 0),
            (f64::INFINITY, 1_200),
            (f64::NEG_INFINITY, 0),
            (f64::NAN, 1_200),
        ] {
            assert_eq!(set(given), Some(taken), "{given}");
        }
        let bound = |most: f64| stamped.most_signatures_of(most).most_signatures;
        for (given, taken) in [
            (4.0, 4),
            (4.9, 4),
            (1.0, 1),
            (0.9, 1),
            (-3.0, 1),
            (16.0, 16),
            (17.0, 16),
            (1e300, 16),
            (f64::NAN, 1),
        ] {
            assert_eq!(bound(given), Some(taken), "{given}");
        }
    }
}
