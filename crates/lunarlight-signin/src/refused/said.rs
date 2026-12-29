//! What each refusal says: a row for each, its kind, its status, its
//! sentence and its explanation side by side.

use http::StatusCode;
use lunarlight_said::Sentence;

use crate::messages;

/// A message of a catalog, as the function that makes it: a table
/// that is there as the program starts holds no text it would have to drop.
type Message = fn() -> Sentence<'static>;

/// What one refusal says.
pub(crate) struct Said {
    /// Its kind, in `snake_case`.
    pub(crate) kind: &'static str,
    /// The status it is answered with.
    pub(crate) status: StatusCode,
    /// Its sentence, for the log; none where it names a part of the
    /// application, which has its name in English alone.
    pub(crate) sentence: Option<Message>,
    /// What happened, what it means and what to do, for a person.
    pub(crate) explained: [Message; 3],
}

pub(crate) const NO_BEARER: Said = Said {
    kind: "no_bearer",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_no_bearer),
    explained: [
        messages::explained_no_bearer_what,
        messages::undone,
        messages::explained_no_bearer_todo,
    ],
};

pub(crate) const UNREAD: Said = Said {
    kind: "unread_authorization",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_unread_authorization),
    explained: [
        messages::explained_unread_authorization_what,
        messages::undone,
        messages::explained_unread_authorization_todo,
    ],
};

pub(crate) const BEARER: Said = Said {
    kind: "bearer",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_bearer),
    explained: [
        messages::explained_bearer_what,
        messages::undone,
        messages::explained_bearer_todo,
    ],
};

pub(crate) const BEARER_ENDED: Said = Said {
    kind: "bearer_ended",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_bearer_ended),
    explained: [
        messages::explained_bearer_what,
        messages::undone,
        messages::explained_bearer_todo,
    ],
};

#[cfg(feature = "access-key")]
pub(crate) const ACCESS_KEY: Said = Said {
    kind: "access_key",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_access_key),
    explained: [
        messages::explained_access_key_what,
        messages::undone,
        messages::explained_access_key_todo,
    ],
};

#[cfg(feature = "access-key")]
pub(crate) const UNMADE: Said = Said {
    kind: "access_key_unmade",
    status: StatusCode::UNPROCESSABLE_ENTITY,
    sentence: Some(messages::refused_access_key_unmade),
    explained: [
        messages::explained_access_key_unmade_what,
        messages::undone,
        messages::explained_access_key_unmade_todo,
    ],
};

#[cfg(feature = "access-key")]
pub(crate) const SCOPE: Said = Said {
    kind: "insufficient_scope",
    status: StatusCode::FORBIDDEN,
    sentence: Some(messages::refused_insufficient_scope),
    explained: [
        messages::explained_insufficient_scope_what,
        messages::undone,
        messages::explained_insufficient_scope_todo,
    ],
};

pub(crate) const NO_SESSION: Said = Said {
    kind: "no_session",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_no_session),
    explained: [
        messages::explained_no_session_what,
        messages::signed_out,
        messages::explained_no_session_todo,
    ],
};

pub(crate) const SESSION_IDLE: Said = Said {
    kind: "session_idle",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_session_idle),
    explained: [
        messages::explained_session_idle_what,
        messages::signed_out,
        messages::explained_session_idle_todo,
    ],
};

pub(crate) const SESSION_EXPIRED: Said = Said {
    kind: "session_expired",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_session_expired),
    explained: [
        messages::explained_session_expired_what,
        messages::signed_out,
        messages::explained_session_idle_todo,
    ],
};

pub(crate) const CROSS_ORIGIN: Said = Said {
    kind: "cross_origin",
    status: StatusCode::FORBIDDEN,
    sentence: Some(messages::refused_cross_origin),
    explained: [
        messages::explained_cross_origin_what,
        messages::undone,
        messages::explained_cross_origin_todo,
    ],
};

pub(crate) const CSRF_TOKEN: Said = Said {
    kind: "csrf_token",
    status: StatusCode::FORBIDDEN,
    sentence: Some(messages::refused_csrf_token),
    explained: [
        messages::explained_csrf_token_what,
        messages::undone,
        messages::explained_csrf_token_todo,
    ],
};

pub(crate) const NO_FLOW: Said = Said {
    kind: "no_flow",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_no_flow),
    explained: [
        messages::explained_no_flow_what,
        messages::signed_out,
        messages::explained_no_flow_todo,
    ],
};

