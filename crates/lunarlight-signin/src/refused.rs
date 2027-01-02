//! Why a request is not let in, or a sign-in is not taken.

use std::borrow::Cow;
use std::fmt;
use std::time::Duration;

use http::StatusCode;
#[cfg(feature = "access-key")]
use lunarlight_oauth::{BearerChallenge, BearerFault};
use lunarlight_said::Sentence;

pub(crate) mod said;

use said::Said;

/// Why a request is not let in, or a sign-in, a session or a passkey is not
/// taken.
///
/// Each is its own kind, with the status it is answered with. Its sentence
/// says what was refused and never why in the words of the component that
/// refused it: a forger who is told that a signature held and a time did
/// not, or which check of a passkey failed, learns what to try next. The
/// component's own reason is kept beside it for the application's log, as
/// [`SignInRefusal::cause`] names it, and nothing a request carried is in
/// either.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SignInRefusal {
    /// The request carries no bearer token, or credentials of another
    /// scheme: `401`, with a `Bearer` challenge that names the scopes its
    /// route needs, where it needs any.
    NoBearer {
        /// The scopes the route needs of the credential it asks for: none
        /// where what refused it does not know the route.
        needs: &'static [&'static str],
    },
    /// The request's `Authorization` cannot be read, is there twice, or is
    /// of the `Bearer` scheme with no token. `400`, with a `Bearer` challenge
    /// naming the request invalid (RFC 6750, section 3.1).
    Unread,
    /// The request's bearer token is not one the application takes:
    /// malformed, forged, for another purpose, or out of its time. `401`,
    /// with a `Bearer` challenge naming the token invalid.
    Bearer {
        /// Why `lunarlight-token` refused it.
        reason: lunarlight_token::Kind,
    },
    /// The request's bearer token was issued no later than its subject's
    /// sessions were last all ended, as by a password that was reset.
    /// `401`, with a `Bearer` challenge naming the token invalid.
    BearerEnded,
    /// The access key the request carries is not one that is taken:
    /// mistyped, never made or revoked, out of its time, or of before its
    /// holder's sessions were ended. Which of them is never said to whoever
    /// carries it. `401`, with a `Bearer` challenge naming it invalid.
    #[cfg(feature = "access-key")]
    AccessKey {
        /// Why, for the application's log.
        reason: crate::access_key::KeyFault,
    },
    /// An access key is not made as it was asked for. `422`.
    #[cfg(feature = "access-key")]
    Unmade {
        /// Why, for the application to say to whoever asked.
        reason: crate::access_key::Unmade,
    },
    /// The credential the request carries holds, and lacks a scope its route
    /// asks for. `403`, with a `Bearer` challenge that names the scopes
    /// (RFC 6750, section 3.1).
    #[cfg(feature = "access-key")]
    Scope {
        /// Every scope the route asks for.
        needs: &'static [&'static str],
    },
    /// The request carries no session cookie, two of them, or one that
    /// names no session: never begun here, or ended. `401`.
    NoSession,
    /// The session was not used for longer than its idle time, and is
    /// ended. `401`.
    SessionIdle,
    /// The session is older than its absolute lifetime, and is ended.
    /// `401`.
    SessionExpired,
    /// A request that changes something was sent from another site, as
    /// its `Sec-Fetch-Site` or its `Origin` says. `403`.
    CrossOrigin,
    /// A request that changes something, from a client that said nothing
    /// of where it was sent from, carries no synchronizer token or another
    /// than its session's. `403`.
    CsrfToken,
    /// What a browser came back with names no sign-in or ceremony begun in
    /// this browser: its cookie is missing, names none, or names one that
    /// was answered already. `400`.
    NoFlow,
    /// The sign-in or the ceremony a browser came back to was begun longer
    /// ago than it lasts. `400`.
    FlowExpired,
    /// The browser came back from the provider with another state than the
    /// one it was sent with, or with none. `400`.
    State,
    /// The browser came back from the provider with an answer that is not
    /// one: no code, a parameter given twice, or another issuer. `400`.
    #[cfg(feature = "oauth")]
    Callback {
        /// Why `lunarlight-oauth` refused it.
        reason: lunarlight_oauth::Reason,
    },
    /// The provider would not sign the person in: they refused, or the
    /// device's codes ran out. `403`.
    Denied {
        /// The code the provider named it by, where it named one OAuth
        /// writes: a short word of lower-case letters and `_`, such as
        /// `access_denied`.
        code: Option<String>,
    },
    /// The provider's token endpoint answered with no token: a refusal, an
    /// answer that cannot be read, or a request to wait. `502`.
    #[cfg(feature = "oauth")]
    Exchange {
        /// Why `lunarlight-oauth` read no token.
        reason: lunarlight_oauth::Reason,
        /// The code a refusal was named by, where it named one OAuth
        /// writes: a short word of lower-case letters and `_`, such as
        /// `invalid_grant`. It tells a client secret that is wrong from a
        /// code that ran out, in the application's log; like a denial's,
        /// it is in neither its sentence nor its `Debug`, which say what
        /// this crate says and nothing a provider wrote.
        code: Option<String>,
    },
    /// The `OpenID` provider's published keys could not be read, and none
    /// that is kept is the ID token's: a refusal, an answer that is no key
    /// set or is too long, or a request to wait. `502`.
    #[cfg(feature = "oauth")]
    Keys {
        /// Why `lunarlight-oauth` read no keys.
        reason: lunarlight_oauth::Reason,
        /// The code a refusal was named by, where it named one OAuth
        /// writes, as an [`Exchange`](Self::Exchange) keeps it, and in
        /// neither its sentence nor its `Debug` for the same reason.
        code: Option<String>,
    },
    /// The `OpenID` provider's `UserInfo` endpoint, asked for the claims an
    /// ID token lacked, answered with none: a refusal, an answer that is no
    /// JSON object, is too long or names no subject, or a request to wait.
    /// `502`.
    #[cfg(feature = "oauth")]
    UserInfo {
        /// Why its answer was not read, in `lunarlight-oauth`'s words.
        reason: lunarlight_oauth::Reason,
    },
    /// The `OpenID` provider's `UserInfo` endpoint answered of another subject
    /// than the ID token's, so its claims are of someone else and none is
    /// used (`OpenID` Connect Core 1.0, section 5.3.4). `401`.
    #[cfg(feature = "oauth")]
    UserInfoSubject,
    /// Nothing answered at the provider's endpoint. `502`.
    Unreachable,
    /// An `OpenID` provider answered with no ID token. `502`.
    NoIdToken,
    /// The ID token the provider answered with is not one the application
    /// takes. `401`.
    #[cfg(feature = "oauth")]
    IdToken {
        /// Why `lunarlight-openid` refused it.
        refused: lunarlight_openid::TokenError,
    },
    /// The browser's answer to a passkey ceremony does not hold. `401`.
    #[cfg(feature = "passkey")]
    Passkey {
        /// Why `lunarlight-webauthn` refused it.
        reason: lunarlight_webauthn::Kind,
    },
    /// The address and the password sign nobody in: no account is kept by
    /// the address, the account has no password, or the password is
    /// another. Which of them is never said. `401`.
    Credentials,
    /// The code given does not confirm the sign-in, or the enrolment: it is
    /// another, it was taken before, or its time is past. Which of them is
    /// never said. `401`.
    SecondFactor,
    /// The account has no second factor that is asked about: none is kept,
    /// and no enrolment waits for its first code. `400`.
    NoFactor,
    /// What the request asks for changes what the account is proven by, and
    /// its holder signed in too long ago for it. `401`.
    NotFresh,
    /// More was asked of one address or one account than its limit lets
    /// through: passwords tried, or mails asked for. `429`, with a
    /// `Retry-After` where waiting helps.
    Throttled {
        /// How long until one more is let through, where one ever is.
        wait: Option<Duration>,
    },
    /// The password holds, and the account's address is not verified,
    /// in an application that signs in verified accounts alone. It is
    /// said to whoever holds the password and to nobody else. `403`.
    Unverified,
    /// The password chosen is shorter than a password is here. `422`.
    PasswordShort,
    /// The password chosen is longer than a password is here, or than
    /// its way of hashing reads. `422`.
    PasswordLong,
    /// The address is empty, or longer than an address is. `422`.
    Address,
    /// The token of a link names nothing kept: it was never made, was
    /// used already, was made for something else, or was made before
    /// what it opens changed. `400`.
    NoToken,
    /// The token of a link was made longer ago than it lasts. `400`.
    TokenExpired,
    /// The link a person followed to sign in can no longer be used:
    /// forged, made for something else, out of its time, followed
    /// before, or of before its subject's sessions were ended. Which of
    /// them is never said to whoever followed it. `400`.
    Link {
        /// Why, for the application's log.
        reason: crate::magic::Unusable,
    },
    /// The application's accounts did not answer. `503`.
    Accounts,
    /// A policy of the application's denies who asks what the request
    /// asks for. `403`.
    Forbidden {
        /// The ability the policy rules of, as the application names it.
        ability: &'static str,
    },
    /// What the request asks for is not there, or a policy of the
    /// application's hides it from who asks. The two are answered and
    /// logged as one, so that neither says which it was. `404`.
    NotFound {
        /// The ability of the policy that hid it, where one did: for the
        /// application's own reading, and in no answer and no log line.
        hidden: Option<&'static str>,
    },
    /// The store the application keeps sign-ins in did not answer: its
    /// sessions, its sign-ins' flows, its devices' and its passkeys'
    /// ceremonies. `503`.
    Store {
        /// The side it failed on.
        failed: lunarlight_store::FailedKind,
    },
    /// The host gave no random bytes, and nothing guessable is made in
    /// their place. `503`.
    Unrandom,
    /// A cookie that holds its session or its sign-in itself would be longer
    /// than a browser is bound to keep, so it is not set: a browser that lets
    /// one go says nothing of it. `500`.
    Overfull {
        /// Which cookie.
        what: &'static str,
    },
    /// A setting of the application's is not one that can be used: a
    /// cookie's name, an endpoint, a key or a relying party; or an
    /// admission the application does not make, of the bearer tokens or
    /// the sessions a route takes. `500`.
    Setting {
        /// What the setting is of.
        what: &'static str,
    },
}

