//! The challenge an API answers a request without a good access token with
//! (RFC 6750, section 3).

use crate::error::{Error, Reason};
use crate::refused::Refused;
use crate::resource::ProtectedResource;

/// What a challenge names as wrong with a request (RFC 6750, section 3.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BearerFault {
    /// The request is not one: it carries two tokens, or one it cannot be
    /// read from.
    InvalidRequest,
    /// The token expired, was revoked, is malformed or is no good for
    /// another reason.
    InvalidToken,
    /// The token is good and lacks a scope.
    InsufficientScope,
}

impl BearerFault {
    /// The error code it is written as.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::InvalidRequest => "invalid_request",
            Self::InvalidToken => "invalid_token",
            Self::InsufficientScope => "insufficient_scope",
        }
    }

    /// The status the request is answered with.
    #[must_use]
    pub const fn status(self) -> u16 {
        match self {
            Self::InvalidRequest => 400,
            Self::InvalidToken => 401,
            Self::InsufficientScope => 403,
        }
    }
}

/// The `Bearer` challenge an API writes into `WWW-Authenticate` (RFC 6750,
/// section 3), which tells a client what is wrong, the scope it needs, and
/// where the API says which servers issue its tokens (RFC 9728, section
/// 5.1).
///
/// A request that carries no token at all is challenged with no fault, as
/// section 3.1 asks: it was not told a token is needed. Why a token was
/// refused is not said beyond its fault, since an `error_description` that
/// tells a wrong audience from a wrong signature helps whoever forges one.
///
/// ```
/// use lunarlight_oauth::{BearerChallenge, BearerFault, ProtectedResource};
///
/// let api = ProtectedResource::new("https://api.example/notes")?;
/// let asked = BearerChallenge::new().resource(&api);
/// assert_eq!(asked.status(), 401);
/// assert_eq!(
///     asked.header()?,
///     r#"Bearer resource_metadata="https://api.example/.well-known/oauth-protected-resource/notes""#
/// );
///
/// let lacking = BearerChallenge::new()
///     .fault(BearerFault::InsufficientScope)
///     .scope("notes:write");
/// assert_eq!(lacking.status(), 403);
/// assert_eq!(
///     lacking.header()?,
///     r#"Bearer error="insufficient_scope", scope="notes:write""#
/// );
/// # Ok::<(), lunarlight_oauth::Error>(())
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BearerChallenge {
    realm: Option<String>,
    fault: Option<BearerFault>,
    scopes: Vec<String>,
    metadata: Option<String>,
}

impl BearerChallenge {
    /// The challenge that says no more than that a bearer token is needed.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// It, naming the `realm` that is protected.
    #[must_use]
    pub fn realm(mut self, realm: &str) -> Self {
        self.realm = Some(realm.to_owned());
        self
    }

    /// It, naming what is wrong with the request.
    #[must_use]
    pub const fn fault(mut self, fault: BearerFault) -> Self {
        self.fault = Some(fault);
        self
    }

    /// It, for a token that was refused: with the fault of
    /// [`Refused::fault`], and with none for one that was not checked,
    /// which no challenge answers.
    #[must_use]
    pub const fn refused(mut self, refused: &Refused) -> Self {
        self.fault = refused.fault();
        self
    }

    /// It, naming one more scope the request needs.
    #[must_use]
    pub fn scope(mut self, scope: &str) -> Self {
        self.scopes.push(scope.to_owned());
        self
    }

    /// It, naming where the metadata of `resource` is.
    #[must_use]
    pub fn resource(mut self, resource: &ProtectedResource) -> Self {
        self.metadata = Some(resource.metadata_url());
        self
    }

    /// The status its answer has: its fault's, and `401` with none.
    #[must_use]
    pub fn status(&self) -> u16 {
        self.fault.map_or(401, BearerFault::status)
    }

    /// The value of the `WWW-Authenticate` field: `realm`, `error`, `scope`
    /// and `resource_metadata`, those it has, in that order.
    ///
    /// # Errors
    ///
    /// [`Reason::Setting`] where the realm holds a character that is not
    /// printable ASCII, or a scope is empty or holds one that RFC 6749
    /// (section 3.3) leaves out of a scope: a space, a quote or a
    /// backslash.
    pub fn header(&self) -> Result<String, Error> {
        let printable = |text: &str| text.bytes().all(|byte| (b' '..=b'~').contains(&byte));
        if !self.realm.as_deref().is_none_or(printable)
            || !self.scopes.iter().all(|scope| is_scope(scope))
        {
            return Err(Error::new(Reason::Setting));
        }
        let scope = (!self.scopes.is_empty()).then(|| self.scopes.join(" "));
        let parameters: Vec<String> = [
            ("realm", self.realm.as_deref()),
            ("error", self.fault.map(BearerFault::name)),
            ("scope", scope.as_deref()),
            ("resource_metadata", self.metadata.as_deref()),
        ]
        .into_iter()
        .filter_map(|(name, value)| {
            let value = value?.replace('\\', "\\\\").replace('"', "\\\"");
            Some(format!("{name}=\"{value}\""))
        })
        .collect();
        Ok(format!("Bearer {}", parameters.join(", "))
            .trim_end()
            .to_owned())
    }
}

/// Whether `scope` is one scope (RFC 6749, section 3.3): printable ASCII
/// with no space, quote or backslash, and not empty.
pub(crate) fn is_scope(scope: &str) -> bool {
    !scope.is_empty()
        && scope
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'"' | b'\\'))
}

#[cfg(test)]
mod tests;
