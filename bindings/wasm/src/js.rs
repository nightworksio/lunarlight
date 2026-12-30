//! The glue to the JavaScript host: the classes and functions the module
//! exports, each a thin turn of what the bridge answers, an engine's in a
//! module of its own below this one.
//!
//! It compiles for `wasm32-unknown-unknown` alone, where there is a host to
//! hand a value to. `vectors.sh` runs every vector through it.

use js_sys::{Error, Object, Reflect};
use lunarlight_bridge::Failure;
#[cfg(any(
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
use lunarlight_bridge::secret::{self, Secret, lent};
use wasm_bindgen::prelude::*;

/// The engines this build carries, each with its version, as JSON.
#[wasm_bindgen]
#[must_use]
pub fn versions() -> String {
    crate::versions()
}

/// `failure` as what the host catches: an `Error` with a `kind`, and a
/// `detail` that holds each text the failure says more by its name, as
/// `timing` names which time of a delivery is refused. The detail is an
/// object of its own, so no name of it stands in for one of the error's.
/// What the engine's error said in no language is not handed to a host of
/// the module, which has its words.
fn thrown(
    Failure {
        kind,
        message,
        detail,
        ..
    }: Failure,
) -> JsValue {
    let error = Error::new(&message);
    let said = Object::new();
    // A property set on an object just made, which nothing else can see
    // yet, is set: `Reflect.set` fails only on a frozen object or a proxy.
    for (name, value) in &detail {
        if let Some(text) = value.as_str() {
            let _kept = Reflect::set(&said, &name.as_str().into(), &text.into());
        }
    }
    let _kept = Reflect::set(&error, &"kind".into(), &kind.into());
    let _kept = Reflect::set(&error, &"detail".into(), &said.into());
    error.into()
}

/// The secrets a host hands beside a request, each the text at its place in
/// `values`, named as `names` names it there, held as the bridge's handles,
/// which wipe each when dropped: a JavaScript host holds no handle of the
/// module's, so a value crosses as a text, never written into the JSON.
#[cfg(any(
    feature = "redact",
    feature = "session",
    feature = "token",
    feature = "webhook"
))]
fn held(values: Vec<String>, names: Vec<JsValue>) -> Vec<Secret> {
    secret::held(
        values,
        &names
            .into_iter()
            .map(|name| name.as_string())
            .collect::<Vec<_>>(),
    )
}

/// The secret `value`, under `name` where it is given one: what a
/// JavaScript host hands over is taken whole, as no part of it is the
/// host's once it crosses.
#[cfg(feature = "redact")]
fn named(value: String, name: Option<String>) -> Secret {
    match name {
        Some(name) => Secret::of_text(value, Some(&name)),
        None => Secret::of_text(value, None),
    }
}

#[cfg(feature = "redact")]
mod redact;

#[cfg(feature = "session")]
mod session;

#[cfg(feature = "statement")]
mod statement;

#[cfg(feature = "token")]
mod token;

#[cfg(feature = "webauthn")]
mod webauthn;

#[cfg(feature = "webhook")]
mod webhook;
