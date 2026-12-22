//! How the credential a contract's operations are sent with is carried:
//! the header a client sends it in, never the text itself, which only the
//! client's caller holds.

/// How each client sends the credential its caller gives it, on each
/// operation that is not [`public`](crate::Operation::public): in a header
/// of its own, or as a bearer token.
///
/// It names the header and never holds a credential, so a contract is
/// written, printed and compared as any other. Each client holds the text
/// its caller gives it out of what it prints.
///
/// ```
/// use lunarlight_moth_contract::{Carrier, Contract};
///
/// let contract = Contract::new().guarded_by(Carrier::header("X-Token"))?;
/// assert_eq!(contract.carrier(), Some(&Carrier::header("x-token")));
/// assert_eq!(Carrier::bearer().header_name(), "authorization");
/// # Ok::<(), lunarlight_moth_contract::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carrier {
    /// The header it is sent in, in lower case.
    name: String,
    /// Whether it is sent as `Bearer` and the text, as RFC 6750 writes one.
    bearer: bool,
}

impl Carrier {
    /// The text itself, in the header `name`, as `OpenAPI` writes a key of
    /// `apiKey` in a header. A header's name is one whatever its case, so
    /// it is held in lower case, as HTTP/2 writes it.
    #[must_use]
    pub fn header(name: &str) -> Self {
        Self {
            name: name.to_ascii_lowercase(),
            bearer: false,
        }
    }

    /// `Bearer` and the text, in `authorization`, as RFC 6750 writes a
    /// bearer token and `OpenAPI` a scheme of `http` and `bearer`.
    #[must_use]
    pub fn bearer() -> Self {
        Self {
            name: AUTHORIZATION.to_owned(),
            bearer: true,
        }
    }

    /// The header it is sent in, in lower case.
    #[must_use]
    pub fn header_name(&self) -> &str {
        &self.name
    }

    /// Whether it is sent as a bearer token, `Bearer` and the text.
    #[must_use]
    pub const fn is_bearer(&self) -> bool {
        self.bearer
    }

    /// Whether its header is one a credential can be sent in: a name as
    /// RFC 9110 writes a field's, and none a client or HTTP writes itself.
    pub(crate) fn sendable(&self) -> bool {
        token(&self.name) && !WRITTEN.contains(&self.name.as_str())
    }
}

/// Whether `text` is a token as RFC 9110 writes one: the name of a field,
/// or each half of a media type.
pub(crate) fn token(text: &str) -> bool {
    let held = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte);
    !text.is_empty() && text.bytes().all(held)
}

/// The header a bearer token is sent in.
const AUTHORIZATION: &str = "authorization";

/// The headers a client writes itself, or HTTP does, which a credential
/// sent in one would be lost in or clash with.
const WRITTEN: [&str; 7] = [
    "accept",
    "connection",
    "content-length",
    "content-type",
    "host",
    "te",
    "transfer-encoding",
];

#[cfg(test)]
mod tests;
