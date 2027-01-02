//! The host's WebCrypto, `crypto.subtle`, and the bytes handed to it and
//! back.
//!
//! Every call answers with a promise, or throws before it makes one where
//! what it is handed is not of its form, and each is caught as the same
//! refusal. A secret's bytes are copied into the host's memory to be
//! handed over, and that copy is zeroed once the call has taken it, as the
//! Rust side zeroes its own; what WebCrypto holds inside a key it keeps
//! where no script reads it. A private key is imported so that it cannot
//! be exported, but for one that carries no public key, whose public half
//! is read from the JWK it is exported as: that JWK's private members are
//! JavaScript strings, which nothing zeroes.

use js_sys::{Array, Object, Promise, Reflect, Uint8Array};
use lunarlight_encoding::decode_base64url;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use zeroize::Zeroizing;

use crate::checks;

#[wasm_bindgen]
extern "C" {
    /// The host's `SubtleCrypto`, which `crypto.subtle` is.
    #[derive(Clone)]
    pub(crate) type Subtle;

    #[wasm_bindgen(method, catch, js_name = importKey)]
    fn import_key(
        this: &Subtle,
        format: &str,
        data: &JsValue,
        algorithm: &JsValue,
        extractable: bool,
        usages: &Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = exportKey)]
    fn export_key(this: &Subtle, format: &str, key: &JsValue) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = sign)]
    fn sign_with(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        data: &Uint8Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = verify)]
    fn verify_with(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        signature: &Uint8Array,
        data: &Uint8Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn encrypt(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        data: &Uint8Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn decrypt(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        data: &Uint8Array,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = deriveBits)]
    fn derive_bits(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        length: u32,
    ) -> Result<Promise, JsValue>;

    #[wasm_bindgen(method, catch, js_name = deriveKey)]
    fn derive_key(
        this: &Subtle,
        algorithm: &JsValue,
        key: &JsValue,
        derived: &JsValue,
        extractable: bool,
        usages: &Array,
    ) -> Result<Promise, JsValue>;
}

/// What the host threw, or rejected a promise with.
pub(crate) struct Thrown(JsValue);

impl Thrown {
    /// Whether the host threw because it does not carry what it was asked
    /// for, which WebCrypto names `NotSupportedError`: a host without
    /// Ed25519, say, rather than a key it refuses.
    pub(crate) fn unsupported(&self) -> bool {
        let name = Reflect::get(&self.0, &JsValue::from_str("name"))
            .ok()
            .and_then(|name| name.as_string());
        checks::unsupported(name.as_deref())
    }
}

/// What `promise` settles to, where the call that made it did not throw.
async fn settled(promise: Result<Promise, JsValue>) -> Result<JsValue, Thrown> {
    JsFuture::from(promise.map_err(Thrown)?)
        .await
        .map_err(Thrown)
}

/// `bytes`, copied into the host's memory.
fn handed(bytes: &[u8]) -> Uint8Array {
    Uint8Array::from(bytes)
}

/// Zeroes `array`, a copy of bytes handed to the host that it has taken.
fn wiped(array: &Uint8Array) {
    array.fill(0, 0, array.length());
}

/// The bytes of the `ArrayBuffer` `buffer`.
fn bytes_of(buffer: &JsValue) -> Vec<u8> {
    Uint8Array::new(buffer).to_vec()
}

/// The bytes of the `ArrayBuffer` `buffer`, a secret: copied out, and the
/// host's copy zeroed.
fn secret_of(buffer: &JsValue) -> Zeroizing<Vec<u8>> {
    let array = Uint8Array::new(buffer);
    let bytes = Zeroizing::new(array.to_vec());
    wiped(&array);
    bytes
}

/// The usages a key is imported or derived for.
fn usages(names: &[&str]) -> Array {
    names.iter().copied().map(JsValue::from_str).collect()
}

/// A plain object of `members`, as WebCrypto takes an algorithm and its
/// parameters.
pub(crate) fn object(members: &[(&str, JsValue)]) -> JsValue {
    let made = Object::new();
    for (name, value) in members {
        // Setting a member of a plain object made here does not throw.
        let _ = Reflect::set(&made, &JsValue::from_str(name), value);
    }
    made.into()
}

/// The bytes the member `name` of the JWK `jwk` writes in base64url, as
/// WebCrypto exports every number of a key.
pub(crate) fn jwk_member(jwk: &JsValue, name: &str) -> Option<Vec<u8>> {
    let written = Reflect::get(jwk, &JsValue::from_str(name))
        .ok()?
        .as_string()?;
    decode_base64url(&written)
}

impl Subtle {
    /// The host's WebCrypto, where it has one.
    pub(crate) fn of_host() -> Option<Self> {
        let crypto = Reflect::get(&js_sys::global(), &JsValue::from_str("crypto")).ok()?;
        if !crypto.is_object() {
            return None;
        }
        let subtle = Reflect::get(&crypto, &JsValue::from_str("subtle")).ok()?;
        subtle.is_object().then(|| subtle.unchecked_into())
    }

