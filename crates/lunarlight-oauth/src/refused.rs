//! Why an access token is not taken.

use lunarlight_crypto::jws::JwsError;
use lunarlight_said::Message;

use crate::bearer::BearerFault;
use crate::error::{Error, Reason};
use crate::messages;

/// Why an access token is not taken.
///
/// Each but the last is the token's own fault. Which it was is for the
/// API's log: whoever presented the token is told what
/// [`fault`](Self::fault) says, which is the same for every one but a scope
/// that is missing. [`AccessTokenError::Unchecked`] says nothing of the token, which
/// was not checked, as its issuer could not be asked.
///
/// It names what is wrong and never a part of the token.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AccessTokenError {
    /// It is not in its form: no JWS in the compact form, one whose header
    /// marks a member as critical, claims that are no JSON object, one that
    /// names a member twice, lacks a claim RFC 9068 requires or has one of
    /// another type; or a text that is no bearer token.
    Malformed,
    /// It does not say it is an access token: its `typ` is not `at+jwt`, as
    /// an ID token's is not, or nothing the issuer's
    /// [`TokenForm`](crate::TokenForm) names tells it from an ID token; or
    /// its issuer says it is of another type.
    Type,
    /// It is signed with an algorithm the API does not take.
    Algorithm,
    /// It is of no issuer the API names, or its issuer does not say so.
    Issuer,
    /// It is bound to a key, by a `cnf` or as a `DPoP` token (RFC 9449), and
    /// so is no bearer token: whoever holds it has to prove the key, and
    /// nothing here checks that.
    Bound,
    /// It is not meant for the API.
    Audience,
    /// It has expired.
    Expired,
    /// It is not valid yet, or was issued in the future.
    NotYet,
    /// It names a key its issuer does not publish.
    UnknownKey,
    /// The key it names is not one for its algorithm, or cannot be used.
    UnfitKey,
    /// Its signature is not its key's.
    Signature,
    /// Its issuer says it is not active: it expired, was revoked, or is
    /// none the issuer knows (RFC 7662, section 2.2).
    Inactive,
    /// It is good, and lacks a scope that was asked for.
    Scope,
    /// It could not be checked: the keys of its issuer could not be
    /// fetched, or its issuer did not answer what it was asked, as the
    /// error says. The API answers that it cannot serve the request, and
    /// not that the token is bad.
    Unchecked(Box<Error>),
}

impl AccessTokenError {
    /// The refusal's name, in `snake_case`: the word a vector expects, the
    /// same in every language whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Malformed => "malformed",
            Self::Type => "wrong_type",
            Self::Algorithm => "wrong_algorithm",
            Self::Issuer => "wrong_issuer",
            Self::Bound => "bound",
            Self::Audience => "wrong_audience",
            Self::Expired => "expired",
            Self::NotYet => "not_yet_valid",
            Self::UnknownKey => "unknown_key",
            Self::UnfitKey => "unfit_key",
            Self::Signature => "wrong_signature",
            Self::Inactive => "inactive",
            Self::Scope => "insufficient_scope",
            Self::Unchecked(_) => "unchecked",
        }
    }

    /// What the API's challenge names as wrong (RFC 6750, section 3.1):
    /// nothing for a token that was not checked, whose request is answered
    /// with a server's error and no challenge.
    #[must_use]
    pub const fn fault(&self) -> Option<BearerFault> {
        match self {
            Self::Unchecked(_) => None,
            Self::Scope => Some(BearerFault::InsufficientScope),
            _ => Some(BearerFault::InvalidToken),
        }
    }

    /// Why it could not be checked, where it could not.
    #[must_use]
    pub fn unchecked(&self) -> Option<&Error> {
        match self {
            Self::Unchecked(error) => Some(error),
            _ => None,
        }
    }
}

/// A key that was asked for and is not there is the token's fault, and
/// every other reason is why it could not be checked.
impl From<Error> for AccessTokenError {
    fn from(error: Error) -> Self {
        match error.reason() {
            Reason::UnknownKey => Self::UnknownKey,
            Reason::UnfitKey => Self::UnfitKey,
            _ => Self::Unchecked(Box::new(error)),
        }
    }
}

/// A refusal `crypto` adds later is a token not in its form until it is
/// named here.
impl From<JwsError> for AccessTokenError {
    fn from(error: JwsError) -> Self {
        match error {
            JwsError::Algorithm => Self::Algorithm,
            JwsError::UnknownKey => Self::UnknownKey,
            JwsError::UnfitKey | JwsError::UnusableKey => Self::UnfitKey,
            JwsError::WrongSignature => Self::Signature,
            _ => Self::Malformed,
        }
    }
}

impl AccessTokenError {
    fn message(&self) -> Message<'_> {
        match self {
            Self::Malformed => messages::refused_malformed(),
            Self::Type => messages::refused_wrong_type(),
            Self::Algorithm => messages::refused_wrong_algorithm(),
            Self::Issuer => messages::refused_wrong_issuer(),
            Self::Bound => messages::refused_bound(),
            Self::Audience => messages::refused_wrong_audience(),
            Self::Expired => messages::refused_expired(),
            Self::NotYet => messages::refused_not_yet_valid(),
            Self::UnknownKey => messages::refused_unknown_key(),
            Self::UnfitKey => messages::refused_unfit_key(),
            Self::Signature => messages::refused_wrong_signature(),
            Self::Inactive => messages::refused_inactive(),
            Self::Scope => messages::refused_insufficient_scope(),
            Self::Unchecked(error) => messages::refused_unchecked(&**error),
        }
    }
}

lunarlight_said::says!(AccessTokenError);

impl std::error::Error for AccessTokenError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.unchecked()
            .map(|error| error as &(dyn std::error::Error + 'static))
    }
}

#[cfg(test)]
mod tests;
