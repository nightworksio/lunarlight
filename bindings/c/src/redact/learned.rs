//! The gate, which looks for known secrets however a text writes them, and
//! the values learned while the process runs, let go of by a clock the host
//! tells the time.
//!
//! Every call that sets something of the values learned answers a handle of
//! the same values, which the host frees as it frees the one it called, so
//! calls chain as they do in the packages. It is refused, as a failure of kind
//! `request`, once a value is learned or anything is asked of them but how
//! many are many.

use std::mem::MaybeUninit;

use lunarlight_bridge::Instant;
use lunarlight_bridge::redact::{Gate, Learned, Told};

use super::LunarlightRedactor;
use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, boundary, called,
    handed, handle, held, told,
};
use crate::secret::LunarlightSecret;

/// What looks for known secrets, however a text writes them.
pub struct LunarlightGate(Gate, Broken);

handle!(LunarlightGate(Gate));

/// Values learned while the process runs, removed by the redactor it hands
/// out.
pub struct LunarlightLearned(Learned, Broken);

handle!(LunarlightLearned(Learned));

/// A clock the host tells the time, since it cannot be called back: it sets
/// the time before it calls in, and every handle of the values learned that
/// was handed it tells the same.
pub struct LunarlightTold(pub(crate) Told, Broken);

handle!(LunarlightTold(Told));

/// A gate for the secrets whose handles `secrets` lends, each a text.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_gate_new(
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightGate>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[secrets(secrets, secrets_len)] => {
        Ok(handed(out, LunarlightGate::of(Gate::new(&secrets)?)))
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
    boundary!(failure, place[out], held[gate "the gate"], read[bytes(text, text_len)] => {
        Ok(told(out, gate.0.finds(text)))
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
    boundary!(failure, place[out], held[gate "the gate"], read[text(text, text_len)] => {
        Ok(answered(out, gate.0.check(text)?))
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
    boundary!(failure, place[out], held[gate "the gate", redactor "the redactor"], read[text(text, text_len)] => {
        Ok(answered(out, gate.0.redacted(&redactor.0, text)?))
    })
}

/// Frees `_gate`. A null `_gate` is nothing to free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_gate_free(_gate: Option<Box<LunarlightGate>>) {}

/// Values learned for a redactor of the rules at `rules`, each value they
/// know the one at its place among the handles of `secrets`, none of them
/// learned yet, each left alone where it is shorter than `shortest`
/// characters.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_learned_new(
    rules: *const u8,
    rules_len: usize,
    shortest: u32,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], read[text(rules, rules_len), secrets(secrets, secrets_len)] => {
        let learned = Learned::new(rules, shortest, &secrets)?;
        Ok(handed(out, LunarlightLearned::of(learned)))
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
    boundary!(failure, place[out], held[learned "the learned handle", told "the clock"] => {
        Ok(handed(out, LunarlightLearned::of(learned.0.told(&told.0)?)))
    })
}

/// The same values, holding a value `seconds`, a whole number of them, past
/// its expiry.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_margin_seconds(
    learned: Option<&LunarlightLearned>,
    seconds: u64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[learned "the learned handle"] => {
        Ok(handed(
            out,
            LunarlightLearned::of(learned.0.margin(seconds)?),
        ))
    })
}

/// The same values, holding a value that was only sent for `seconds`, a
/// whole number of them.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_retained_seconds(
    learned: Option<&LunarlightLearned>,
    seconds: u64,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[learned "the learned handle"] => {
        Ok(handed(
            out,
            LunarlightLearned::of(learned.0.retained(seconds)?),
        ))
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
    boundary!(failure, place[out], held[learned "the learned handle"] => {
        Ok(handed(
            out,
            LunarlightLearned::of(learned.0.crowded_past(many)?),
        ))
    })
}

/// The same values, removing each value in every spelling as well.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_spelled(
    learned: Option<&LunarlightLearned>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightLearned>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[learned "the learned handle"] => {
        Ok(handed(out, LunarlightLearned::of(learned.0.spelled()?)))
    })
}

