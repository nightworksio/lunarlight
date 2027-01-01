//! Why a reference, a manifest or a registry's answer was refused.

use lunarlight_http::{Response, ServiceAnswer, UnansweredKind};
use lunarlight_said::Message;

use crate::messages;

/// What went wrong.
///
/// None of them holds what was refused. A reference, a manifest and a
/// registry's answer may hold anything whoever wrote them put there, and a
/// URL a registry hands out is often signed, so an error says what kind of
/// thing was wrong, and the status or the origin where that helps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// A reference, a digest or a platform is empty.
    Empty,
    /// A text is longer than is read, or a body longer than the request
    /// reads.
    TooLong,
    /// A reference's registry is not a host name or an address, with any
    /// port.
    BadRegistry,
    /// A repository is not names of lower-case letters and digits, joined
    /// by `.`, `_`, `__` or dashes, and those by `/`.
    BadRepository,
    /// A tag is not a letter, a digit or `_`, then up to 127 of those, `.`
    /// and `-`.
    BadTag,
    /// A digest is not an algorithm, `:` and its encoded value, or a
    /// registered algorithm's value is not its lower-case hexadecimal.
    BadDigest,
    /// A digest is of an algorithm that is not SHA-256 or SHA-512, which
    /// cannot be computed here and so cannot be checked.
    UnsupportedAlgorithm,
    /// A platform is not `os/architecture`, with any variant after a third
    /// `/`.
    BadPlatform,
    /// A registry's base URL, or an origin given for it, is not the
    /// address of a host over HTTP or HTTPS on its own.
    BadUrl,
    /// A username holds a `:`, or a username or a password a control
    /// character, which HTTP Basic cannot carry: sent without them, a
    /// request would go out anonymous.
    BadCredentials,
    /// A registry's answer is not the JSON it should be: a manifest, a tag
    /// listing or a token service's answer.
    Malformed,
    /// A manifest is of a media type that is neither an image index nor an
    /// image manifest of OCI or Docker's second schema.
    UnknownMediaType,
    /// What was asked for as an image is an index, or the other way round.
    WrongForm,
    /// An index lists no image for the platform asked for.
    NoPlatform,
    /// The content's digest, computed over its bytes, is not the one it
    /// was asked for by.
    WrongDigest,
    /// The content is not as long as its descriptor says.
    WrongSize,
    /// A repository lists more tags, or the catalog more repositories,
    /// than are read, or a listing more pages with no entry than are
    /// followed.
    TooMany,
    /// A listing names a tag or a repository twice, which a registry that
    /// does not page by `last` does.
    Repeated,
    /// A listing's next page, or an upload, is at another origin than the
    /// registry's, where the registry's credential would follow it.
    Elsewhere,
    /// An upload was begun without a `Location` to send its content to.
    NoLocation,
    /// A blob was redirected to an origin the registry was not given, and
    /// the client did not follow it there.
    Redirected,
    /// A `Link` of a listing is not written as RFC 8288 says.
    BadLink,
    /// The registry or its token service refused the credential given or
    /// issued, or the registry asks for one in a way this does not answer.
    Unauthorized,
    /// The registry asks for credentials by a `Basic` challenge, and none
    /// were given: told apart from a refusal, as nothing was refused.
    NoCredentials,
    /// The registry's challenge names a token service at an origin that is
    /// neither its own nor one it was given, or reached over HTTP from a
    /// registry reached over HTTPS.
    UntrustedRealm,
    /// The registry's challenge cannot be read.
    BadChallenge,
    /// The token service answered without a token, or with one a header
    /// cannot carry as it is written.
    NoToken,
    /// The registry answered with a status this does not read as an
    /// answer.
    Answered,
    /// Nothing answered, as the client's [`UnansweredKind`] says.
    Unanswered(UnansweredKind),
}

