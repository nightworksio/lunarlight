//! Why a request is not let in, or a sign-in is not taken.

use std::fmt;
use std::time::Duration;

use http::header::{RETRY_AFTER, WWW_AUTHENTICATE};
use http::{HeaderValue, StatusCode};
use lunarlight_moth::{Answer, Answered, FeatureRefusal, Refusal};

/// What it means that a request was refused for whoever sent it: nothing
/// it asked for was done.
pub(crate) const UNDONE: &str = "The request was not acted on.";

/// What it means that a sign-in was not taken: the person is not signed
/// in.
pub(crate) const SIGNED_OUT: &str = "The person is not signed in.";

/// What it means that a refusal is the application's own fault: nothing
/// was done, and sending the request again changes nothing until it is
/// mended.
pub(crate) const FAULTED: &str = "The request was not acted on: the fault is the application's.";

/// Why a request is not let in, or a sign-in, a session or a passkey is not
/// taken.
///
/// Each is its own kind, with the status it is answered with. Its sentence
/// says what was refused and never why in the words of the component that
/// refused it: a forger who is told that a signature held and a time did
/// not, or which check of a passkey failed, learns what to try next. The
/// component's own reason is kept beside it for the application's log, as
/// [`AuthRefusal::cause`] names it, and nothing a request carried is in
/// either.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum AuthRefusal {
    /// The request carries no bearer token, or credentials of another
    /// scheme: `401`, with a `Bearer` challenge.
    NoBearer,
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
    Exchange {
        /// Why `lunarlight-oauth` read no token.
        reason: lunarlight_oauth::Reason,
    },
    /// The `OpenID` provider's published keys could not be read, and none
    /// that is kept is the ID token's: a refusal, an answer that is no key
    /// set or is too long, or a request to wait. `502`.
    Keys {
        /// Why `lunarlight-oauth` read no keys.
        reason: lunarlight_oauth::Reason,
    },
    /// Nothing answered at the provider's endpoint. `502`.
    Unreachable,
    /// An `OpenID` provider answered with no ID token. `502`.
    NoIdToken,
    /// The ID token the provider answered with is not one the application
    /// takes. `401`.
    IdToken {
        /// Why `lunarlight-webhook` refused it.
        refused: lunarlight_webhook::Refused,
    },
    /// The browser's answer to a passkey ceremony does not hold. `401`.
    Passkey {
        /// Why `lunarlight-webauthn` refused it.
        reason: lunarlight_webauthn::Kind,
    },
    /// The address and the password sign nobody in: no account is kept by
    /// the address, the account has no password, or the password is
    /// another. Which of them is never said. `401`.
    Credentials,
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
    /// A setting of the application's is not one that can be used: a
    /// cookie's name, an endpoint, a key or a relying party; or an
    /// admission the application does not make, of the bearer tokens or
    /// the sessions a route takes. `500`.
    Setting {
        /// What the setting is of.
        what: &'static str,
    },
}

