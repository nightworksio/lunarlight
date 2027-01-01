//! The cases of `seal/`, `open/`, `open-earlier/`, `seal-under/`, `open-under/`,
//! `box-seal/`, `box-open/`, `box-public/`, `agree/`, `agreement-public/`, `push-seal/`, `push-open/`, `coded-seal/`,
//! `coded-open/` and `coded-read/`.

use lunarlight_crypto::{
    AgreementPrivateKey, AgreementPublicKey, AuthSecret, BoxPrivateKey, BoxPublicKey, Cipher,
    Coded, Coding, Sealing, SealingKey, SharedKey, Subscription,
};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_encoding::encode_base64;
use lunarlight_secret::Secret;
use lunarlight_testkit::answered;
use serde_json::{Value, json};

use super::{bytes, pure, text, unhex};

fn shared(input: &Value) -> SharedKey {
    SharedKey::new(Secret::new(bytes(&input["under"]))).unwrap()
}

/// The cipher a case names, AES-256-GCM where it names none.
fn cipher(input: &Value) -> Cipher {
    input
        .get("cipher")
        .map_or(Cipher::Aes256Gcm, |name| Cipher::named(text(name)).unwrap())
}

pub(super) fn seal(input: &Value) -> Result<Value, &'static str> {
    let bound = bytes(&input["bound"]);
    let sealing = Sealing::new(text(&input["purpose"]), &bound).with_cipher(cipher(input));
    pure(unhex(&input["drawn"]))
        .sealed(&shared(input), sealing, &bytes(&input["plain"]))
        .map(|sealed| json!(encode_base64(&sealed)))
        .map_err(|error| error.kind())
}

pub(super) fn open(input: &Value) -> Result<Value, &'static str> {
    let bound = bytes(&input["bound"]);
    let sealing = Sealing::new(text(&input["purpose"]), &bound).with_cipher(cipher(input));
    pure(Vec::new())
        .opened(&shared(input), sealing, &bytes(&input["sealed"]))
        .map(|plain| json!(encode_base64(plain.expose())))
        .map_err(|error| error.kind())
}

pub(super) fn open_earlier(input: &Value) -> Result<Value, &'static str> {
    let bound = bytes(&input["bound"]);
    let sealing = Sealing::new(text(&input["purpose"]), &bound).with_cipher(cipher(input));
    pure(Vec::new())
        .opened_earlier(&shared(input), sealing, &bytes(&input["sealed"]))
        .map(|plain| json!(encode_base64(plain.expose())))
        .map_err(|error| error.kind())
}

fn sealing_key(input: &Value) -> Result<SealingKey, &'static str> {
    SealingKey::new(Secret::new(bytes(&input["key"]))).map_err(|error| error.kind())
}

pub(super) fn seal_under(input: &Value) -> Result<Value, &'static str> {
    let key = sealing_key(input)?;
    let (bound, plain) = (bytes(&input["bound"]), bytes(&input["plain"]));
    let crypto = pure(unhex(&input["drawn"]));
    answered(key.seal(&crypto, &bound, &plain))
        .unwrap()
        .map(|sealed| json!(encode_base64(&sealed)))
        .map_err(|error| error.kind())
}

pub(super) fn open_under(input: &Value) -> Result<Value, &'static str> {
    let key = sealing_key(input)?;
    let (bound, sealed) = (bytes(&input["bound"]), bytes(&input["sealed"]));
    answered(key.open(&pure(Vec::new()), &bound, &sealed))
        .unwrap()
        .map(|plain| json!(encode_base64(plain.expose())))
        .map_err(|error| error.kind())
}

pub(super) fn box_seal(input: &Value) -> Result<Value, &'static str> {
    let to = BoxPublicKey::new(&bytes(&input["to"])).map_err(|error| error.kind())?;
    pure(unhex(&input["drawn"]))
        .sealed_box(&to, &bytes(&input["plain"]))
        .map(|sealed| json!(encode_base64(&sealed)))
        .map_err(|error| error.kind())
}

