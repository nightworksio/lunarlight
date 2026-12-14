//! The gate, which looks for known secrets however a text writes them, and
//! the values learned while the process runs, let go of by a clock the host
//! tells the time.
//!
//! Every call that sets something of the values learned answers a handle of
//! the same values, which the host frees as it frees the one it called, so
//! calls chain as they do in the packages.

use std::mem::MaybeUninit;

use lunarlight_bridge::redact::{Gate, Learned, Told};

use super::LunarlightRedactor;
use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, bytes, called, handed, held,
    place, text, told,
};

/// What looks for known secrets, however a text writes them.
pub struct LunarlightGate(Gate);

/// Values learned while the process runs, removed by the redactor it hands
/// out.
pub struct LunarlightLearned(Learned);

/// A clock the host tells the time, since it cannot be called back: it sets
/// the time before it calls in, and every handle of the values learned that
/// was handed it tells the same.
pub struct LunarlightTold(pub(crate) Told);

/// A gate for the JSON list of texts at `secrets`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_gate_new(
    secrets: *const u8,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightGate>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `secrets_len` bytes at `secrets`.
        let secrets = unsafe { text(secrets, secrets_len) }?;
        handed(out, LunarlightGate(Gate::new(secrets)?))
    })
}

/// Whether the bytes at `text` hold a secret, however it is written in them.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_gate_finds(
    gate: Option<&LunarlightGate>,
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<bool>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let gate = held(gate, "the gate")?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { bytes(text, text_len) }?;
        told(out, gate.0.finds(text))
    })
}

/// The text at `text`, where it holds no secret; a failure of kind `leak`,
/// which names none, where it holds one.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_gate_check(
    gate: Option<&LunarlightGate>,
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let gate = held(gate, "the gate")?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        answered(out, gate.0.check(text)?)
    })
}

/// The text at `text` redacted by `redactor`, where what is left holds no
/// secret; a failure of kind `leak` where it holds one all the same.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_gate_redacted(
    gate: Option<&LunarlightGate>,
    redactor: Option<&LunarlightRedactor>,
    text: *const u8,
    text_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let gate = held(gate, "the gate")?;
        let redactor = held(redactor, "the redactor")?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        answered(out, gate.0.redacted(&redactor.0, text)?)
    })
}

/// Frees `gate`. A null `gate` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_gate_free(gate: Option<Box<LunarlightGate>>) {
    drop(gate);
}

/// Values learned for a redactor of the rules at `rules`, none of them yet,
/// each left alone where it is shorter than `shortest` characters.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_learned_new(
    rules: *const u8,
    rules_len: usize,
    shortest: u32,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `rules_len` bytes at `rules`.
        let rules = unsafe { text(rules, rules_len) }?;
        handed(out, LunarlightLearned(Learned::new(rules, shortest)?))
    })
}

/// The same values, letting go of a value by the time `told` is told.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_told(
    learned: Option<&LunarlightLearned>,
    told: Option<&LunarlightTold>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        let told = held(told, "the clock")?;
        handed(out, LunarlightLearned(learned.0.told(&told.0)))
    })
}

/// The same values, holding a value `seconds` past its expiry.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_margin(
    learned: Option<&LunarlightLearned>,
    seconds: f64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        handed(out, LunarlightLearned(learned.0.margin(seconds)?))
    })
}

/// The same values, holding a value that was only sent for `seconds`.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_retained(
    learned: Option<&LunarlightLearned>,
    seconds: f64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        handed(out, LunarlightLearned(learned.0.retained(seconds)?))
    })
}

/// The same values, taking `many` values for many.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_crowded_past(
    learned: Option<&LunarlightLearned>,
    many: u32,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        handed(out, LunarlightLearned(learned.0.crowded_past(many)?))
    })
}

/// The same values, removing each value in every spelling as well.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_spelled(
    learned: Option<&LunarlightLearned>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        handed(out, LunarlightLearned(learned.0.spelled()))
    })
}

/// Holds the secret the JSON at `secret` writes, `{ "value", "name" }`, for
/// as long as the process runs.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_learned_keep(
    learned: Option<&LunarlightLearned>,
    secret: *const u8,
    secret_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        // SAFETY: the caller lends `secret_len` bytes at `secret`.
        let secret = unsafe { text(secret, secret_len) }?;
        learned.0.keep(secret)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Holds the secret the JSON at `secret` writes until it can no longer be
/// valid: it expires `expires` milliseconds after the Unix epoch.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_learned_keep_until(
    learned: Option<&LunarlightLearned>,
    secret: *const u8,
    secret_len: usize,
    expires: f64,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        // SAFETY: the caller lends `secret_len` bytes at `secret`.
        let secret = unsafe { text(secret, secret_len) }?;
        learned.0.keep_until(secret, expires)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Holds every secret of the text the JSON at `text` writes until it can no
/// longer be valid: a list of `{ "plain": text }` and
/// `{ "secret": { "value", "name" } }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_learned_sent(
    learned: Option<&LunarlightLearned>,
    text: *const u8,
    text_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        learned.0.sent(text)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Whether more values are held than are many, told once each time it
/// becomes so, written to `crowded`, and how many are held then, written to
/// `count`, which is 0 where it is not so.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_crowded(
    learned: Option<&LunarlightLearned>,
    crowded: Option<&mut MaybeUninit<bool>>,
    count: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        let (crowded, count) = (place(crowded)?, place(count)?);
        let held = learned.0.crowded();
        crowded.write(held.is_some());
        count.write(held.unwrap_or_default());
        Ok(LunarlightStatus::Done)
    })
}

/// A redactor of the rules and every value held now.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_redactor(
    learned: Option<&LunarlightLearned>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightRedactor>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        handed(out, LunarlightRedactor(learned.0.redactor()?))
    })
}

/// A gate for every value held now of at least the shortest length.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_gate(
    learned: Option<&LunarlightLearned>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightGate>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let learned = held(learned, "the learned handle")?;
        handed(out, LunarlightGate(learned.0.gate()?))
    })
}

/// Frees `learned`, this handle of the values. A null `learned` is nothing
/// to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_free(learned: Option<Box<LunarlightLearned>>) {
    drop(learned);
}

/// A clock that has not been told the time, which tells the first instant
/// there is, at which no value is let go.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_new(
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTold>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || handed(out, LunarlightTold(Told::new())))
}

/// Tells `told` the time, `millis` milliseconds after the Unix epoch.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_set(
    told: Option<&LunarlightTold>,
    millis: f64,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        held(told, "the clock")?.0.set(millis);
        Ok(LunarlightStatus::Done)
    })
}

/// The time `told` was told last, in milliseconds after the Unix epoch, or
/// `NaN` where it was told none.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_now(
    told: Option<&LunarlightTold>,
    out: Option<&mut MaybeUninit<f64>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let now = held(told, "the clock")?.0.now();
        self::told(out, now)
    })
}

/// Frees `told`, this handle of the clock. A null `told` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_free(told: Option<Box<LunarlightTold>>) {
    drop(told);
}
