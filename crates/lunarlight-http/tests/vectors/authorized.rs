//! The `credential/` and `authorization/` cases: a credential as a header
//! carries it, and one written and read, as the head of `vectors.rs`
//! describes them.

use lunarlight_http::{Authorization, Credential, Headers};
use lunarlight_secret::Secret;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The answer to a vector below `credential/`.
pub(crate) fn credential(input: &Input) -> Json {
    let text = input
        .credential
        .clone()
        .expect("the vector names a credential");
    let held = Secret::named_if(input.named.as_deref(), text);
    let credential = match Credential::new(held) {
        Ok(credential) => credential,
        Err(refused) => return json!({ "error": refused.kind(), "at": refused.at() }),
    };
    // A scheme is a word of the caller's code, so the vectors name the
    // ones the crates write.
    let value = match input.scheme.as_deref() {
        None => credential.value(),
        Some("Bearer") => credential.under("Bearer"),
        Some("Bot") => credential.under("Bot"),
        Some("token") => credential.under("token"),
        Some(other) => panic!("{other} is no scheme the vectors write"),
    };
    json!({ "ok": { "value": value.expose().as_str(), "shown": value.redacted() } })
}

/// The answer to a vector below `authorization/write/`.
pub(crate) fn basic(input: &Input) -> Json {
    let password = input.password.clone().expect("the vector names a password");
    let password = Secret::named_if(input.named.as_deref(), password);
    let user = input.user.as_deref().expect("the vector names a user");
    let written = Authorization::basic_header(user, &password)
        .map(|value| json!({ "value": value.expose().as_str(), "shown": value.redacted() }));
    json!({ "ok": written })
}

/// The answer to a vector below `authorization/read/`.
pub(crate) fn authorization(input: &Input) -> Json {
    let headers = input.headers.clone().expect("the vector names headers");
    let read = Authorization::read(&Headers::received(headers)).map(|credentials| {
        let parameters = credentials
            .parameters()
            .map(|(name, value)| json!([name, value.expose()]));
        json!({
            "scheme": credentials.scheme(),
            "token68": credentials.token68().map(Secret::expose),
            "parameters": parameters.collect::<Vec<_>>(),
            "bearer": credentials.bearer().map(Secret::expose),
            "basic": credentials
                .basic()
                .map(|(user, password)| json!([user.expose(), password.expose()])),
        })
    });
    json!({ "ok": read })
}