fn box_key(input: &Value) -> Result<BoxPrivateKey, &'static str> {
    BoxPrivateKey::new(&Secret::new(bytes(&input["private"]))).map_err(|error| error.kind())
}

pub(super) fn box_open(input: &Value) -> Result<Value, &'static str> {
    pure(Vec::new())
        .opened_box(&box_key(input)?, &bytes(&input["sealed"]))
        .map(|plain| json!(encode_base64(plain.expose())))
        .map_err(|error| error.kind())
}

pub(super) fn box_public(input: &Value) -> Result<Value, &'static str> {
    let half = RustCrypto::verifying().box_public_half(&box_key(input)?);
    Ok(json!(encode_base64(half.as_bytes())))
}

fn agreement_key(input: &Value) -> Result<AgreementPrivateKey, &'static str> {
    AgreementPrivateKey::new(&Secret::new(bytes(&input["private"]))).map_err(|error| error.kind())
}

fn agreement_point(input: &Value) -> Result<AgreementPublicKey, &'static str> {
    AgreementPublicKey::new(&bytes(&input["public"])).map_err(|error| error.kind())
}

fn auth(input: &Value) -> Result<AuthSecret, &'static str> {
    AuthSecret::new(&Secret::new(bytes(&input["auth"]))).map_err(|error| error.kind())
}

pub(super) fn agree(input: &Value) -> Result<Value, &'static str> {
    let (key, point) = (agreement_key(input)?, agreement_point(input)?);
    RustCrypto::verifying()
        .agreed(&key, &point)
        .map(|secret| json!(encode_base64(secret.expose())))
        .map_err(|error| error.kind())
}

pub(super) fn agreement_public(input: &Value) -> Result<Value, &'static str> {
    RustCrypto::verifying()
        .agreement_public_half(&agreement_key(input)?)
        .map(|public| json!(encode_base64(public.as_bytes())))
        .map_err(|error| error.kind())
}

pub(super) fn push_seal(input: &Value) -> Result<Value, &'static str> {
    let to = Subscription::new(agreement_point(input)?, auth(input)?);
    let padding = usize::try_from(input["padding"].as_u64().unwrap()).unwrap();
    pure(unhex(&input["drawn"]))
        .sealed_push(&to, &bytes(&input["plain"]), padding)
        .map(|sealed| json!(encode_base64(&sealed)))
        .map_err(|error| error.kind())
}

pub(super) fn push_open(input: &Value) -> Result<Value, &'static str> {
    let (key, auth) = (agreement_key(input)?, auth(input)?);
    RustCrypto::verifying()
        .opened_push(&key, &auth, &bytes(&input["sealed"]))
        .map(|plain| json!(encode_base64(plain.expose())))
        .map_err(|error| error.kind())
}

pub(super) fn coded_seal(input: &Value) -> Result<Value, &'static str> {
    let record_size = u32::try_from(input["record_size"].as_u64().unwrap()).unwrap();
    let key_id = bytes(&input["key_id"]);
    pure(unhex(&input["drawn"]))
        .sealed_coded(
            &shared(input),
            Coding::new(record_size, &key_id),
            &bytes(&input["plain"]),
        )
        .map(|sealed| json!(encode_base64(&sealed)))
        .map_err(|error| error.kind())
}

pub(super) fn coded_open(input: &Value) -> Result<Value, &'static str> {
    RustCrypto::verifying()
        .opened_coded(&shared(input), &bytes(&input["sealed"]))
        .map(|plain| json!(encode_base64(plain.expose())))
        .map_err(|error| error.kind())
}

/// What `coded-read/` answers: the header of the body, read by the crate
/// alone, or nothing where it is none.
pub(super) fn coded_read(input: &Value) -> Value {
    let sealed = bytes(&input["sealed"]);
    Coded::read(&sealed).map_or(Value::Null, |read| {
        json!({
            "salt": encode_base64(&read.salt),
            "record_size": read.coding.record_size,
            "key_id": encode_base64(read.coding.key_id),
            "records": encode_base64(read.records),
        })
    })
}
