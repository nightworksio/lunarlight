//! The cases of `password/make/` and `password/check/`.

use lunarlight_crypto::password::{
    Hashing, Limits, Making, PasswordError, PasswordHash, QT_ITERATIONS,
};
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

/// How a case is read: within the default limits, each moved where the
/// case names it, and a Qt hash at the iterations it names or the default.
fn reading(input: &Value) -> (Limits, u32) {
    let given = input.get("reading").cloned().unwrap_or_else(|| json!({}));
    let moved = |name: &str| given.get(name).map(|_| number(&given, name));
    let mut limits = Limits::new();
    if let Some(memory) = moved("memory") {
        limits = limits.memory(memory);
    }
    if let Some(passes) = moved("passes") {
        limits = limits.passes(passes);
    }
    if let Some(lanes) = moved("lanes") {
        limits = limits.lanes(lanes);
    }
    if let Some(cost) = moved("cost") {
        limits = limits.cost(cost);
    }
    (limits, moved("qt_iterations").unwrap_or(QT_ITERATIONS))
}

/// The hash `password/make/` makes, held to the floor unless the case
/// says `below_floor`. What is made checks the password it was made of and
/// not another, and is read back as itself.
pub(super) fn make(input: &Value) -> Result<Value, &'static str> {
    let password = Secret::new(text(&input["password"]).to_owned());
    let hashing = hashing(&input["hashing"]);
    let making = match input.get("below_floor") {
        Some(Value::Bool(true)) => hashing.below_floor(),
        None => Making::from(hashing),
        Some(other) => panic!("below_floor is true where it is given, not {other}"),
    };
    let made = PasswordHash::salted(making, &password, &unhex(&input["salt"]))
        .map_err(PasswordError::kind)?;
    assert!(made.verifies(&password));
    // Another password differs at its start: bcrypt checks the first 72
    // bytes alone, so one that differs past them would check.
    assert!(!made.verifies(&Secret::new(format!(".{}", password.expose()))));
    let written = made.written();
    let iterations = match hashing {
        Hashing::QtPbkdf2Sha512 { iterations } => iterations,
        _ => QT_ITERATIONS,
    };
    assert_eq!(
        PasswordHash::read_within(written.expose(), &Limits::new(), iterations),
        Ok(made)
    );
    Ok(json!(written.expose()))
}

/// How the hash `password/check/` reads was made, whether its password
/// checks against it, and the hash written back.
pub(super) fn check(input: &Value) -> Result<Value, &'static str> {
    let (limits, iterations) = reading(input);
    let read = PasswordHash::read_within(text(&input["written"]), &limits, iterations)
        .map_err(PasswordError::kind)?;
    let password = Secret::new(text(&input["password"]).to_owned());
    Ok(json!({
        "hashing": described(read.hashing()),
        "verifies": read.verifies(&password),
        "written": read.written().expose(),
    }))
}