impl Kind {
    /// The kind's name, in `snake_case`: what a caller logs and matches on,
    /// whatever the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "too_long",
            Self::BadRegistry => "bad_registry",
            Self::BadRepository => "bad_repository",
            Self::BadTag => "bad_tag",
            Self::BadDigest => "bad_digest",
            Self::UnsupportedAlgorithm => "unsupported_algorithm",
            Self::BadPlatform => "bad_platform",
            Self::BadUrl => "bad_url",
            Self::BadCredentials => "bad_credentials",
            Self::Malformed => "malformed",
            Self::UnknownMediaType => "unknown_media_type",
            Self::WrongForm => "wrong_form",
            Self::NoPlatform => "no_platform",
            Self::WrongDigest => "wrong_digest",
            Self::WrongSize => "wrong_size",
            Self::TooMany => "too_many",
            Self::Repeated => "repeated",
            Self::Elsewhere => "elsewhere",
            Self::NoLocation => "no_location",
            Self::Redirected => "redirected",
            Self::BadLink => "bad_link",
            Self::Unauthorized => "unauthorized",
            Self::NoCredentials => "no_credentials",
            Self::UntrustedRealm => "untrusted_realm",
            Self::BadChallenge => "bad_challenge",
            Self::NoToken => "no_token",
            Self::Answered => "answered",
            Self::Unanswered(_) => "unanswered",
        }
    }
}

impl Kind {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Empty => messages::kind_empty(),
            Self::TooLong => messages::kind_too_long(),
            Self::BadRegistry => messages::kind_bad_registry(),
            Self::BadRepository => messages::kind_bad_repository(),
            Self::BadTag => messages::kind_bad_tag(),
            Self::BadDigest => messages::kind_bad_digest(),
            Self::UnsupportedAlgorithm => messages::kind_unsupported_algorithm(),
            Self::BadPlatform => messages::kind_bad_platform(),
            Self::BadUrl => messages::kind_bad_url(),
            Self::BadCredentials => messages::kind_bad_credentials(),
            Self::Malformed => messages::kind_malformed(),
            Self::UnknownMediaType => messages::kind_unknown_media_type(),
            Self::WrongForm => messages::kind_wrong_form(),
            Self::NoPlatform => messages::kind_no_platform(),
            Self::WrongDigest => messages::kind_wrong_digest(),
            Self::WrongSize => messages::kind_wrong_size(),
            Self::TooMany => messages::kind_too_many(),
            Self::Repeated => messages::kind_repeated(),
            Self::Elsewhere => messages::kind_elsewhere(),
            Self::NoLocation => messages::kind_no_location(),
            Self::Redirected => messages::kind_redirected(),
            Self::BadLink => messages::kind_bad_link(),
            Self::Unauthorized => messages::kind_unauthorized(),
            Self::NoCredentials => messages::kind_no_credentials(),
            Self::UntrustedRealm => messages::kind_untrusted_realm(),
            Self::BadChallenge => messages::kind_bad_challenge(),
            Self::NoToken => messages::kind_no_token(),
            Self::Answered => messages::kind_answered(),
            Self::Unanswered(_) => messages::kind_unanswered(),
        }
    }
}

lunarlight_said::says!(Kind);

/// Why something was refused, with the status the registry answered and
/// the origin it led to, where either is part of the reason.
///
/// What a token service answered carries the service's origin, and what
/// the registry answered carries none, so an error says which party
/// refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    kind: Kind,
    /// What was answered, or why nothing was: the status, the limit an
    /// answer too long was read within and the client's account, as every
    /// client of a service holds them.
    answered: ServiceAnswer,
    origin: Option<String>,
}

impl Error {
    /// An error of `kind` alone.
    pub(crate) const fn new(kind: Kind) -> Self {
        Self {
            kind,
            answered: ServiceAnswer::NONE,
            origin: None,
        }
    }

