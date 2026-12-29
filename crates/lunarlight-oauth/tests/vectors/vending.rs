//! The cases of the addresses of the services most callers ask, under
//! `vendors/`, whose inputs are told at the head of `vectors.rs`.

use lunarlight_oauth::WellKnown;
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use crate::runner::{failed, opt, refused, response, sent, text};

/// What the case `case` of `input` answers.
pub(super) fn answer(case: &str, input: &Value) -> Result<Value, Value> {
    if case.starts_with("vendors/forge/endpoints/") {
        forge_endpoints(input)
    } else if case.starts_with("vendors/forge/info/") {
        token_info(case, input)
    } else {
        vendors(case, input).map_err(|kind| json!({ "error": kind }))
    }
}

fn vendors(case: &str, input: &Value) -> Result<Value, &'static str> {
    use lunarlight_oauth::vendors::{google, microsoft};

    let tenant = || microsoft::Tenant::new(text(&input["tenant"])).map_err(|error| error.kind());
    if case.starts_with("vendors/microsoft/endpoints/") {
        let cloud = microsoft::Cloud::ALL
            .into_iter()
            .find(|cloud| cloud.name() == text(&input["cloud"]))
            .unwrap();
        let tenant = tenant()?;
        Ok(json!({
            "login": cloud.login(),
            "graph": cloud.graph(),
            "federation_audience": cloud.federation_audience(),
            "token": cloud.token_url(&tenant),
            "authorize": cloud.authorize_url(&tenant),
            "openid_configuration": cloud.openid_configuration(&tenant),
            "issuer": cloud.issuer(&tenant),
        }))
    } else if case.starts_with("vendors/microsoft/tenant/") {
        let tenant = tenant()?;
        Ok(json!({ "kind": tenant.kind().name(), "one": tenant.is_one() }))
    } else if case.starts_with("vendors/microsoft/scope/") {
        Ok(json!(microsoft::default_scope(text(&input["resource"]))))
    } else if case.starts_with("vendors/google/table/") {
        Ok(json!({
            "token_url": google::TOKEN_URL,
            "issuer": google::ISSUER,
            "id_token_issuers": google::ID_TOKEN_ISSUERS,
            "lifetime": google::LIFETIME.as_secs(),
            "sts_token_url": google::STS_TOKEN_URL,
            "openid_configuration": WellKnown::OpenIdConfiguration
                .url(google::ISSUER)
                .map_err(|error| error.kind())?,
        }))
    } else if case.starts_with("vendors/google/audience/") {
        Ok(json!(google::workload_audience(text(&input["provider"]))))
    } else {
        panic!("no kind of case {case}")
    }
}

/// Where the forge `input` names is asked for a sign-in.
fn forge_endpoints(input: &Value) -> Result<Value, Value> {
    use lunarlight_gitconfig::Forge;
    use lunarlight_oauth::vendors::forge::Instance;

    let forge = Forge::named(text(&input["forge"])).unwrap();
    let instance = match opt(input, "base") {
        Some(base) => Instance::at(forge, &base).map_err(|error| refused(&error))?,
        None => Instance::public(forge),
    };
    Ok(json!({
        "base": instance.base(),
        "authorize": instance.authorize_url(),
        "token": instance.token_url(),
        "issuer": instance.issuer(),
        "device": instance.device_authorization_url(),
        "revocation": instance.revocation_url(),
        "token_info": instance.token_info_url(),
    }))
}

/// What GitLab is asked of a token, or what it says of one.
fn token_info(case: &str, input: &Value) -> Result<Value, Value> {
    use lunarlight_oauth::vendors::forge::TokenInfo;

    if case.starts_with("vendors/forge/info/request/") {
        let token = Secret::new(text(&input["token"]).to_owned());
        return TokenInfo::request(text(&input["endpoint"]), &token)
            .map(|request| sent(request, input))
            .map_err(|error| refused(&error));
    }
    Ok(match TokenInfo::read(&response(input)) {
        Ok(info) => json!({
            "owner": info.owner(), "scopes": info.scopes(),
            "expires_in": info.expires_in().map(|lasts| lasts.as_secs()),
            "application": info.application(),
            "created": info.created().map(|at| at.to_string()),
        }),
        Err(error) => failed(&error),
    })
}
