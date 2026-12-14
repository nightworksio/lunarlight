//! What `vapid/key/` and `vapid/token/` answer, as the head of the runner
//! writes each.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use lunarlight_crypto::Algorithm;
use lunarlight_crypto::jws::Compact;
use lunarlight_crypto::vapid::{self, Claims, Subject, VapidError, VapidKey};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::{private_key, seeded, text};

/// The VAPID key of the pair `written`.
fn pair(written: &Value) -> Result<VapidKey, &'static str> {
    let private = Secret::new(text(&written["private"]).to_owned());
    VapidKey::from_base64url(text(&written["public"]), &private).map_err(|error| error.kind())
}

pub(super) fn vapid_key(input: &Value) -> Result<Value, &'static str> {
    let key = match text(&input["form"]) {
        "pair" => pair(&input["written"])?,
        _ => VapidKey::new(private_key(input)?).map_err(VapidError::kind)?,
    };
    // A key is the same key once its private half is read again.
    let again = VapidKey::new(key.private().clone()).unwrap();
    assert_eq!(again.public(), key.public());
    Ok(json!(key.application_server_key()))
}

pub(super) fn vapid_token(input: &Value) -> Result<Value, &'static str> {
    let key = pair(&input["key"])?;
    let subject = Subject::new(text(&input["subject"])).map_err(VapidError::kind)?;
    let now: jiff::Timestamp = text(&input["now"]).parse().unwrap();
    let lifetime = input
        .get("lifetime")
        .map_or(43_200, |at| at.as_u64().unwrap());
    let claims = Claims::new(
        text(&input["audience"]),
        &subject,
        now,
        std::time::Duration::from_secs(lifetime),
    )
    .map_err(VapidError::kind)?;
    let pure = seeded();
    let token = match lunarlight_testkit::poll_once(vapid::token(&pure, &key, &claims)) {
        std::task::Poll::Ready(token) => token.map_err(|error| error.kind())?,
        std::task::Poll::Pending => panic!("the implementation answers at once"),
    };
    let read = Compact::read(token.expose()).unwrap();
    // The signature is random, so it is checked and not compared.
    let holds = |message: &[u8]| {
        pure.verified(
            Algorithm::EcdsaP256Sha256,
            key.public().into(),
            message,
            read.signature(),
        )
    };
    assert_eq!(holds(read.signing_input().as_bytes()), Ok(true));
    assert_eq!(holds(b"another message"), Ok(false));
    let authorization = vapid::authorization(&token, &key);
    assert_eq!(
        authorization.expose().as_str(),
        format!(
            "vapid t={}, k={}",
            token.expose(),
            key.application_server_key()
        )
    );
    assert_eq!(
        authorization.redacted(),
        format!("vapid t=[REDACTED], k={}", key.application_server_key())
    );
    let (header, claims) = read.signing_input().split_once('.').unwrap();
    let decoded = |part: &str| String::from_utf8(URL_SAFE_NO_PAD.decode(part).unwrap()).unwrap();
    Ok(json!({ "header": decoded(header), "claims": decoded(claims) }))
}