impl SignInRefusal {
    /// The refusal's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.said().kind
    }

    /// The status the request is answered with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        self.said().status
    }

    /// The challenge its answer's `WWW-Authenticate` carries: `Bearer` for
    /// a request with no bearer token, with the scopes its route needs, one
    /// that names the request invalid where its credentials cannot be read,
    /// one that names the token invalid for
    /// a request whose token or access key is refused, and one that names
    /// the scopes a route asks for where a credential lacks one (RFC 6750,
    /// section 3). None for any other: a session's cookie is no scheme of
    /// HTTP's, and a browser shows no prompt for it.
    #[must_use]
    pub fn challenge(&self) -> Option<Cow<'static, str>> {
        match self {
            #[cfg(feature = "access-key")]
            Self::NoBearer {
                needs: needs @ [_, ..],
            } => challenged(BearerChallenge::new(), needs),
            Self::NoBearer { .. } => Some(Cow::Borrowed("Bearer")),
            Self::Unread => Some(Cow::Borrowed("Bearer error=\"invalid_request\"")),
            Self::Bearer { .. } | Self::BearerEnded => {
                Some(Cow::Borrowed("Bearer error=\"invalid_token\""))
            }
            #[cfg(feature = "access-key")]
            Self::AccessKey { .. } => {
                let invalid = BearerChallenge::new().fault(BearerFault::InvalidToken);
                challenged(invalid, &[])
            }
            #[cfg(feature = "access-key")]
            Self::Scope { needs } => {
                let lacking = BearerChallenge::new().fault(BearerFault::InsufficientScope);
                challenged(lacking, needs)
            }
            _ => None,
        }
    }

    /// The whole seconds its answer's `Retry-After` names: the wait of an
    /// [`SignInRefusal::Throttled`] that will go, rounded up, so that who
    /// waits as long finds it let through. None for any other.
    #[must_use]
    pub fn retry_after(&self) -> Option<u64> {
        if let Self::Throttled { wait: Some(wait) } = self {
            let part = u64::from(wait.subsec_nanos() > 0);
            return Some(wait.as_secs().saturating_add(part));
        }
        None
    }

    /// What happened, what it means and what to do, in words a person can
    /// act on, as it explains itself as a problem: it names no reason of
    /// the component that refused it.
    #[must_use]
    pub fn explanation(&self) -> [&'static str; 3] {
        // None of them takes an argument, so each is there whole.
        self.explained()
            .map(|sentence| sentence.fixed().unwrap_or_default())
    }

    /// The same three as messages of the crate's catalog, each with its id,
    /// for whoever tells them in the language of their reader.
    #[must_use]
    pub fn explained(&self) -> [Sentence<'static>; 3] {
        self.said().explained.map(|message| message())
    }

    /// Its sentence as a message, or nothing for a [`Setting`](Self::Setting):
    /// that one names a part of the application, which has a name in English
    /// alone, so it is told in English whole.
    #[must_use]
    pub fn sentence(&self) -> Option<Sentence<'static>> {
        self.said().sentence.map(|message| message())
    }

    /// The row of the table that says what it says.
    const fn said(&self) -> &'static Said {
        match self {
            Self::NoBearer { .. } => &said::NO_BEARER,
            Self::Unread => &said::UNREAD,
            Self::Bearer { .. } => &said::BEARER,
            Self::BearerEnded => &said::BEARER_ENDED,
            #[cfg(feature = "access-key")]
            Self::AccessKey { .. } => &said::ACCESS_KEY,
            #[cfg(feature = "access-key")]
            Self::Unmade { .. } => &said::UNMADE,
            #[cfg(feature = "access-key")]
            Self::Scope { .. } => &said::SCOPE,
            Self::NoSession => &said::NO_SESSION,
            Self::SessionIdle => &said::SESSION_IDLE,
            Self::SessionExpired => &said::SESSION_EXPIRED,
            Self::CrossOrigin => &said::CROSS_ORIGIN,
            Self::CsrfToken => &said::CSRF_TOKEN,
            Self::NoFlow => &said::NO_FLOW,
            Self::FlowExpired => &said::FLOW_EXPIRED,
            Self::State => &said::STATE,
            #[cfg(feature = "oauth")]
            Self::Callback { .. } => &said::CALLBACK,
            Self::Denied { .. } => &said::DENIED,
            #[cfg(feature = "oauth")]
            Self::Exchange { .. } => &said::EXCHANGE,
            #[cfg(feature = "oauth")]
            Self::Keys { .. } => &said::KEYS,
            #[cfg(feature = "oauth")]
            Self::UserInfo { .. } => &said::USER_INFO,
            #[cfg(feature = "oauth")]
            Self::UserInfoSubject => &said::USER_INFO_SUBJECT,
            Self::Unreachable => &said::UNREACHABLE,
            Self::NoIdToken => &said::NO_ID_TOKEN,
            #[cfg(feature = "oauth")]
            Self::IdToken { .. } => &said::ID_TOKEN,
            #[cfg(feature = "passkey")]
            Self::Passkey { .. } => &said::PASSKEY,
            Self::Credentials => &said::CREDENTIALS,
            Self::SecondFactor => &said::SECOND_FACTOR,
            Self::NoFactor => &said::NO_FACTOR,
            Self::NotFresh => &said::NOT_FRESH,
            Self::Throttled { .. } => &said::THROTTLED,
            Self::Unverified => &said::UNVERIFIED,
            Self::PasswordShort => &said::PASSWORD_SHORT,
            Self::PasswordLong => &said::PASSWORD_LONG,
            Self::Address => &said::ADDRESS,
            Self::NoToken => &said::NO_TOKEN,
            Self::TokenExpired => &said::TOKEN_EXPIRED,
            Self::Link { .. } => &said::LINK,
            Self::Accounts => &said::ACCOUNTS,
            Self::Forbidden { .. } => &said::FORBIDDEN,
            Self::NotFound { .. } => &said::NOT_FOUND,
            Self::Store { .. } => &said::STORE,
            Self::Unrandom => &said::UNRANDOM,
            Self::Overfull { .. } => &said::OVERFULL,
            Self::Setting { .. } => &said::SETTING,
        }
    }

    /// The reason of the component that refused, by its own name, for the
    /// application's log and never for the person: the token's kind, the
    /// OAuth reason, the ID token's refusal, the passkey's kind, why a
    /// link can no longer be used, why an access key is not taken or not
    /// made, the side the store failed on, the cookie that is too long, the
    /// setting, or the ability a policy denied.
    /// None for a refusal of this crate's own, and for a thing a policy
    /// hid: an application may show a problem's detail, and that of a
    /// thing hidden is the one of a thing that is not there.
    #[must_use]
    pub const fn cause(&self) -> Option<&'static str> {
        match self {
            Self::Bearer { reason } => Some(reason.name()),
            #[cfg(feature = "access-key")]
            Self::AccessKey { reason } => Some(reason.name()),
            #[cfg(feature = "access-key")]
            Self::Unmade { reason } => Some(reason.name()),
            #[cfg(feature = "oauth")]
            Self::Callback { reason }
            | Self::Exchange { reason, .. }
            | Self::Keys { reason, .. }
            | Self::UserInfo { reason } => Some(reason.name()),
            #[cfg(feature = "oauth")]
            Self::IdToken { refused } => Some(refused.kind()),
            #[cfg(feature = "passkey")]
            Self::Passkey { reason } => Some(reason.name()),
            Self::Link { reason } => Some(reason.name()),
            Self::Store { failed } => Some(failed.name()),
            Self::Overfull { what } | Self::Setting { what } => Some(*what),
            Self::Forbidden { ability } => Some(*ability),
            _ => None,
        }
    }
}

