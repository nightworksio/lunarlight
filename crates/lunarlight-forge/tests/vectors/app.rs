//! The `app/…` cases: a GitHub App's JWT, and the calls it makes.

use jiff::Timestamp;
use lunarlight_crypto::{PrivateKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::decode_base64;
use lunarlight_forge::{Api, App, Error, Installation, InstallationToken, Installed, Narrowing};
use lunarlight_secret::Secret;
use lunarlight_testkit::FakeRandom;
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::call::{Call, Made, acted, got, made};
use crate::item::{account, time};
use crate::runner::Input;

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(crate) enum Installing {
    Id(u64),
    Repository(String),
    Organization(String),
    User(String),
    Owner(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Minting {
    installation: u64,
    #[serde(default)]
    repositories: Vec<String>,
    #[serde(default)]
    repository_ids: Vec<u64>,
    #[serde(default)]
    permissions: Vec<(String, String)>,
}
/// A flow of a GitHub App's call.
pub(crate) fn app_flow(api: &Api, call: Call) -> Result<Made, Error> {
    Ok(match call {
        Call::Installation(installing) => {
            let installed = match &installing {
                Installing::Id(id) => Installed::Id(*id),
                Installing::Repository(path) => Installed::Repository(path),
                Installing::Organization(login) => Installed::Organization(login),
                Installing::User(login) => Installed::User(login),
                Installing::Owner(login) => Installed::Owner(login),
            };
            got(api.installation(installed)?, installation)
        }
        Call::InstallationToken(minting) => {
            let mut narrowing = Narrowing::new();
            for name in &minting.repositories {
                narrowing = narrowing.repository(name);
            }
            for id in &minting.repository_ids {
                narrowing = narrowing.repository_id(*id);
            }
            for (name, level) in &minting.permissions {
                narrowing = narrowing.permission(name, level);
            }
            let flow = api.installation_token(minting.installation, &narrowing)?;
            made(flow, move |found| token(found, &narrowing))
        }
        Call::RevokeInstallationToken {} => acted(api.revoke_installation_token()?),
        _ => panic!("a call of a repository is not an app's"),
    })
}

/// Each permission by its name, as a vector writes them.
pub(crate) fn levels(permissions: &[(String, String)]) -> Json {
    Json::Object(
        permissions
            .iter()
            .map(|(name, level)| (name.clone(), json!(level)))
            .collect(),
    )
}

pub(crate) fn installation(found: &Installation) -> Json {
    json!({
        "id": found.id(), "app": found.app(), "slug": found.slug(),
        "client_id": found.client_id(), "account": account(found.account()),
        "enterprise": found.enterprise().map(|enterprise| json!({
            "id": enterprise.id(), "slug": enterprise.slug(), "name": enterprise.name(),
        })),
        "target": found.target(), "selection": found.selection(),
        "permissions": levels(found.permissions()), "suspended": time(found.suspended()),
    })
}

pub(crate) fn token(found: &InstallationToken, narrowing: &Narrowing) -> Json {
    let repositories = found.repositories().map(|reached| {
        reached
            .iter()
            .map(|one| json!({ "id": one.id(), "name": one.name(), "full_name": one.full_name() }))
            .collect::<Vec<_>>()
    });
    json!({
        "token": found.token().expose().as_str(), "expires": found.expires().to_string(),
        "permissions": levels(found.permissions()), "selection": found.selection(),
        "repositories": repositories, "within": found.within(narrowing),
    })
}
/// An app's JWT, as `app/jwt/…` writes it.
pub(crate) fn jwt(input: Input) -> Result<Json, Error> {
    let mut app = App::new(&input.issuer.unwrap());
    if let Some(lasts) = input.lasts {
        app = app.lasting(std::time::Duration::from_secs(lasts));
    }
    let at: Timestamp = input.at.unwrap().parse().unwrap();
    let der = decode_base64(&input.key.unwrap().pkcs1).unwrap();
    let key = PrivateKey::from_pkcs1(&Secret::new(der)).unwrap();
    let signer = RustCrypto::new(FakeRandom::seeded(7));
    let signing_input = app.signing_input(at)?;
    let jwt =
        lunarlight_testkit::answered(app.sign(&signer, SigningKey::Private(&key), at)).unwrap()?;
    Ok(json!({ "signing_input": signing_input, "jwt": jwt.expose().as_str() }))
}