pub(crate) const FLOW_EXPIRED: Said = Said {
    kind: "flow_expired",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_flow_expired),
    explained: [
        messages::explained_flow_expired_what,
        messages::signed_out,
        messages::explained_flow_expired_todo,
    ],
};

pub(crate) const STATE: Said = Said {
    kind: "state",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_other_state),
    explained: [
        messages::explained_other_state_what,
        messages::signed_out,
        messages::explained_other_state_todo,
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const CALLBACK: Said = Said {
    kind: "callback",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_callback),
    explained: [
        messages::explained_other_state_what,
        messages::signed_out,
        messages::explained_other_state_todo,
    ],
};

pub(crate) const DENIED: Said = Said {
    kind: "denied",
    status: StatusCode::FORBIDDEN,
    sentence: Some(messages::refused_denied),
    explained: [
        messages::explained_denied_what,
        messages::signed_out,
        messages::explained_denied_todo,
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const EXCHANGE: Said = Said {
    kind: "exchange",
    status: StatusCode::BAD_GATEWAY,
    sentence: Some(messages::refused_exchange),
    explained: [
        messages::explained_unreachable_what,
        messages::signed_out,
        messages::explained_unreachable_todo,
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const KEYS: Said = Said {
    kind: "provider_keys",
    status: StatusCode::BAD_GATEWAY,
    sentence: Some(messages::refused_provider_keys),
    explained: [
        messages::explained_unreachable_what,
        messages::signed_out,
        messages::explained_unreachable_todo,
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const USER_INFO: Said = Said {
    kind: "user_info",
    status: StatusCode::BAD_GATEWAY,
    sentence: Some(messages::refused_user_info),
    explained: [
        messages::explained_unreachable_what,
        messages::signed_out,
        messages::explained_unreachable_todo,
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const USER_INFO_SUBJECT: Said = Said {
    kind: "user_info_subject",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_user_info_subject),
    explained: [
        messages::explained_id_token_what,
        messages::signed_out,
        messages::explained_id_token_todo,
    ],
};

pub(crate) const UNREACHABLE: Said = Said {
    kind: "unreachable",
    status: StatusCode::BAD_GATEWAY,
    sentence: Some(messages::refused_unreachable),
    explained: [
        messages::explained_unreachable_what,
        messages::signed_out,
        messages::explained_unreachable_todo,
    ],
};

pub(crate) const NO_ID_TOKEN: Said = Said {
    kind: "no_id_token",
    status: StatusCode::BAD_GATEWAY,
    sentence: Some(messages::refused_no_id_token),
    explained: [
        messages::explained_unreachable_what,
        messages::signed_out,
        messages::explained_unreachable_todo,
    ],
};

#[cfg(feature = "oauth")]
pub(crate) const ID_TOKEN: Said = Said {
    kind: "id_token",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_id_token),
    explained: [
        messages::explained_id_token_what,
        messages::signed_out,
        messages::explained_id_token_todo,
    ],
};

#[cfg(feature = "passkey")]
pub(crate) const PASSKEY: Said = Said {
    kind: "passkey",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_passkey),
    explained: [
        messages::explained_passkey_what,
        messages::signed_out,
        messages::explained_passkey_todo,
    ],
};

pub(crate) const CREDENTIALS: Said = Said {
    kind: "credentials",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_credentials),
    explained: [
        messages::explained_credentials_what,
        messages::signed_out,
        messages::explained_credentials_todo,
    ],
};

pub(crate) const SECOND_FACTOR: Said = Said {
    kind: "second_factor",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_second_factor),
    explained: [
        messages::explained_second_factor_what,
        messages::undone,
        messages::explained_second_factor_todo,
    ],
};

pub(crate) const NO_FACTOR: Said = Said {
    kind: "no_second_factor",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_no_second_factor),
    explained: [
        messages::explained_no_second_factor_what,
        messages::undone,
        messages::explained_no_second_factor_todo,
    ],
};

pub(crate) const NOT_FRESH: Said = Said {
    kind: "not_fresh",
    status: StatusCode::UNAUTHORIZED,
    sentence: Some(messages::refused_not_fresh),
    explained: [
        messages::explained_not_fresh_what,
        messages::undone,
        messages::explained_session_idle_todo,
    ],
};

pub(crate) const THROTTLED: Said = Said {
    kind: "throttled",
    status: StatusCode::TOO_MANY_REQUESTS,
    sentence: Some(messages::refused_throttled),
    explained: [
        messages::explained_throttled_what,
        messages::undone,
        messages::explained_throttled_todo,
    ],
};

pub(crate) const UNVERIFIED: Said = Said {
    kind: "unverified",
    status: StatusCode::FORBIDDEN,
    sentence: Some(messages::refused_unverified),
    explained: [
        messages::explained_unverified_what,
        messages::signed_out,
        messages::explained_unverified_todo,
    ],
};

pub(crate) const PASSWORD_SHORT: Said = Said {
    kind: "password_short",
    status: StatusCode::UNPROCESSABLE_ENTITY,
    sentence: Some(messages::refused_password_short),
    explained: [
        messages::explained_password_short_what,
        messages::undone,
        messages::explained_password_short_todo,
    ],
};

pub(crate) const PASSWORD_LONG: Said = Said {
    kind: "password_long",
    status: StatusCode::UNPROCESSABLE_ENTITY,
    sentence: Some(messages::refused_password_long),
    explained: [
        messages::explained_password_long_what,
        messages::undone,
        messages::explained_password_long_todo,
    ],
};

pub(crate) const ADDRESS: Said = Said {
    kind: "address",
    status: StatusCode::UNPROCESSABLE_ENTITY,
    sentence: Some(messages::refused_address),
    explained: [
        messages::explained_address_what,
        messages::undone,
        messages::explained_address_todo,
    ],
};

pub(crate) const NO_TOKEN: Said = Said {
    kind: "no_token",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_no_token),
    explained: [
        messages::explained_no_token_what,
        messages::undone,
        messages::explained_no_token_todo,
    ],
};

pub(crate) const TOKEN_EXPIRED: Said = Said {
    kind: "token_expired",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_token_expired),
    explained: [
        messages::explained_token_expired_what,
        messages::undone,
        messages::explained_token_expired_todo,
    ],
};

