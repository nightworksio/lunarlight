//! The `app/…` cases: a GitHub App's JWT, and the calls it makes.

use std::collections::VecDeque;
use std::sync::Mutex;

use jiff::Timestamp;
use lunarlight_crypto::{PrivateKey, SigningKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::decode_base64;
use lunarlight_forge::{
    Api, App, Error, Installation, InstallationToken, Installed, Narrowing, Tokens,
};
use lunarlight_http::{Http, HttpError, Method, Request, Response};
use lunarlight_secret::Secret;
use lunarlight_testkit::{FakeRandom, StoppedClock, answered};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::call::{Call, Made, acted, asked_json, got, made};
use crate::item::{account, time};
use crate::runner::{Input, Keyed};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "snake_case")]
pub(crate) enum Installing {
    Id(u64),
    Repository(String),
    Organization(String),
    User(String),
    Owner(String),
}

impl Installing {
    fn installed(&self) -> Installed<'_> {
        match self {
            Self::Id(id) => Installed::Id(*id),
            Self::Repository(path) => Installed::Repository(path),
            Self::Organization(login) => Installed::Organization(login),
            Self::User(login) => Installed::User(login),
            Self::Owner(login) => Installed::Owner(login),
        }
    }
}

/// How an `app/minted/…` case's tokens are made.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct MintedOf {
    installed: Installing,
    #[serde(default)]
    repositories: Vec<String>,
    #[serde(default)]
    permissions: Vec<(String, String)>,
    times: usize,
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
            got(api.installation(installing.installed())?, installation)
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

/// The private key a case names.
fn key(named: &Keyed) -> PrivateKey {
    PrivateKey::from_pkcs1(&Secret::new(decode_base64(&named.pkcs1).unwrap())).unwrap()
}

/// A client that answers each request the next of its answers, whatever it
/// asks, and keeps each.
struct InTurn {
    answers: Mutex<VecDeque<Response>>,
    sent: Mutex<Vec<Request>>,
}

impl Http for InTurn {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.sent.lock().unwrap().push(request);
        let next = self.answers.lock().unwrap().pop_front();
        std::future::ready(Ok(
            next.expect("the source asked for more than was answered")
        ))
    }
}

/// What the source of an app's tokens lends, and what it asks, as
/// `app/minted/…` writes them.
pub(crate) fn minted(mut input: Input) -> Result<Json, Error> {
    let http = InTurn {
        answers: Mutex::new(input.responses().into()),
        sent: Mutex::default(),
    };
    let app = App::new(&input.issuer.unwrap());
    let at: Timestamp = input.at.unwrap().parse().unwrap();
    let key = key(&input.key.unwrap());
    let signer = RustCrypto::new(FakeRandom::seeded(7));
    let jwt = answered(app.sign(&signer, SigningKey::Private(&key), at)).unwrap()?;
    let of = input.minting.unwrap();
    let named = Narrowing::new();
    let named = of
        .repositories
        .iter()
        .fold(named, |named, name| named.repository(name));
    let named = of
        .permissions
        .iter()
        .fold(named, |named, (name, level)| named.permission(name, level));
    let tokens = Api::github()
        .minting(app, key, of.installed.installed())?
        .narrowed(named)?
        .through(&http, &signer, StoppedClock::at(at));
    let lent: Vec<Json> = (0..of.times)
        .map(|_| match answered(tokens.token()).unwrap() {
            Ok(lent) => {
                let carrying = Api::github().token(lent.token().clone()).unwrap();
                let request = carrying.asking(Method::Get, "/rate_limit").unwrap();
                json!({ "token": carried(&request), "ends": time(lent.ends()) })
            }
            Err(error) => json!({ "error": error.kind() }),
        })
        .collect();
    let sent = http.sent.into_inner().unwrap();
    let asked: Vec<Json> = sent
        .iter()
        .map(|request| {
            let token = carried(request);
            let by = if token == *jwt.expose() {
                "app"
            } else {
                token.as_str()
            };
            let mut written = asked_json(request);
            written.as_object_mut().unwrap().remove("headers");
            written["by"] = json!(by);
            written
        })
        .collect();
    assert!(http.answers.into_inner().unwrap().is_empty());
    Ok(json!({ "lent": lent, "asked": asked }))
}

/// The bearer token `request` carries.
fn carried(request: &Request) -> String {
    let header = lunarlight_testkit::exchange::header(request, "Authorization").unwrap();
    header.strip_prefix("Bearer ").unwrap().to_owned()
}

/// An app's JWT, as `app/jwt/…` writes it.
pub(crate) fn jwt(input: Input) -> Result<Json, Error> {
    let mut app = App::new(&input.issuer.unwrap());
    if let Some(lasts) = input.lasts {
        app = app.lasting(std::time::Duration::from_secs(lasts));
    }
    let at: Timestamp = input.at.unwrap().parse().unwrap();
    let key = key(&input.key.unwrap());
    let signer = RustCrypto::new(FakeRandom::seeded(7));
    let signing_input = app.signing_input(at)?;
    let jwt =
        lunarlight_testkit::answered(app.sign(&signer, SigningKey::Private(&key), at)).unwrap()?;
    Ok(json!({ "signing_input": signing_input, "jwt": jwt.expose().as_str() }))
}