impl AuthRefusal {
    /// The refusal's kind, in `snake_case`: what a caller matches on,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::NoBearer => "no_bearer",
            Self::Bearer { .. } => "bearer",
            Self::BearerEnded => "bearer_ended",
            Self::NoSession => "no_session",
            Self::SessionIdle => "session_idle",
            Self::SessionExpired => "session_expired",
            Self::CrossOrigin => "cross_origin",
            Self::CsrfToken => "csrf_token",
            Self::NoFlow => "no_flow",
            Self::FlowExpired => "flow_expired",
            Self::State => "state",
            Self::Callback { .. } => "callback",
            Self::Denied { .. } => "denied",
            Self::Exchange { .. } => "exchange",
            Self::Keys { .. } => "provider_keys",
            Self::Unreachable => "unreachable",
            Self::NoIdToken => "no_id_token",
            Self::IdToken { .. } => "id_token",
            Self::Passkey { .. } => "passkey",
            Self::Credentials => "credentials",
            Self::Throttled { .. } => "throttled",
            Self::Unverified => "unverified",
            Self::PasswordShort => "password_short",
            Self::PasswordLong => "password_long",
            Self::Address => "address",
            Self::NoToken => "no_token",
            Self::TokenExpired => "token_expired",
            Self::Link { .. } => "link",
            Self::Accounts => "accounts",
            Self::Forbidden { .. } => "forbidden",
            Self::NotFound { .. } => "not_found",
            Self::Store { .. } => "store",
            Self::Unrandom => "unrandom",
            Self::Setting { .. } => "setting",
        }
    }

    /// The status the request is answered with.
    #[must_use]
    pub const fn status(&self) -> StatusCode {
        match self {
            Self::NoBearer
            | Self::Bearer { .. }
            | Self::BearerEnded
            | Self::NoSession
            | Self::SessionIdle
            | Self::SessionExpired
            | Self::IdToken { .. }
            | Self::Passkey { .. }
            | Self::Credentials => StatusCode::UNAUTHORIZED,
            Self::CrossOrigin
            | Self::CsrfToken
            | Self::Denied { .. }
            | Self::Unverified
            | Self::Forbidden { .. } => StatusCode::FORBIDDEN,
            Self::NotFound { .. } => StatusCode::NOT_FOUND,
            Self::NoFlow
            | Self::FlowExpired
            | Self::State
            | Self::Callback { .. }
            | Self::NoToken
            | Self::TokenExpired
            | Self::Link { .. } => StatusCode::BAD_REQUEST,
            Self::PasswordShort | Self::PasswordLong | Self::Address => {
                StatusCode::UNPROCESSABLE_ENTITY
            }
            Self::Throttled { .. } => StatusCode::TOO_MANY_REQUESTS,
            Self::Exchange { .. } | Self::Keys { .. } | Self::Unreachable | Self::NoIdToken => {
                StatusCode::BAD_GATEWAY
            }
            Self::Store { .. } | Self::Unrandom | Self::Accounts => StatusCode::SERVICE_UNAVAILABLE,
            Self::Setting { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The challenge its answer's `WWW-Authenticate` carries: `Bearer` for
    /// a request with no bearer token, and one that names the token
    /// invalid for a request whose token is refused (RFC 6750, section 3).
    /// None for any other: a session's cookie is no scheme of HTTP's, and
    /// a browser shows no prompt for it.
    #[must_use]
    pub const fn challenge(&self) -> Option<&'static str> {
        match self {
            Self::NoBearer => Some("Bearer"),
            Self::Bearer { .. } | Self::BearerEnded => Some("Bearer error=\"invalid_token\""),
            _ => None,
        }
    }

    /// The whole seconds its answer's `Retry-After` names: the wait of an
    /// [`AuthRefusal::Throttled`] that will go, rounded up, so that who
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
    pub const fn explanation(&self) -> [&'static str; 3] {
        [self.happened(), self.means(), self.remedy()]
    }

    /// What happened, as its explanation says it.
    const fn happened(&self) -> &'static str {
        match self {
            Self::NoBearer => "The request carries no bearer token.",
            Self::Bearer { .. } | Self::BearerEnded => "The request's bearer token was refused.",
            Self::NoSession => "The request carries no session.",
            Self::SessionIdle => "The session was left unused for too long.",
            Self::SessionExpired => "The session is older than it is kept.",
            Self::CrossOrigin => "The request was sent from another site.",
            Self::CsrfToken => "The request lacks its form's token.",
            Self::NoFlow => "No sign-in was begun in this browser that this answers.",
            Self::FlowExpired => "The sign-in was begun too long ago.",
            Self::State | Self::Callback { .. } => {
                "The answer the browser came back with cannot be taken."
            }
            Self::Denied { .. } => "The provider did not sign the person in.",
            Self::Exchange { .. } | Self::Keys { .. } | Self::Unreachable | Self::NoIdToken => {
                "The provider gave no answer that signs the person in."
            }
            Self::IdToken { .. } => "The provider's answer was refused.",
            Self::Passkey { .. } => "The passkey's answer was refused.",
            Self::Credentials => "The address and the password sign nobody in.",
            Self::Throttled { .. } => "Too much was asked for one address or account.",
            Self::Unverified => "The account's address is not verified.",
            Self::PasswordShort => "The password chosen is too short.",
            Self::PasswordLong => "The password chosen is too long.",
            Self::Address => "The address is empty or too long.",
            Self::NoToken => "The link's token opens nothing.",
            Self::TokenExpired => "The link was made too long ago.",
            Self::Link { .. } => "The link can no longer be used.",
            Self::Accounts => "The application could not reach its accounts.",
            Self::Forbidden { .. } => "The request asks for something its sender may not do.",
            Self::NotFound { .. } => "What the request asks for is not there.",
            Self::Store { .. } => "The application could not reach the store it keeps sign-ins in.",
            Self::Unrandom => "The application could not draw a random value.",
            Self::Setting { .. } => "The application is not set up to answer this.",
        }
    }

    /// What it means for whoever sent the request, as its explanation says
    /// it.
    const fn means(&self) -> &'static str {
        match self {
            Self::NoBearer
            | Self::Bearer { .. }
            | Self::BearerEnded
            | Self::CrossOrigin
            | Self::CsrfToken
            | Self::Throttled { .. }
            | Self::PasswordShort
            | Self::PasswordLong
            | Self::Address
            | Self::NoToken
            | Self::TokenExpired
            | Self::Accounts
            | Self::Forbidden { .. }
            | Self::NotFound { .. }
            | Self::Store { .. }
            | Self::Unrandom => UNDONE,
            Self::NoSession
            | Self::SessionIdle
            | Self::SessionExpired
            | Self::NoFlow
            | Self::FlowExpired
            | Self::State
            | Self::Callback { .. }
            | Self::Denied { .. }
            | Self::Exchange { .. }
            | Self::Keys { .. }
            | Self::Unreachable
            | Self::NoIdToken
            | Self::IdToken { .. }
            | Self::Passkey { .. }
            | Self::Credentials
            | Self::Unverified
            | Self::Link { .. } => SIGNED_OUT,
            Self::Setting { .. } => FAULTED,
        }
    }

    /// What to do about it, as its explanation says it.
    const fn remedy(&self) -> &'static str {
        match self {
            Self::NoBearer => "Send the request with a bearer token in its Authorization.",
            Self::Bearer { .. } | Self::BearerEnded => {
                "Send the request with an unexpired token the application issued for it."
            }
            Self::NoSession => "Sign in, and send the request again.",
            Self::SessionIdle | Self::SessionExpired => {
                "Sign in again, and send the request again."
            }
            Self::CrossOrigin => "Send the request from the application's own pages.",
            Self::CsrfToken => "Load the form again, and send it from there.",
            Self::NoFlow => "Begin the sign-in again, in the browser that finishes it.",
            Self::FlowExpired => "Begin the sign-in again, and finish it sooner.",
            Self::State | Self::Callback { .. } => "Begin the sign-in again.",
            Self::Denied { .. } => "Begin the sign-in again, and allow it at the provider.",
            Self::Exchange { .. } | Self::Keys { .. } | Self::Unreachable | Self::NoIdToken => {
                "Try again later; if it goes on, tell whoever runs the application."
            }
            Self::IdToken { .. } => {
                "Begin the sign-in again; if it goes on, tell whoever runs the application."
            }
            Self::Passkey { .. } => "Try again with a passkey registered for this application.",
            Self::Credentials => "Check the address and the password, and sign in again.",
            Self::Throttled { .. } => "Wait, and try again.",
            Self::Unverified => "Follow the link that was sent to the address, and sign in again.",
            Self::PasswordShort => "Choose a longer password.",
            Self::PasswordLong => "Choose a shorter password.",
            Self::Address => "Send the request with an address.",
            Self::NoToken => "Ask for a new link, and follow that one.",
            Self::TokenExpired => "Ask for a new link, and follow it sooner.",
            Self::Link { .. } => "Ask for a new link.",
            Self::Accounts | Self::Store { .. } | Self::Unrandom => "Try again later.",
            Self::Forbidden { .. } => "Ask whoever runs the application for the right to do it.",
            Self::NotFound { .. } => "Check the address, and send the request again.",
            Self::Setting { .. } => "Report it to whoever runs the application.",
        }
    }

    /// The reason of the component that refused, by its own name, for the
    /// application's log and never for the person: the token's kind, the
    /// OAuth reason, the ID token's refusal, the passkey's kind, why a
    /// link can no longer be used, the side the store failed on, the
    /// setting, or the ability a policy denied.
    /// None for a refusal of this crate's own, and for a thing a policy
    /// hid: an application may show a problem's detail, and that of a
    /// thing hidden is the one of a thing that is not there.
    #[must_use]
    pub const fn cause(&self) -> Option<&'static str> {
        match self {
            Self::Bearer { reason } => Some(reason.name()),
            Self::Callback { reason } | Self::Exchange { reason } | Self::Keys { reason } => {
                Some(reason.name())
            }
            Self::IdToken { refused } => Some(refused.kind()),
            Self::Passkey { reason } => Some(reason.name()),
            Self::Link { reason } => Some(reason.name()),
            Self::Store { failed } => Some(failed.name()),
            Self::Setting { what } => Some(*what),
            Self::Forbidden { ability } => Some(*ability),
            _ => None,
        }
    }
}