/// Holds the secret `secret`, by its name, for as long as the process
/// runs, or until it can no longer be valid where it carries when it
/// expires. The handle is lent and not given: it is still the host's after.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_keep(
    learned: Option<&LunarlightLearned>,
    secret: Option<&LunarlightSecret>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, held[learned "the learned handle"] => {
        learned.0.keep(&held(secret, "the secret")?.0)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Holds the secret `secret`, by its name, until it can no longer be
/// valid: it expires `milliseconds` after the Unix epoch. The handle is lent
/// and not given: it is still the host's after.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_keep_until_ms(
    learned: Option<&LunarlightLearned>,
    secret: Option<&LunarlightSecret>,
    milliseconds: i64,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, held[learned "the learned handle"] => {
        let secret = held(secret, "the secret")?;
        learned
            .0
            .keep_until(&secret.0, Instant::of(milliseconds)?)?;
        Ok(LunarlightStatus::Done)
    })
}

/// Holds every secret of the text the JSON at `text` writes until it can no
/// longer be valid: plain, or a list of `{ "plain": text }` and
/// `{ "secret": place }`, each secret the one at its place among the
/// handles of `secrets`, by its name: one that carries when it expires
/// until it can no longer be valid, any other for the time retained.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_learned_sent(
    learned: Option<&LunarlightLearned>,
    text: *const u8,
    text_len: usize,
    secrets: *const *const LunarlightSecret,
    secrets_len: usize,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, held[learned "the learned handle"], read[text(text, text_len), secrets(secrets, secrets_len)] => {
        learned.0.sent(text, &secrets)?;
        Ok(LunarlightStatus::Done)
    })
}

/// How many values are many, written to `many`, for a host to warn as it
/// nears it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_many(
    learned: Option<&LunarlightLearned>,
    many: Option<&mut MaybeUninit<usize>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[many], held[learned "the learned handle"] => {
        many.write(learned.0.many());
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
    boundary!(failure, place[crowded, count], held[learned "the learned handle"] => {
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
    boundary!(failure, place[out], held[learned "the learned handle"] => {
        Ok(handed(out, LunarlightRedactor::of(learned.0.redactor()?)))
    })
}

/// A gate for every value held now of at least the shortest length.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_gate(
    learned: Option<&LunarlightLearned>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightGate>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out], held[learned "the learned handle"] => {
        Ok(handed(out, LunarlightGate::of(learned.0.gate()?)))
    })
}

/// Frees `_learned`, this handle of the values. A null `_learned` is nothing
/// to free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_learned_free(_learned: Option<Box<LunarlightLearned>>) {}

/// A clock that has not been told the time, which tells the first instant
/// there is, at which no value is let go.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_new(
    out: Option<&mut MaybeUninit<Option<Box<LunarlightTold>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[out] => {
        Ok(handed(out, LunarlightTold::of(Told::new())))
    })
}

/// Tells `told` the time, `milliseconds` after the Unix epoch. A time before
/// the year -9999 or past the year 9999 is refused, and `told` then tells
/// none, at which no value is let go.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_set_ms(
    told: Option<&LunarlightTold>,
    milliseconds: i64,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let told = &held(told, "the clock")?.0;
        // Told none first, so that none is told where this one is refused.
        told.set(None);
        told.set(Some(Instant::of(milliseconds)?));
        Ok(LunarlightStatus::Done)
    })
}

/// Tells `told` that there is no time to tell, as a host does whose clock
/// cannot be read: no value is let go until it is told one.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_set_none(
    told: Option<&LunarlightTold>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        held(told, "the clock")?.0.set(None);
        Ok(LunarlightStatus::Done)
    })
}

/// Whether `told` was told a time last, written to `is_told`, and that time
/// in milliseconds after the Unix epoch, written to `milliseconds`, which is
/// 0 where it was told none.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_now_ms(
    told: Option<&LunarlightTold>,
    is_told: Option<&mut MaybeUninit<bool>>,
    milliseconds: Option<&mut MaybeUninit<i64>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    boundary!(failure, place[is_told, milliseconds] => {
        let now = held(told, "the clock")?.0.now();
        is_told.write(now.is_some());
        milliseconds.write(now.map_or(0, Instant::milliseconds));
        Ok(LunarlightStatus::Done)
    })
}

/// Frees `_told`, this handle of the clock. A null `_told` is nothing to free.
/// The handle is dropped as the call ends, which frees it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_told_free(_told: Option<Box<LunarlightTold>>) {}
