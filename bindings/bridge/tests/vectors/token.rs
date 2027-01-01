//! `vectors/token/`, through the surface's `token` module: every key, token
//! and code handed as a secret beside the request, as a binding hands
//! them, and every instant crossing as its milliseconds or seconds.

#![cfg(feature = "token")]

use jiff::Timestamp;
use lunarlight_testkit::vectors::{self, Vector};
use lunarlight_token::Totp;
use serde_json::{Value, json};

use crate::surface::Failure;
use crate::surface::secret::Secret;
use crate::surface::token::{
    code_holds, code_kept, code_mint, hash, mint, random, read_token, totp_check, totp_code,
};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/token");

/// The secrets a call is handed, each lent by its place.
#[derive(Default)]
struct Lent(Vec<Secret>);

impl Lent {
    /// `value`, a text, lent, and its place.
    fn lend(&mut self, value: &str) -> Value {
        self.0.push(Secret::new(value.as_bytes(), None));
        json!({ "secret": self.0.len() - 1 })
    }

    /// A key `{ "id", "jwk" }` with its JWK lent.
    fn key(&mut self, entry: &Value) -> Value {
        json!({ "id": entry["id"], "jwk": self.lend(&entry["jwk"].to_string()) })
    }

    fn all(&self) -> Vec<&Secret> {
        self.0.iter().collect()
    }
}

/// The text of `value`, a secret's bytes.
fn text(value: impl AsRef<[u8]>) -> String {
    String::from_utf8(value.as_ref().to_vec()).unwrap()
}

/// The JSON `json` of an answer, each secret it names by its place among
/// `secrets`, `{ "secret": n }`, written as its text: what the vectors
/// expect, where a binding hands each over as a handle.
fn shown(json: &str, secrets: &[Secret]) -> Value {
    let mut answer: Value = serde_json::from_str(json).unwrap();
    for field in ["token", "code"] {
        if let Some(place) = answer
            .get(field)
            .map(|placed| placed["secret"].as_u64().unwrap())
        {
            let secret = &secrets[usize::try_from(place).unwrap()];
            answer[field] = json!(text(secret.expose()));
        }
    }
    answer
}

/// The milliseconds of an instant a vector writes in RFC 3339.
fn milliseconds(value: &Value) -> i64 {
    value
        .as_str()
        .unwrap()
        .parse::<Timestamp>()
        .unwrap()
        .as_millisecond()
}

