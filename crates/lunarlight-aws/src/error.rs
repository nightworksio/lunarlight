//! Why a request cannot be signed, or a service cannot be reached.

use lunarlight_http::{Credential, ServiceAnswer};
use lunarlight_said::Message;

use crate::messages;

/// Why a request cannot be signed, or a service cannot be reached.
///
/// Neither quotes what it refused. A region or a service name that is not
/// one may be anything a caller passed in its place, and a URL may carry a
/// login.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A region or a service is not named the way AWS names one. A region
    /// is a label of a host name, as [`is_region`] reads one, in lower case
    /// as AWS writes it: its scope is compared as written, so `EU-WEST-1`
    /// would be signed for a region there is none of. A service is ASCII
    /// letters, digits and `-`. Both stand in a host name and in a
    /// signature's scope, where anything else would change what they say.
    Name,
    /// A URL is not the address of a host over HTTP or HTTPS, or a base URL
    /// has a query or a fragment, after which no path can be added. A URL
    /// to sign is also none where a client would drop a part of its text
    /// as it reads it: a tab or a newline, a space or a control at an end,
    /// or its host after anything but `//`. What is signed is the text, so
    /// it has to be what is sent.
    Url,
    /// A presigned URL is asked to hold for no time, or for longer than the
    /// seven days AWS honours one for.
    Expires,
    /// The access key's id or the session token is empty, or holds a byte
    /// that is not printable ASCII or a space, or a space at an end, so the
    /// header it is written into cannot carry it as it is.
    Credentials,
    /// A key, its id or the session token is bound to hosts, and the
    /// request is to another host, or over plain `http` where the binding
    /// takes `https` alone: nothing is signed for it.
    /// [`Signer::misdirected`](crate::Signer::misdirected) tells which
    /// secret, by its name, and which host.
    Misdirected,
}

impl Error {
    /// The kind of the error, in `snake_case`: the name it has in every
    /// language, whatever its message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Name => "bad_name",
            Self::Url => "bad_url",
            Self::Expires => "bad_expires",
            Self::Credentials => "bad_credentials",
            Self::Misdirected => "misdirected",
        }
    }
}

impl Error {
    const fn message(self) -> Message<'static> {
        match self {
            Self::Name => messages::error_bad_name(),
            Self::Url => messages::error_bad_url(),
            Self::Expires => messages::error_bad_expires(),
            Self::Credentials => Credential::refused(),
            Self::Misdirected => messages::error_misdirected(),
        }
    }
}

lunarlight_said::says!(Error);

/// What a refusal of a service of AWS's says: `opening`, which names the
/// service, then the status, the code and the service's own words where
/// each is known, the last two private.
pub(crate) fn answered_with(
    opening: Message<'static>,
    answered: &ServiceAnswer,
) -> Message<'static> {
    let mut said = opening;
    if let Some(status) = answered.status() {
        said = messages::part_status(&said, status).into_owned();
    }
    if let Some(code) = answered.code() {
        said = messages::part_code(&said, code).into_owned();
    }
    match answered.said() {
        Some(words) => messages::part_words(&said, words.as_str()).into_owned(),
        None => said,
    }
}

impl std::error::Error for Error {}

/// The most bytes of a region's name: a label of a host name, which is at
/// most 63 (RFC 1035, section 2.3.4).
pub const MOST_REGION: usize = 63;

/// Whether `name` can be a service's: what AWS names one with, and nothing
/// that would change a host name or a scope.
pub(crate) fn named(name: &str) -> Result<&str, Error> {
    let part = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    if !name.is_empty() && name.bytes().all(part) {
        Ok(name)
    } else {
        Err(Error::Name)
    }
}