impl fmt::Display for AuthRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let sentence = match self {
            Self::NoBearer => "the request carries no bearer token",
            Self::Bearer { .. } => "the request's bearer token is not one the application takes",
            Self::BearerEnded => {
                "the request's bearer token is of before its subject's sessions were ended"
            }
            Self::NoSession => "the request carries no session the application holds",
            Self::SessionIdle => "the session was left unused for longer than it is kept",
            Self::SessionExpired => "the session is older than it is kept",
            Self::CrossOrigin => "the request was sent from another site",
            Self::CsrfToken => "the request carries no token of its session's form",
            Self::NoFlow => "no sign-in was begun in this browser that this answers",
            Self::FlowExpired => "the sign-in this answers was begun too long ago",
            Self::State => "the browser came back with another state than it was sent with",
            Self::Callback { .. } => "the browser came back without an answer that can be read",
            Self::Denied { .. } => "the provider would not sign the person in",
            Self::Exchange { .. } => "the provider answered with no token",
            Self::Keys { .. } => "the provider's keys could not be read",
            Self::Unreachable => "nothing answered at the provider",
            Self::NoIdToken => "the provider answered with no ID token",
            Self::IdToken { .. } => "the provider's ID token is not one the application takes",
            Self::Passkey { .. } => "the passkey's answer does not hold",
            Self::Credentials => "the address and the password sign nobody in",
            Self::Throttled { .. } => {
                "more was asked of one address or account than its limit holds"
            }
            Self::Unverified => "the account's address is not verified",
            Self::PasswordShort => "the password chosen is shorter than a password is here",
            Self::PasswordLong => "the password chosen is longer than a password is here",
            Self::Address => "the address is empty, or longer than an address is",
            Self::NoToken => "the link's token names nothing that is kept",
            Self::TokenExpired => "the link's token was made longer ago than it lasts",
            Self::Link { .. } => "the link can no longer be used",
            Self::Accounts => "the application's accounts did not answer",
            Self::Forbidden { .. } => "the request asks for what its sender may not do",
            Self::NotFound { .. } => "what the request asks for is not there",
            Self::Store { .. } => "the store the application keeps sign-ins in did not answer",
            Self::Unrandom => "the host gave no random bytes",
            Self::Setting { what } => {
                return write!(f, "the application's setting of the {what} cannot be used");
            }
        };
        f.write_str(sentence)
    }
}