/// Its sentence; a setting's names what it is of.
impl fmt::Display for SignInRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Setting { what } = self {
            return write!(f, "the application's setting of the {what} cannot be used");
        }
        self.sentence()
            .map_or(Ok(()), |said| f.write_str(said.english()))
    }
}

/// Its kind and its component's reason, as its log line names them, and
/// nothing a provider wrote.
impl fmt::Debug for SignInRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SignInRefusal")
            .field("kind", &self.kind())
            .field("cause", &self.cause())
            .finish_non_exhaustive()
    }
}

impl std::error::Error for SignInRefusal {}

/// `challenge`, naming `scopes` as well, as `oauth` writes one; none where a
/// scope is one no challenge can name.
#[cfg(feature = "access-key")]
fn challenged(challenge: BearerChallenge, scopes: &[&str]) -> Option<Cow<'static, str>> {
    let challenge = scopes.iter().fold(challenge, |all, scope| all.scope(scope));
    challenge.header().ok().map(Cow::Owned)
}

/// A token endpoint that gave no token, as a refusal: why, and the code
/// its refusal was named by, which `lunarlight-oauth` keeps only where it
/// is one OAuth writes.
#[cfg(feature = "oauth")]
pub(crate) fn exchanged(error: &lunarlight_oauth::Error) -> SignInRefusal {
    SignInRefusal::Exchange {
        reason: error.reason(),
        code: error.code().map(str::to_owned),
    }
}

/// A store that failed, as a refusal: the side it failed on, and none of
/// what it said, which may quote a key.
pub(crate) fn stored(error: &lunarlight_store::StoreError) -> SignInRefusal {
    SignInRefusal::Store {
        failed: error.failed(),
    }
}

#[cfg(test)]
pub(crate) mod tests;