/// An instant of whole seconds as a vector writes it: to the second, in UTC.
fn instant(value: &Value) -> Value {
    let at = Timestamp::from_second(value.as_i64().unwrap()).unwrap();
    json!(at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
}

fn unhexed(value: &Value) -> Vec<u8> {
    vectors::unhex(value.as_str().unwrap()).unwrap()
}

/// A request to the codes the case names: its key lent, and its digits.
fn coding(input: &Value, lent: &mut Lent) -> Value {
    let mut request = json!({
        "key": lent.lend(&input["key"].to_string()),
        "purpose": input["purpose"],
        "subject": input["subject"],
    });
    if let Some(digits) = input.get("digits") {
        request["digits"] = digits.clone();
    }
    request
}

/// A secret as base32 writes it: in capitals, without spaces or padding.
fn expected_base32(typed: &str) -> String {
    typed
        .chars()
        .filter(|letter| *letter != ' ' && *letter != '=')
        .collect::<String>()
        .to_uppercase()
}

/// The `otpauth://` address of a secret, which the bridge carries no writing
/// of, as of a secret in base32: it is the crate's own here, and a package
/// over the bridge writes it with its own code.
fn address(input: &Value) -> Value {
    let named = |name: &str| input[name].as_str().unwrap();
    let digits = input.get("digits").and_then(Value::as_u64).unwrap_or(6);
    let uri = Totp::from_base32(named("secret"))
        .and_then(|totp| totp.digits(usize::try_from(digits).unwrap()))
        .and_then(|totp| totp.uri(named("issuer"), named("account")));
    match uri {
        Ok(uri) => json!({ "ok": uri.expose() }),
        Err(error) => json!({ "error": error.kind() }),
    }
}

/// What the surface answers for a TOTP case: a code of a step, the step a
/// presented code holds at, or a secret read in base32.
fn totp(case: &str, input: &Value, lent: &mut Lent) -> Result<Value, Failure> {
    if case.starts_with("totp/check/") {
        let mut request = json!({
            "secret": lent.lend(input["secret"].as_str().unwrap()),
            "now": milliseconds(&input["now"]),
            "presented": lent.lend(input["presented"].as_str().unwrap()),
        });
        for optional in ["digits", "after"] {
            if let Some(given) = input.get(optional) {
                request[optional] = given.clone();
            }
        }
        return totp_check(&request.to_string(), &lent.all())
            .map(|written| serde_json::from_str(&written).unwrap());
    }
    let mut request = json!({
        "secret": lent.lend(input["secret"].as_str().unwrap()),
        "step": input.get("step").cloned().unwrap_or(json!(0)),
    });
    if let Some(digits) = input.get("digits") {
        request["digits"] = digits.clone();
    }
    let code = text(totp_code(&request.to_string(), &lent.all())?.expose());
    if !case.starts_with("totp/base32/") {
        return Ok(json!(code));
    }
    // The bridge carries no writing of a secret: a secret as it is
    // written works out the same code as the spelling that was read.
    let written = expected_base32(input["secret"].as_str().unwrap());
    let again = json!({ "secret": lent.lend(&written), "step": 0 });
    let again = totp_code(&again.to_string(), &lent.all()).unwrap();
    assert_eq!(text(again.expose()), code);
    Ok(json!(written))
}

fn answer(case: &str, input: &Value) -> Value {
    if case.starts_with("totp/uri/") {
        return address(input);
    }
    let mut lent = Lent::default();
    let answered = match case.split('/').next().unwrap() {
        "mint" => {
            let mut request = json!({
                "signing": lent.key(&input["signing"]),
                "purpose": input["purpose"],
                "lasts": input["lasts"],
                "now": milliseconds(&input["now"]),
            });
            for optional in ["subject", "issuer", "audience"] {
                if let Some(given) = input.get(optional) {
                    request[optional] = given.clone();
                }
            }
            mint(&request.to_string(), &unhexed(&input["nonce"]), &lent.all()).map(|answer| {
                let mut minted = shown(answer.json(), answer.secrets());
                for at in ["issued", "expires"] {
                    minted[at] = instant(&minted[at]);
                }
                minted
            })
        }
        "read" | "once" => {
            let keys: Vec<Value> = input["keys"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| lent.key(entry))
                .collect();
            let mut request = json!({
                "keys": keys,
                "purpose": input["purpose"],
                "now": milliseconds(&input["now"]),
                "token": lent.lend(input["token"].as_str().unwrap()),
            });
            for optional in ["leeway", "issuer", "audience", "written"] {
                if let Some(given) = input.get(optional) {
                    request[optional] = given.clone();
                }
            }
            read_token(&request.to_string(), &lent.all()).map(|written| {
                let mut claims: Value = serde_json::from_str(&written).unwrap();
                for at in ["issued", "expires", "until"] {
                    claims[at] = instant(&claims[at]);
                }
                claims
            })
        }
        "hash" => {
            let mut request = json!({ "token": lent.lend(input["token"].as_str().unwrap()) });
            if case.starts_with("hash/read/") {
                request["written"] = input["written"].clone();
            }
            if case.starts_with("hash/hex/") {
                request["hex"] = input["hex"].clone();
            }
            hash(&request.to_string(), &lent.all())
                .map(|written| serde_json::from_str(&written).unwrap())
        }
        "random" => {
            random(&unhexed(&input["drawn"])).map(|answer| shown(answer.json(), answer.secrets()))
        }
        "code" if case.starts_with("code/mint/") => {
            let request = coding(input, &mut lent);
            code_mint(&request.to_string(), &unhexed(&input["drawn"]), &lent.all()).map(|answer| {
                let minted = shown(answer.json(), answer.secrets());
                // The code minted is kept as the keeping of it writes it.
                let mut again = coding(input, &mut lent);
                again["code"] = lent.lend(minted["code"].as_str().unwrap());
                let kept = code_kept(&again.to_string(), &lent.all()).unwrap();
                assert_eq!(
                    serde_json::from_str::<Value>(&kept).unwrap(),
                    minted["kept"]
                );
                minted
            })
        }
        "code" => {
            let mut request = coding(input, &mut lent);
            request["kept"] = input["kept"].clone();
            request["presented"] = lent.lend(input["presented"].as_str().unwrap());
            code_holds(&request.to_string(), &lent.all())
                .map(|written| serde_json::from_str(&written).unwrap())
        }
        "totp" => totp(case, input, &mut lent),
        other => panic!("{other} is no kind of case of token"),
    };
    match answered {
        Ok(answer) => json!({ "ok": answer }),
        Err(failure) => json!({ "error": failure.kind }),
    }
}

#[test]
fn every_vector_is_answered_as_it_expects() {
    vectors::answer_vectors(VECTORS, "token", |vector: Vector| {
        (vector.expect, answer(&vector.case, &vector.input))
    })
    .unwrap();
}