    /// An error of `kind`, the registry having answered `status`.
    #[cfg(test)]
    pub(crate) fn answered(kind: Kind, status: u16) -> Self {
        Self {
            answered: ServiceAnswer::of(status),
            ..Self::new(kind)
        }
    }

    /// An error of `kind`, `response` being no answer to what was asked, with
    /// how long it asks to be left alone: where the registry's rate limit was
    /// reached, until it resets, and otherwise as its `Retry-After` says,
    /// which a registry that is down for a while answers.
    pub(crate) fn refused(kind: Kind, response: &Response) -> Self {
        let wait = if response.rate_limited() {
            response.rate_limit_wait()
        } else {
            response.retry_after()
        };
        Self {
            answered: ServiceAnswer::of(response.status).waiting(wait),
            ..Self::new(kind)
        }
    }

    /// An error of `kind`, at `origin`: a scheme, a host and any port, which
    /// holds nothing a URL signs.
    pub(crate) fn at(kind: Kind, origin: Option<String>) -> Self {
        Self {
            origin,
            ..Self::new(kind)
        }
    }

    /// The same error, at `origin`: the token service that answered it.
    pub(crate) fn of_service(self, origin: Option<String>) -> Self {
        Self { origin, ..self }
    }

    /// What went wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What went wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// The origin a redirect, a page, an upload or a token service led to,
    /// where that is the reason, or that of the token service that
    /// answered: its scheme, host and port, and never the rest of the URL,
    /// which may be signed.
    #[must_use]
    pub fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }
}

impl Error {
    /// The reason, then the most bytes read of a body too long, the status,
    /// the origin and the wait where there are any.
    fn message(&self) -> Message<'static> {
        let said = self.answered.around(&self.kind);
        if self.answered.unanswered_by().is_some() {
            return said;
        }
        let said = match &self.origin {
            Some(origin) => messages::part_origin(&said, origin).into_owned(),
            None => said,
        };
        match self.answered.retry_after() {
            Some(wait) => messages::part_wait(&said, wait.as_secs()).into_owned(),
            None => said,
        }
    }
}

lunarlight_said::says!(Error);

lunarlight_http::answers!(Error.answered:
    /// The registry's, or its token service's.
    status,
    /// By its `Retry-After`, or the reset of its rate limit where that was
    /// reached and it said.
    retry_after,
    /// The limit held as the client read the answer or as the registry's
    /// limits read the manifest.
    most,
    unanswered_by,
);