    /// The key the bytes `data` are in the format `format`, imported as
    /// `algorithm` for `uses`. The host's copy of the bytes is zeroed once
    /// it has taken them.
    pub(crate) async fn imported(
        &self,
        format: &str,
        data: &[u8],
        algorithm: &JsValue,
        extractable: bool,
        uses: &[&str],
    ) -> Result<JsValue, Thrown> {
        let held = handed(data);
        let made = self.import_key(format, &held, algorithm, extractable, &usages(uses));
        let imported = settled(made).await;
        wiped(&held);
        imported
    }

    /// The key `key`, exported as a JWK.
    pub(crate) async fn jwk(&self, key: &JsValue) -> Result<JsValue, Thrown> {
        settled(self.export_key("jwk", key)).await
    }

    /// The signature of `data` by `key` under `algorithm`.
    pub(crate) async fn sign(
        &self,
        algorithm: &JsValue,
        key: &JsValue,
        data: &[u8],
    ) -> Result<Vec<u8>, Thrown> {
        let held = handed(data);
        let signed = settled(self.sign_with(algorithm, key, &held)).await;
        wiped(&held);
        signed.map(|signature| bytes_of(&signature))
    }

    /// Whether `signature` is `key`'s of `data` under `algorithm`.
    pub(crate) async fn verify(
        &self,
        algorithm: &JsValue,
        key: &JsValue,
        signature: &[u8],
        data: &[u8],
    ) -> Result<bool, Thrown> {
        let checked = self.verify_with(algorithm, key, &handed(signature), &handed(data));
        Ok(settled(checked).await?.as_bool() == Some(true))
    }

    /// `plain` encrypted under `key` as `algorithm` says. The host's copy of
    /// what was encrypted is zeroed once it is.
    pub(crate) async fn encrypted(
        &self,
        algorithm: &JsValue,
        key: &JsValue,
        plain: &[u8],
    ) -> Result<Vec<u8>, Thrown> {
        let held = handed(plain);
        let sealed = settled(self.encrypt(algorithm, key, &held)).await;
        wiped(&held);
        sealed.map(|sealed| bytes_of(&sealed))
    }

    /// `sealed` decrypted under `key` as `algorithm` says, the host's copy
    /// of what it holds zeroed once it is copied out.
    pub(crate) async fn decrypted(
        &self,
        algorithm: &JsValue,
        key: &JsValue,
        sealed: &[u8],
    ) -> Result<Zeroizing<Vec<u8>>, Thrown> {
        let opened = settled(self.decrypt(algorithm, key, &handed(sealed))).await?;
        Ok(secret_of(&opened))
    }

    /// `bits` bits `key` derives under `algorithm`, a secret.
    pub(crate) async fn derived_bits(
        &self,
        algorithm: &JsValue,
        key: &JsValue,
        bits: u32,
    ) -> Result<Zeroizing<Vec<u8>>, Thrown> {
        let derived = settled(self.derive_bits(algorithm, key, bits)).await?;
        Ok(secret_of(&derived))
    }

    /// The key `key` derives under `algorithm`, as `derived` for `uses`,
    /// kept inside WebCrypto, where no script reads it.
    pub(crate) async fn derived_key(
        &self,
        algorithm: &JsValue,
        key: &JsValue,
        derived: &JsValue,
        uses: &[&str],
    ) -> Result<JsValue, Thrown> {
        let made = self.derive_key(algorithm, key, derived, false, &usages(uses));
        settled(made).await
    }

    /// The key HKDF-SHA256 derives from the keying material `keying`, as
    /// `derived` for `uses`, under `salt` with `info`.
    pub(crate) async fn hkdf_key(
        &self,
        keying: &[u8],
        (salt, info): (&[u8], &[u8]),
        derived: &JsValue,
        uses: &[&str],
    ) -> Result<JsValue, Thrown> {
        let base = self
            .imported(
                "raw",
                keying,
                &JsValue::from_str("HKDF"),
                false,
                &["deriveKey"],
            )
            .await?;
        let salt = handed(salt);
        let made = self
            .derived_key(&hkdf(&salt, info), &base, derived, uses)
            .await;
        wiped(&salt);
        made
    }

    /// `bytes` bytes HKDF-SHA256 derives from the keying material
    /// `keying` under `salt` with `info`, a secret.
    pub(crate) async fn hkdf_bytes(
        &self,
        keying: &[u8],
        (salt, info): (&[u8], &[u8]),
        bytes: u32,
    ) -> Result<Zeroizing<Vec<u8>>, Thrown> {
        let base = self
            .imported(
                "raw",
                keying,
                &JsValue::from_str("HKDF"),
                false,
                &["deriveBits"],
            )
            .await?;
        let salt = handed(salt);
        let bits = bytes.saturating_mul(8);
        let derived = self.derived_bits(&hkdf(&salt, info), &base, bits).await;
        wiped(&salt);
        derived
    }
}

/// HKDF over SHA-256 under `salt` with `info`, as WebCrypto names it. The
/// salt may be a secret, such as a push subscription's `auth`, so it is
/// handed over as a copy its caller zeroes.
fn hkdf(salt: &Uint8Array, info: &[u8]) -> JsValue {
    object(&[
        ("name", "HKDF".into()),
        ("hash", "SHA-256".into()),
        ("salt", JsValue::from(salt.clone())),
        ("info", handed(info).into()),
    ])
}