pub(crate) const LINK: Said = Said {
    kind: "link",
    status: StatusCode::BAD_REQUEST,
    sentence: Some(messages::refused_link),
    explained: [
        messages::explained_link_what,
        messages::signed_out,
        messages::explained_link_todo,
    ],
};

pub(crate) const ACCOUNTS: Said = Said {
    kind: "accounts",
    status: StatusCode::SERVICE_UNAVAILABLE,
    sentence: Some(messages::refused_accounts),
    explained: [
        messages::explained_accounts_what,
        messages::undone,
        messages::explained_accounts_todo,
    ],
};

pub(crate) const FORBIDDEN: Said = Said {
    kind: "forbidden",
    status: StatusCode::FORBIDDEN,
    sentence: Some(messages::refused_forbidden),
    explained: [
        messages::explained_forbidden_what,
        messages::undone,
        messages::explained_forbidden_todo,
    ],
};

pub(crate) const NOT_FOUND: Said = Said {
    kind: "not_found",
    status: StatusCode::NOT_FOUND,
    sentence: Some(messages::refused_not_found),
    explained: [
        messages::explained_not_found_what,
        messages::undone,
        messages::explained_not_found_todo,
    ],
};

pub(crate) const STORE: Said = Said {
    kind: "store",
    status: StatusCode::SERVICE_UNAVAILABLE,
    sentence: Some(messages::refused_store),
    explained: [
        messages::explained_store_what,
        messages::undone,
        messages::explained_accounts_todo,
    ],
};

pub(crate) const UNRANDOM: Said = Said {
    kind: "unrandom",
    status: StatusCode::SERVICE_UNAVAILABLE,
    sentence: Some(lunarlight_said::refused::host_unrandom),
    explained: [
        messages::explained_unrandom_what,
        messages::undone,
        messages::explained_accounts_todo,
    ],
};

pub(crate) const OVERFULL: Said = Said {
    kind: "overfull",
    status: StatusCode::INTERNAL_SERVER_ERROR,
    sentence: Some(messages::refused_overfull),
    explained: [
        messages::explained_overfull_what,
        messages::faulted,
        messages::explained_setting_todo,
    ],
};

pub(crate) const SETTING: Said = Said {
    kind: "setting",
    status: StatusCode::INTERNAL_SERVER_ERROR,
    sentence: None,
    explained: [
        messages::explained_setting_what,
        messages::faulted,
        messages::explained_setting_todo,
    ],
};
