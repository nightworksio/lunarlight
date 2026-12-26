//! What `jwk-set/`, `jws/` and `jwt/` answer, as the head of the runner
//! writes each.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use lunarlight_crypto::jws::{self, Compact, JwsError, MOST_COMPACT_BYTES};
use lunarlight_crypto::{Algorithm, Jwk, JwkSet, Limits};
use lunarlight_crypto_rustcrypto::RustCrypto;
use serde_json::{Value, json};

use super::{algorithm, text};

/// What `jwt/` answers: the header and the claims, as they are written.
pub(super) fn jwt(input: &Value) -> Value {
    let claims =
        input["claims"]
            .as_array()
            .unwrap()
            .iter()
            .fold(jws::Claims::new(), |claims, claim| {
                let name = text(&claim[0]);
                match &claim[1] {
                    Value::String(value) => claims.text(name, value),
                    value => claims.number(name, value.as_i64().unwrap()),
                }
            });
    let key_id = input.get("key_id").map(text);
    let algorithm = algorithm(&input["algorithm"]);
    json!({
        "header": match input.get("typ").map(text) {
            Some(typ) => jws::typed_jwt_header(algorithm, typ, key_id),
            None => jws::jwt_header(algorithm, key_id),
        },
        "claims": claims.written(),
    })
}

/// A key that was read, as `jwk-set/` and `jws/` write it.
fn key(jwk: &Jwk) -> Value {
    json!({ "id": jwk.id(), "kind": jwk.kind().name() })
}

/// The set a vector holds, read within its limits.
fn set(input: &Value) -> Result<JwkSet, &'static str> {
    let written = match (input.get("set"), input.get("text")) {
        (Some(set), None) => set.to_string(),
        (None, Some(written)) => text(written).to_owned(),
        _ => panic!("a set is written as JSON or as text"),
    };
    let limits = input.get("limits").map_or(Limits::new(), |limits| {
        Limits::new()
            .bytes(usize::try_from(limits["bytes"].as_u64().unwrap()).unwrap())
            .keys(usize::try_from(limits["keys"].as_u64().unwrap()).unwrap())
    });
    JwkSet::read_within(written.as_bytes(), limits).map_err(|error| error.kind())
}

pub(super) fn jwk_set(input: &Value) -> Result<Value, &'static str> {
    let set = set(input)?;
    // What was passed over is known by its id, and nothing else is.
    let skipped = serde_json::from_value::<Vec<Value>>(input["set"]["keys"].clone())
        .unwrap_or_default()
        .iter()
        .filter_map(|member| member.get("kid").and_then(Value::as_str))
        .filter(|id| set.find(id).is_none())
        .all(|id| set.skips(id));
    assert!(skipped);
    let mut passed = Vec::new();
    if let Some(keys) = input["set"]["keys"].as_array() {
        for member in keys {
            let id = member.get("kid").and_then(Value::as_str);
            let read = Jwk::read(member.to_string().as_bytes()).is_ok();
            if !read {
                passed.push(id.map_or(Value::Null, |id| json!(id)));
            }
        }
    }
    assert_eq!(
        passed.len(),
        set.skipped(),
        "each member is read or passed over"
    );
    Ok(json!({
        "keys": set.iter().map(key).collect::<Vec<_>>(),
        "skipped": passed,
    }))
}

pub(super) fn jws(input: &Value) -> Result<Value, &'static str> {
    let accepted: Vec<Algorithm> = input["accepted"]
        .as_array()
        .unwrap()
        .iter()
        .map(algorithm)
        .collect();
    let keys = JwkSet::read(input["jwks"].to_string().as_bytes()).unwrap();
    let most = input.get("most").map_or(MOST_COMPACT_BYTES, |most| {
        usize::try_from(most.as_u64().unwrap()).unwrap()
    });
    let token = Compact::read_within(text(&input["token"]), most).map_err(JwsError::kind)?;
    let algorithm = token.algorithm(&accepted).map_err(JwsError::kind)?;
    let found = token.key(&keys, algorithm).map_err(JwsError::kind)?;
    let verifier = RustCrypto::verifying();
    let checked = lunarlight_testkit::poll_once(token.verify(&verifier, algorithm, found));
    if input.get("verify") == Some(&Value::Bool(true)) {
        match checked {
            std::task::Poll::Ready(answer) => answer.map_err(JwsError::kind)?,
            std::task::Poll::Pending => panic!("the implementation answers at once"),
        }
    } else {
        assert_eq!(checked, std::task::Poll::Ready(Ok(())));
    }
    Ok(json!({
        "algorithm": algorithm.jws(),
        "key": key(found),
        "payload": STANDARD.encode(token.payload()),
    }))
}
