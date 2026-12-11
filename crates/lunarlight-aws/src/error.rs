//! Why a request cannot be signed, or a service cannot be reached.

use std::fmt;

/// Why a request cannot be signed, or a service cannot be reached.
///
/// Neither quotes what it refused. A region or a service name that is not
/// one may be anything a caller passed in its place, and a URL may carry a
/// login.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// A region or a service is not named the way AWS names one: it is
    /// empty, or holds something other than ASCII letters, digits and `-`.
    /// Both stand in a host name and in a signature's scope, where anything
    /// else would change what they say.
    Name,
    /// A URL is not the address of a host over HTTP or HTTPS, or a base URL
    /// has a query or a fragment, after which no path can be added.
    Url,
    /// A presigned URL is asked to hold for no time, or for longer than the
    /// seven days AWS honours one for.
    Expires,
    /// The access key's id or the session token is empty, or holds a byte
    /// that is not printable ASCII or a space, or a space at an end, so the
    /// header it is written into cannot carry it as it is.
    Credentials,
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
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Name => {
                "a region or a service is not named with ASCII letters, digits and `-` alone"
            }
            Self::Url => {
                "the URL is not the address of a host over HTTP or HTTPS, or a base URL has a query or a fragment"
            }
            Self::Expires => {
                "a presigned URL holds for at least a second and at most seven days"
            }
            Self::Credentials => {
                "the access key's id or the session token holds a character its header cannot carry as it is written"
            }
        })
    }
}

impl std::error::Error for Error {}

/// Whether `name` can be a region's or a service's: what AWS names either
/// with, and nothing that would change a host name or a scope.
pub(crate) fn named(name: &str) -> Result<&str, Error> {
    let part = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
    if !name.is_empty() && name.bytes().all(part) {
        Ok(name)
    } else {
        Err(Error::Name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_has_its_name_and_its_sentence() {
        assert_eq!(Error::Name.kind(), "bad_name");
        assert_eq!(Error::Url.kind(), "bad_url");
        assert_eq!(Error::Expires.kind(), "bad_expires");
        assert_eq!(Error::Credentials.kind(), "bad_credentials");
        assert_eq!(
            Error::Credentials.to_string(),
            "the access key's id or the session token holds a character its header cannot carry as it is written"
        );
        assert_eq!(
            Error::Expires.to_string(),
            "a presigned URL holds for at least a second and at most seven days"
        );
        assert_eq!(
            Error::Name.to_string(),
            "a region or a service is not named with ASCII letters, digits and `-` alone"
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
}