// A flow hands a client's error on as its own, and an answer longer than
// is read is named by the limit that held.
lunarlight_http::answers!(Error.answered where
    unanswered => Kind::Unanswered,
    too_long => Kind::TooLong,
);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;
    use lunarlight_http::{Headers, HttpError};
    use lunarlight_said::Says as _;
    use lunarlight_secret::SecretText;

    #[test]
    fn every_kind_has_its_name() {
        let kinds = [
            (Kind::Empty, "empty"),
            (Kind::TooLong, "too_long"),
            (Kind::BadRegistry, "bad_registry"),
            (Kind::BadRepository, "bad_repository"),
            (Kind::BadTag, "bad_tag"),
            (Kind::BadDigest, "bad_digest"),
            (Kind::UnsupportedAlgorithm, "unsupported_algorithm"),
            (Kind::BadPlatform, "bad_platform"),
            (Kind::BadUrl, "bad_url"),
            (Kind::BadCredentials, "bad_credentials"),
            (Kind::Malformed, "malformed"),
            (Kind::UnknownMediaType, "unknown_media_type"),
            (Kind::WrongForm, "wrong_form"),
            (Kind::NoPlatform, "no_platform"),
            (Kind::WrongDigest, "wrong_digest"),
            (Kind::WrongSize, "wrong_size"),
            (Kind::TooMany, "too_many"),
            (Kind::Repeated, "repeated"),
            (Kind::Elsewhere, "elsewhere"),
            (Kind::NoLocation, "no_location"),
            (Kind::Redirected, "redirected"),
            (Kind::BadLink, "bad_link"),
            (Kind::Unauthorized, "unauthorized"),
            (Kind::NoCredentials, "no_credentials"),
            (Kind::UntrustedRealm, "untrusted_realm"),
            (Kind::BadChallenge, "bad_challenge"),
            (Kind::NoToken, "no_token"),
            (Kind::Answered, "answered"),
            (Kind::Unanswered(UnansweredKind::TimedOut), "unanswered"),
        ];
        let mut sentences = std::collections::BTreeSet::new();
        for (kind, name) in kinds {
            let error = Error::new(kind);
            assert_eq!(error.kind(), name);
            assert_eq!(error.reason(), kind);
            assert!(
                sentences.insert(kind.to_string()),
                "{name} says what another says"
            );
            assert_eq!(error.said().id(), format!("oci.kind.{name}"));
        }
    }

    #[test]
    fn a_status_and_an_origin_are_shown_after_the_reason() {
        let error = Error::answered(Kind::Answered, 500);
        assert_eq!(error.status(), Some(500));
        assert_eq!(error.origin(), None);
        assert!(error.to_string().ends_with(" (500)"));
        let error = Error::at(Kind::Redirected, Some("https://cdn.example".to_owned()));
        assert_eq!(error.origin(), Some("https://cdn.example"));
        assert_eq!(error.status(), None);
        assert!(error.to_string().ends_with(" at https://cdn.example"));
        let error = Error::answered(Kind::Unauthorized, 401)
            .of_service(Some("https://auth.example".to_owned()));
        assert_eq!(
            (error.status(), error.origin()),
            (Some(401), Some("https://auth.example"))
        );
        assert!(
            error
                .to_string()
                .ends_with(" (401) at https://auth.example")
        );
        assert_eq!(error.said().id(), "oci.part.origin");
        assert!(!error.said().json().contains("auth.example"));
        assert_eq!(Error::new(Kind::Empty).to_string(), "it is empty");
    }

    #[test]
    fn a_refusal_says_how_long_the_registry_asks_to_be_left_alone() {
        let refused = |status: u16, headers: &[(&str, &str)]| {
            let headers = Headers::received(headers.iter().copied());
            let response = Response::new(status, headers, "");
            Error::refused(Kind::Answered, &response)
        };
        let wait = |error: &Error| error.retry_after().map(|wait| wait.as_secs());
        let limited = refused(429, &[("Retry-After", "30"), ("RateLimit-Reset", "60")]);
        assert_eq!((limited.status(), wait(&limited)), (Some(429), Some(30)));
        assert!(
            limited
                .to_string()
                .ends_with(" (429); it asks to be left alone for 30s")
        );
        // A limit reached says when it resets, and a registry that is down
        // has none that is.
        assert_eq!(wait(&refused(429, &[("RateLimit-Reset", "60")])), Some(60));
        assert_eq!(wait(&refused(503, &[("Retry-After", "5")])), Some(5));
        assert_eq!(wait(&refused(503, &[("RateLimit-Reset", "60")])), None);
        assert_eq!(wait(&refused(429, &[])), None);
    }

    #[test]
    fn an_unanswered_request_keeps_the_client_s_account() {
        let url = SecretText::plain("https://registry.example/v2/");
        let http = HttpError::new(UnansweredKind::Unconnected, &url, "refused");
        let error = Error::unanswered(http.clone());
        assert_eq!(
            error.reason(),
            Kind::Unanswered(UnansweredKind::Unconnected)
        );
        assert_eq!(error.unanswered_by(), Some(&http));
        assert_eq!(error.to_string(), format!("nothing answered: {http}"));
        assert_eq!(error.said().id(), "http.answer.unanswered");
        assert_eq!(Error::from(http.clone()).unanswered_by(), Some(&http));
        assert_eq!(Error::new(Kind::Empty).unanswered_by(), None);
    }
}