/// Whether `name` is written as AWS writes a region's: from a lower-case
/// letter, of lower-case letters, digits and `-`, ending in a letter or a
/// digit, and at most [`MOST_REGION`] bytes, as `eu-west-1`,
/// `us-gov-west-1` and `cn-north-1` are, and `auto`, the region a service
/// that speaks S3's API may sign for.
///
/// A region is a label of the host a service is reached at, and is
/// compared as written in a signature's scope, where AWS writes it in lower
/// case: so a setting is checked here when it is read, rather than at the
/// first request, which AWS would refuse with no word of why. Which regions
/// there are is AWS's to say, and changes: a name written so is taken.
#[must_use]
pub fn is_region(name: &str) -> bool {
    let inner = |byte: &u8| byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'-';
    match name.as_bytes() {
        [first, .., last] => {
            name.len() <= MOST_REGION
                && first.is_ascii_lowercase()
                && (last.is_ascii_lowercase() || last.is_ascii_digit())
                && name.as_bytes().iter().all(inner)
        }
        [only] => only.is_ascii_lowercase(),
        [] => false,
    }
}

/// `name`, where it is a region's as [`is_region`] reads one.
pub(crate) fn region(name: &str) -> Result<&str, Error> {
    if is_region(name) {
        Ok(name)
    } else {
        Err(Error::Name)
    }
}

#[cfg(test)]
mod tests {
    use lunarlight_said::Says as _;

    use super::*;

    #[test]
    fn each_kind_has_its_name_and_its_sentence() {
        assert_eq!(Error::Name.kind(), "bad_name");
        assert_eq!(Error::Url.kind(), "bad_url");
        assert_eq!(Error::Expires.kind(), "bad_expires");
        assert_eq!(Error::Credentials.kind(), "bad_credentials");
        assert_eq!(Error::Credentials.to_string(), Credential::REFUSED);
        assert_eq!(
            Error::Credentials.said().id(),
            Credential::refused().said().id()
        );
        for error in [Error::Name, Error::Url, Error::Expires, Error::Misdirected] {
            let kind = error.kind();
            assert_eq!(error.said().id(), format!("aws.error.{kind}"));
        }
        assert_eq!(Error::Misdirected.kind(), "misdirected");
        assert_eq!(
            Error::Misdirected.to_string(),
            "a key bound to hosts signs a request to no other host, and to none over plain http unless its binding takes it"
        );
        assert_eq!(
            Error::Expires.to_string(),
            "a presigned URL holds for at least a second and at most seven days"
        );
        assert_eq!(
            Error::Name.to_string(),
            "a region is not named in lower case from a letter, with letters, digits and `-` alone, or a service with ASCII letters, digits and `-` alone"
        );
        assert_eq!(
            Error::Url.to_string(),
            "the URL is not the address of a host over HTTP or HTTPS, or a base URL has a query or a fragment"
        );
    }

    #[test]
    fn a_name_is_letters_digits_and_dashes() {
        for name in ["eu-west-1", "dynamodb", "execute-api", "S3", "a"] {
            assert_eq!(named(name), Ok(name));
        }
        for name in ["", "eu west", "x@evil.example/", "eu_west", "ü", "a.b"] {
            assert_eq!(named(name), Err(Error::Name), "{name}");
        }
    }

    #[test]
    fn a_region_is_a_host_s_label_in_lower_case() {
        let longest = format!("a{}", "1".repeat(MOST_REGION - 1));
        for name in [
            "eu-west-1",
            "us-gov-west-1",
            "cn-north-1",
            "eusc-de-east-1",
            "us-isob-east-1",
            "auto",
            "a",
            "a--1",
            longest.as_str(),
        ] {
            assert!(is_region(name), "{name}");
            assert_eq!(region(name), Ok(name));
        }
        let long = format!("{longest}1");
        for name in [
            "",
            "EU-west-1",
            "eu-west-1A",
            "Eu",
            "1-west",
            "-eu",
            "eu-",
            "e-",
            "1",
            "-",
            "eu/west",
            "eu_west",
            "eu west",
            "eu-west-1.",
            "x@evil.example/",
            "ü",
            "eü",
            long.as_str(),
        ] {
            assert!(!is_region(name), "{name}");
            assert_eq!(region(name), Err(Error::Name), "{name}");
        }
    }
}
