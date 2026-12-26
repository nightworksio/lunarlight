//! What each refusal says: a row for each, its kind, its status, its
//! sentence and its explanation side by side.

use http::StatusCode;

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

/// What one refusal says.
pub(crate) struct Said {
    /// Its kind, in `snake_case`.
    pub(crate) kind: &'static str,
    /// The status it is answered with.
    pub(crate) status: StatusCode,
    /// Its sentence, for the log.
    pub(crate) sentence: &'static str,
    /// What happened, what it means and what to do, for a person.
    pub(crate) explained: [&'static str; 3],
}

pub(crate) const NO_BEARER: Said = Said {
    kind: "no_bearer",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the request carries no bearer token",
    explained: [
        "The request carries no bearer token.",
        UNDONE,
        "Send the request with a bearer token in its Authorization.",
    ],
};

pub(crate) const UNREAD: Said = Said {
    kind: "unread_authorization",
    status: StatusCode::BAD_REQUEST,
    sentence: "the request's credentials cannot be read",
    explained: [
        "The request's credentials cannot be read.",
        UNDONE,
        "Send one Authorization, of the word Bearer and one credential.",
    ],
};

pub(crate) const BEARER: Said = Said {
    kind: "bearer",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the request's bearer token is not one the application takes",
    explained: [
        "The request's bearer token was refused.",
        UNDONE,
        "Send the request with an unexpired token the application issued for it.",
    ],
};

pub(crate) const BEARER_ENDED: Said = Said {
    kind: "bearer_ended",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the request's bearer token is of before its subject's sessions were ended",
    explained: [
        "The request's bearer token was refused.",
        UNDONE,
        "Send the request with an unexpired token the application issued for it.",
    ],
};

#[cfg(feature = "access-key")]
pub(crate) const ACCESS_KEY: Said = Said {
    kind: "access_key",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the request's access key is not one the application takes",
    explained: [
        "The request's access key was refused.",
        UNDONE,
        "Send the request with a key that is in its holder's list and whose time is not up.",
    ],
};

#[cfg(feature = "access-key")]
pub(crate) const UNMADE: Said = Said {
    kind: "access_key_unmade",
    status: StatusCode::UNPROCESSABLE_ENTITY,
    sentence: "the access key is not made as it was asked for",
    explained: [
        "The access key was not made.",
        UNDONE,
        "Check its name, how long it lasts, that you have each of its scopes, and how many keys you hold.",
    ],
};

#[cfg(feature = "access-key")]
pub(crate) const SCOPE: Said = Said {
    kind: "insufficient_scope",
    status: StatusCode::FORBIDDEN,
    sentence: "the request's credential lacks a scope that is asked for",
    explained: [
        "The request's key or token does not have a scope this asks for.",
        UNDONE,
        "Send the request with a key or a token that has the scopes the challenge names.",
    ],
};

pub(crate) const NO_SESSION: Said = Said {
    kind: "no_session",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the request carries no session the application holds",
    explained: [
        "The request carries no session.",
        SIGNED_OUT,
        "Sign in, and send the request again.",
    ],
};

pub(crate) const SESSION_IDLE: Said = Said {
    kind: "session_idle",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the session was left unused for longer than it is kept",
    explained: [
        "The session was left unused for too long.",
        SIGNED_OUT,
        "Sign in again, and send the request again.",
    ],
};

pub(crate) const SESSION_EXPIRED: Said = Said {
    kind: "session_expired",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the session is older than it is kept",
    explained: [
        "The session is older than it is kept.",
        SIGNED_OUT,
        "Sign in again, and send the request again.",
    ],
};

pub(crate) const CROSS_ORIGIN: Said = Said {
    kind: "cross_origin",
    status: StatusCode::FORBIDDEN,
    sentence: "the request was sent from another site",
    explained: [
        "The request was sent from another site.",
        UNDONE,
        "Send the request from the application's own pages.",
    ],
};

pub(crate) const CSRF_TOKEN: Said = Said {
    kind: "csrf_token",
    status: StatusCode::FORBIDDEN,
    sentence: "the request carries no token of its session's form",
    explained: [
        "The request lacks its form's token.",
        UNDONE,
        "Load the form again, and send it from there.",
    ],
};

pub(crate) const NO_FLOW: Said = Said {
    kind: "no_flow",
    status: StatusCode::BAD_REQUEST,
    sentence: "no sign-in was begun in this browser that this answers",
    explained: [
        "No sign-in was begun in this browser that this answers.",
        SIGNED_OUT,
        "Begin the sign-in again, in the browser that finishes it.",
    ],
};

pub(crate) const FLOW_EXPIRED: Said = Said {
    kind: "flow_expired",
    status: StatusCode::BAD_REQUEST,
    sentence: "the sign-in this answers was begun too long ago",
    explained: [
        "The sign-in was begun too long ago.",
        SIGNED_OUT,
        "Begin the sign-in again, and finish it sooner.",
    ],
};

pub(crate) const STATE: Said = Said {
    kind: "state",
    status: StatusCode::BAD_REQUEST,
    sentence: "the browser came back with another state than it was sent with",
    explained: [
        "The answer the browser came back with cannot be taken.",
        SIGNED_OUT,
        "Begin the sign-in again.",
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const CALLBACK: Said = Said {
    kind: "callback",
    status: StatusCode::BAD_REQUEST,
    sentence: "the browser came back without an answer that can be read",
    explained: [
        "The answer the browser came back with cannot be taken.",
        SIGNED_OUT,
        "Begin the sign-in again.",
    ],
};

pub(crate) const DENIED: Said = Said {
    kind: "denied",
    status: StatusCode::FORBIDDEN,
    sentence: "the provider would not sign the person in",
    explained: [
        "The provider did not sign the person in.",
        SIGNED_OUT,
        "Begin the sign-in again, and allow it at the provider.",
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const EXCHANGE: Said = Said {
    kind: "exchange",
    status: StatusCode::BAD_GATEWAY,
    sentence: "the provider answered with no token",
    explained: [
        "The provider gave no answer that signs the person in.",
        SIGNED_OUT,
        "Try again later; if it goes on, tell whoever runs the application.",
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const KEYS: Said = Said {
    kind: "provider_keys",
    status: StatusCode::BAD_GATEWAY,
    sentence: "the provider's keys could not be read",
    explained: [
        "The provider gave no answer that signs the person in.",
        SIGNED_OUT,
        "Try again later; if it goes on, tell whoever runs the application.",
    ],
};

pub(crate) const UNREACHABLE: Said = Said {
    kind: "unreachable",
    status: StatusCode::BAD_GATEWAY,
    sentence: "nothing answered at the provider",
    explained: [
        "The provider gave no answer that signs the person in.",
        SIGNED_OUT,
        "Try again later; if it goes on, tell whoever runs the application.",
    ],
};

pub(crate) const NO_ID_TOKEN: Said = Said {
    kind: "no_id_token",
    status: StatusCode::BAD_GATEWAY,
    sentence: "the provider answered with no ID token",
    explained: [
        "The provider gave no answer that signs the person in.",
        SIGNED_OUT,
        "Try again later; if it goes on, tell whoever runs the application.",
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const ID_TOKEN: Said = Said {
    kind: "id_token",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the provider's ID token is not one the application takes",
    explained: [
        "The provider's answer was refused.",
        SIGNED_OUT,
        "Begin the sign-in again; if it goes on, tell whoever runs the application.",
    ],
};

#[cfg(feature = "passkey")]
pub(crate) const PASSKEY: Said = Said {
    kind: "passkey",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the passkey's answer does not hold",
    explained: [
        "The passkey's answer was refused.",
        SIGNED_OUT,
        "Try again with a passkey registered for this application.",
    ],
};

pub(crate) const CREDENTIALS: Said = Said {
    kind: "credentials",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the address and the password sign nobody in",
    explained: [
        "The address and the password sign nobody in.",
        SIGNED_OUT,
        "Check the address and the password, and sign in again.",
    ],
};

pub(crate) const SECOND_FACTOR: Said = Said {
    kind: "second_factor",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the code given does not hold for the account",
    explained: [
        "The code was refused.",
        UNDONE,
        "Wait for the app's next code, and give that one: each is taken once.",
    ],
};

pub(crate) const NO_FACTOR: Said = Said {
    kind: "no_second_factor",
    status: StatusCode::BAD_REQUEST,
    sentence: "the account has no second factor that this asks about",
    explained: [
        "The account has no second factor, or none waits for its first code.",
        UNDONE,
        "Enrol an authenticator app, and give its first code within minutes.",
    ],
};

pub(crate) const NOT_FRESH: Said = Said {
    kind: "not_fresh",
    status: StatusCode::UNAUTHORIZED,
    sentence: "the person signed in too long ago for what the request changes",
    explained: [
        "This changes how the account is signed in to, and the sign-in is not of just now.",
        UNDONE,
        "Sign in again, and send the request again.",
    ],
};

pub(crate) const THROTTLED: Said = Said {
    kind: "throttled",
    status: StatusCode::TOO_MANY_REQUESTS,
    sentence: "more was asked of one address or account than its limit holds",
    explained: [
        "Too much was asked for one address or account.",
        UNDONE,
        "Wait, and try again.",
    ],
};

pub(crate) const UNVERIFIED: Said = Said {
    kind: "unverified",
    status: StatusCode::FORBIDDEN,
    sentence: "the account's address is not verified",
    explained: [
        "The account's address is not verified.",
        SIGNED_OUT,
        "Follow the link that was sent to the address, and sign in again.",
    ],
};

pub(crate) const PASSWORD_SHORT: Said = Said {
    kind: "password_short",
    status: StatusCode::UNPROCESSABLE_ENTITY,
    sentence: "the password chosen is shorter than a password is here",
    explained: [
        "The password chosen is too short.",
        UNDONE,
        "Choose a longer password.",
    ],
};

pub(crate) const PASSWORD_LONG: Said = Said {
    kind: "password_long",
    status: StatusCode::UNPROCESSABLE_ENTITY,
    sentence: "the password chosen is longer than a password is here",
    explained: [
        "The password chosen is too long.",
        UNDONE,
        "Choose a shorter password.",
    ],
};

pub(crate) const ADDRESS: Said = Said {
    kind: "address",
    status: StatusCode::UNPROCESSABLE_ENTITY,
    sentence: "the address is empty, or longer than an address is",
    explained: [
        "The address is empty or too long.",
        UNDONE,
        "Send the request with an address.",
    ],
};

pub(crate) const NO_TOKEN: Said = Said {
    kind: "no_token",
    status: StatusCode::BAD_REQUEST,
    sentence: "the link's token names nothing that is kept",
    explained: [
        "The link's token opens nothing.",
        UNDONE,
        "Ask for a new link, and follow that one.",
    ],
};

pub(crate) const TOKEN_EXPIRED: Said = Said {
    kind: "token_expired",
    status: StatusCode::BAD_REQUEST,
    sentence: "the link's token was made longer ago than it lasts",
    explained: [
        "The link was made too long ago.",
        UNDONE,
        "Ask for a new link, and follow it sooner.",
    ],
};

pub(crate) const LINK: Said = Said {
    kind: "link",
    status: StatusCode::BAD_REQUEST,
    sentence: "the link can no longer be used",
    explained: [
        "The link can no longer be used.",
        SIGNED_OUT,
        "Ask for a new link.",
    ],
};

pub(crate) const ACCOUNTS: Said = Said {
    kind: "accounts",
    status: StatusCode::SERVICE_UNAVAILABLE,
    sentence: "the application's accounts did not answer",
    explained: [
        "The application could not reach its accounts.",
        UNDONE,
        "Try again later.",
    ],
};

pub(crate) const FORBIDDEN: Said = Said {
    kind: "forbidden",
    status: StatusCode::FORBIDDEN,
    sentence: "the request asks for what its sender may not do",
    explained: [
        "The request asks for something its sender may not do.",
        UNDONE,
        "Ask whoever runs the application for the right to do it.",
    ],
};

pub(crate) const NOT_FOUND: Said = Said {
    kind: "not_found",
    status: StatusCode::NOT_FOUND,
    sentence: "what the request asks for is not there",
    explained: [
        "What the request asks for is not there.",
        UNDONE,
        "Check the address, and send the request again.",
    ],
};

pub(crate) const STORE: Said = Said {
    kind: "store",
    status: StatusCode::SERVICE_UNAVAILABLE,
    sentence: "the store the application keeps sign-ins in did not answer",
    explained: [
        "The application could not reach the store it keeps sign-ins in.",
        UNDONE,
        "Try again later.",
    ],
};

pub(crate) const UNRANDOM: Said = Said {
    kind: "unrandom",
    status: StatusCode::SERVICE_UNAVAILABLE,
    sentence: "the host gave no random bytes",
    explained: [
        "The application could not draw a random value.",
        UNDONE,
        "Try again later.",
    ],
};

pub(crate) const SETTING: Said = Said {
    kind: "setting",
    status: StatusCode::INTERNAL_SERVER_ERROR,
    sentence: "the application's setting cannot be used",
    explained: [
        "The application is not set up to answer this.",
        FAULTED,
        "Report it to whoever runs the application.",
    ],
};