/// Its kind and its component's reason, as its log line names them, and
/// nothing a provider wrote.
impl fmt::Debug for AuthRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthRefusal")
            .field("kind", &self.kind())
            .field("cause", &self.cause())
            .finish_non_exhaustive()
    }
}

impl std::error::Error for AuthRefusal {}

/// The refusal as the core answers it: its kind, its status, its sentence,
/// its component's reason for the log, its challenge or its `Retry-After`
/// where it has one, and its explanation, the refusal itself kept for an application that names
/// a code for it.
impl From<AuthRefusal> for FeatureRefusal {
    fn from(refusal: AuthRefusal) -> Self {
        let [what, means, todo] = refusal.explanation();
        let (kind, status, cause) = (refusal.kind(), refusal.status(), refusal.cause());
        let (challenge, retry_after) = (refusal.challenge(), refusal.retry_after());
        let refused = Self::new(refusal, kind, status)
            .because(cause)
            .explained(what, means, todo);
        let refused = match challenge {
            Some(challenge) => {
                refused.header(WWW_AUTHENTICATE, HeaderValue::from_static(challenge))
            }
            None => refused,
        };
        match retry_after {
            Some(seconds) => refused.header(RETRY_AFTER, HeaderValue::from(seconds)),
            None => refused,
        }
    }
}

impl From<AuthRefusal> for Refusal {
    fn from(refusal: AuthRefusal) -> Self {
        Self::from(FeatureRefusal::from(refusal))
    }
}

/// A refusal answers through the application's pipeline, as each of the
/// core's does: as a problem document of the type `about:blank`, or under
/// the code the application names for it with `App::codes`, which keeps
/// the status the code is declared with; with its challenge, where it has
/// one; and with a line in the log that names its kind, its sentence and
/// its component's reason.
impl Answer for AuthRefusal {
    fn answer(self) -> Answered {
        FeatureRefusal::from(self).answer()
    }
}

/// A store that failed, as a refusal: the side it failed on, and none of
/// what it said, which may quote a key.
pub(crate) fn stored(error: &lunarlight_store::StoreError) -> AuthRefusal {
    AuthRefusal::Store {
        failed: error.failed(),
    }
}

#[cfg(test)]
pub(crate) mod tests;
