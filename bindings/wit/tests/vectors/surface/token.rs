//! `token`, over the component.

use serde_json::{Value, json};

use super::secret::{Answer, Secret, here};
use super::{Failure, typed, unsaid, written};
use crate::caller::nightworksio::lunarlight::secret::Secret as Handle;
use crate::caller::nightworksio::lunarlight::token as wit;

refused!(wit::Failure);

/// The secret `request` names as `name`.
fn lent(request: &Value, name: &str, secrets: &[&Secret]) -> &'static Handle {
    let place = request[name]["secret"].as_u64().unwrap();
    secrets[usize::try_from(place).unwrap()].handle
}

pub fn mint(request: &str, random: &[u8], secrets: &[&Secret]) -> Result<Answer, Failure> {
    let minting: wit::Minting<'_> = typed(request, secrets).unwrap();
    let minted = wit::mint(&minting, random)?;
    let json = json!({
        "token": { "secret": 0 },
        "hash": minted.hash,
        "issued": minted.issued,
        "expires": minted.expires,
    });
    Ok(Answer::of(&json, vec![Secret::made(minted.token)]))
}

pub fn read_token(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let reading: wit::Reading<'_> = typed(request, secrets).unwrap();
    Ok(written(&wit::read_token(&reading)?))
}

pub fn random(random: &[u8]) -> Result<Answer, Failure> {
    let drawn = wit::random(random)?;
    let json = json!({ "token": { "secret": 0 }, "hash": drawn.hash });
    Ok(Answer::of(&json, vec![Secret::made(drawn.token)]))
}

pub fn hash(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let request: Value = serde_json::from_str(request).unwrap();
    let token = lent(&request, "token", secrets);
    if let Some(hex) = request["hex"].as_str() {
        return Ok(written(&wit::holds_hex(token, hex)?));
    }
    Ok(match request["written"].as_str() {
        Some(kept) => written(&wit::holds(token, kept)?),
        None => written(&wit::hash(token)?),
    })
}

pub fn code_mint(request: &str, random: &[u8], secrets: &[&Secret]) -> Result<Answer, Failure> {
    let coding: wit::Coding<'_> = typed(request, secrets).unwrap();
    let coded = wit::code_mint(&coding, random)?;
    let json = json!({ "code": { "secret": 0 }, "kept": coded.kept });
    Ok(Answer::of(&json, vec![Secret::made(coded.code)]))
}

pub fn code_kept(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let coding: wit::Coding<'_> = typed(request, secrets).unwrap();
    let request: Value = serde_json::from_str(request).unwrap();
    Ok(written(&wit::code_kept(
        &coding,
        lent(&request, "code", secrets),
    )?))
}

pub fn code_holds(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let coding: wit::Coding<'_> = typed(request, secrets).unwrap();
    let request: Value = serde_json::from_str(request).unwrap();
    let presented = lent(&request, "presented", secrets);
    let kept = request["kept"].as_str().unwrap();
    Ok(written(&wit::code_holds(&coding, kept, presented)?))
}

pub fn totp_code(request: &str, secrets: &[&Secret]) -> Result<Secret, Failure> {
    let totp: wit::Totp<'_> = typed(request, secrets).unwrap();
    let asked: Value = serde_json::from_str(request).unwrap();
    let Some(step) = asked["step"].as_u64() else {
        unsaid("token.totp-code");
        let code = lunarlight_bridge::token::totp_code(request, &here(secrets))?;
        return Ok(Secret::new(code.expose(), None));
    };
    Ok(Secret::made(wit::totp_code(&totp, step)?))
}

pub fn totp_check(request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
    let totp: wit::Totp<'_> = typed(request, secrets).unwrap();
    let asked: Value = serde_json::from_str(request).unwrap();
    let after = asked.get("after").map(Value::as_u64);
    if after == Some(None) {
        unsaid("token.totp-check");
        return lunarlight_bridge::token::totp_check(request, &here(secrets));
    }
    let presented = lent(&asked, "presented", secrets);
    let now = serde_json::from_value(asked["now"].clone()).unwrap();
    Ok(written(&wit::totp_check(
        &totp,
        now,
        presented,
        after.flatten(),
    )?))
}
