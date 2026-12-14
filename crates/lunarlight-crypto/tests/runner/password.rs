//! The cases of `password/make/` and `password/check/`.

use lunarlight_crypto::password::{Hashing, PasswordError, PasswordHash, Reading};
use lunarlight_secret::Secret;
use serde_json::{Value, json};

use super::{text, unhex};

/// The number a vector holds at `name` in `value`.
fn number(value: &Value, name: &str) -> u32 {
    u32::try_from(value[name].as_u64().unwrap()).unwrap()
}

/// How a vector says a password is hashed.
fn hashing(value: &Value) -> Hashing {
    match text(&value["name"]) {
        "argon2id" => Hashing::Argon2id {
            memory: number(value, "memory"),
            passes: number(value, "passes"),
            lanes: number(value, "lanes"),
        },
        "bcrypt" => Hashing::Bcrypt {
            cost: number(value, "cost"),
        },
        "qt-pbkdf2-sha512" => Hashing::QtPbkdf2Sha512 {
            iterations: number(value, "iterations"),
        },
        other => panic!("{other} is no hashing this runner knows"),
    }
}

/// `hashing` as a vector writes it.
fn described(hashing: Hashing) -> Value {
    let name = hashing.name();
    match hashing {
        Hashing::Argon2id {
            memory,
            passes,
            lanes,
        } => json!({ "name": name, "memory": memory, "passes": passes, "lanes": lanes }),
        Hashing::Bcrypt { cost } => json!({ "name": name, "cost": cost }),
        Hashing::QtPbkdf2Sha512 { iterations } => json!({ "name": name, "iterations": iterations }),
        other => panic!("{other:?} is no hashing this runner knows"),
    }
}

/// The bounds a case reads within: the defaults, each moved where the case
/// names it.
fn reading(input: &Value) -> Reading {
    let given = input.get("reading").cloned().unwrap_or_else(|| json!({}));
    let moved = |name: &str| given.get(name).map(|_| number(&given, name));
    let mut reading = Reading::new();
    if let Some(memory) = moved("memory") {
        reading = reading.with_most_memory(memory);
    }
    if let Some(passes) = moved("passes") {
        reading = reading.with_most_passes(passes);
    }
    if let Some(lanes) = moved("lanes") {
        reading = reading.with_most_lanes(lanes);
    }
    if let Some(cost) = moved("cost") {
        reading = reading.with_most_cost(cost);
    }
    if let Some(iterations) = moved("qt_iterations") {
        reading = reading.with_qt_iterations(iterations);
    }
    reading
}

/// The hash `password/make/` makes. What is made checks the password it
/// was made of and no other, and is read back as itself.
pub(super) fn make(input: &Value) -> Result<Value, &'static str> {
    let password = Secret::new(text(&input["password"]).to_owned());
    let hashing = hashing(&input["hashing"]);
    let made = PasswordHash::salted(hashing, &password, &unhex(&input["salt"]))
        .map_err(PasswordError::kind)?;
    assert!(made.verifies(&password));
    assert!(!made.verifies(&Secret::new(format!("{}.", password.expose()))));
    let written = made.written();
    let reading = match hashing {
        Hashing::QtPbkdf2Sha512 { iterations } => Reading::new().with_qt_iterations(iterations),
        _ => Reading::new(),
    };
    assert_eq!(PasswordHash::read_as(written.expose(), &reading), Ok(made));
    Ok(json!(written.expose()))
}

/// How the hash `password/check/` reads was made, whether its password
/// checks against it, and the hash written back.
pub(super) fn check(input: &Value) -> Result<Value, &'static str> {
    let read = PasswordHash::read_as(text(&input["written"]), &reading(input))
        .map_err(PasswordError::kind)?;
    let password = Secret::new(text(&input["password"]).to_owned());
    Ok(json!({
        "hashing": described(read.hashing()),
        "verifies": read.verifies(&password),
        "written": read.written().expose(),
    }))
}
