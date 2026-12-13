//! How a vendor proves that a delivery is its own, as data.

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
}

/// What the signatures of a stamped scheme are named, where nothing else is
/// asked: the name most of the vendors that stamp a delivery use.
pub(crate) const STAMP_LABEL: &str = "v1";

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
}
