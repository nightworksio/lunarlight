//! The values learned, the gate and the clock they are told lent a null.

use lunarlight_c::redact::learned::{
    lunarlight_gate_check, lunarlight_gate_finds, lunarlight_gate_free, lunarlight_gate_new,
    lunarlight_gate_redacted, lunarlight_learned_crowded, lunarlight_learned_crowded_past,
    lunarlight_learned_free, lunarlight_learned_gate, lunarlight_learned_keep,
    lunarlight_learned_keep_until_ms, lunarlight_learned_many, lunarlight_learned_margin_seconds,
    lunarlight_learned_new, lunarlight_learned_redactor, lunarlight_learned_retained_seconds,
    lunarlight_learned_sent, lunarlight_learned_spelled, lunarlight_learned_told,
    lunarlight_told_free, lunarlight_told_new, lunarlight_told_now_ms, lunarlight_told_set_ms,
    lunarlight_told_set_none,
};

use super::super::surface::redact::{Gate, Learned, Redactor, Told};
use super::super::surface::secret::Secret;
use super::super::surface::{Out, checked};
use super::super::unheld;
use super::{NO_SECRETS, NOTHING, unplaced};

#[test]
fn every_call_refuses_an_answer_with_nowhere_to_go() {
    let (learned, told) = (Learned::new("{}", 4, &[]).unwrap(), Told::new());
    let held = learned.0.lent();

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_gate_new(NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_gate_finds(None, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_gate_check(None, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_gate_redacted(None, None, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_learned_new(b"{}".as_ptr(), 2, 4, NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_learned_told(held, told.0.lent(), None, failure));
    unplaced(|failure| lunarlight_learned_margin_seconds(held, 1, None, failure));
    unplaced(|failure| lunarlight_learned_retained_seconds(held, 1, None, failure));
    unplaced(|failure| lunarlight_learned_crowded_past(held, 1, None, failure));
    unplaced(|failure| lunarlight_learned_spelled(held, None, failure));
    unplaced(|failure| lunarlight_learned_many(held, None, failure));
    let mut count = Out::uninit();
    unplaced(|failure| lunarlight_learned_crowded(held, None, Some(&mut count), failure));
    let mut crowded = Out::uninit();
    unplaced(|failure| lunarlight_learned_crowded(held, Some(&mut crowded), None, failure));
    unplaced(|failure| lunarlight_learned_redactor(held, None, failure));
    unplaced(|failure| lunarlight_learned_gate(held, None, failure));
    unplaced(|failure| lunarlight_told_new(None, failure));
    let mut milliseconds = Out::uninit();
    unplaced(|failure| {
        lunarlight_told_now_ms(told.0.lent(), None, Some(&mut milliseconds), failure)
    });
    let mut is_told = Out::uninit();
    unplaced(|failure| lunarlight_told_now_ms(told.0.lent(), Some(&mut is_told), None, failure));
}

#[test]
fn every_call_refuses_a_null_handle_and_frees_one() {
    let (gate, redactor) = (Gate::new(&[]).unwrap(), Redactor::new("{}", &[]).unwrap());
    let (learned, told) = (Learned::new("{}", 4, &[]).unwrap(), Told::new());
    let secret = Secret::new(b"hunter2", None);
    let held = learned.0.lent();

    unheld("the gate", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_gate_finds(None, NOTHING, 0, out, failure) }
    });
    unheld("the gate", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_gate_check(None, NOTHING, 0, out, failure) }
    });
    unheld("the gate", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_gate_redacted(None, redactor.0.lent(), NOTHING, 0, out, failure) }
    });
    unheld("the redactor", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_gate_redacted(gate.0.lent(), None, NOTHING, 0, out, failure) }
    });
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_told(None, told.0.lent(), out, failure)
    });
    unheld("the clock", |out, failure| {
        lunarlight_learned_told(held, None, out, failure)
    });
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_margin_seconds(None, 1, out, failure)
    });
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_retained_seconds(None, 1, out, failure)
    });
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_crowded_past(None, 1, out, failure)
    });
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_spelled(None, out, failure)
    });
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_many(None, out, failure)
    });
    let mut count = Out::uninit();
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_crowded(None, out, Some(&mut count), failure)
    });
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_redactor(None, out, failure)
    });
    unheld("the learned handle", |out, failure| {
        lunarlight_learned_gate(None, out, failure)
    });
    let mut milliseconds = Out::uninit();
    unheld("the clock", |out, failure| {
        lunarlight_told_now_ms(None, out, Some(&mut milliseconds), failure)
    });
    for (what, kept) in [
        (
            "the learned handle",
            checked(|failure| lunarlight_learned_keep(None, secret.0.lent(), failure)),
        ),
        (
            "the secret",
            checked(|failure| lunarlight_learned_keep(held, None, failure)),
        ),
        (
            "the learned handle",
            checked(|failure| lunarlight_learned_keep_until_ms(None, secret.0.lent(), 1, failure)),
        ),
        (
            "the secret",
            checked(|failure| lunarlight_learned_keep_until_ms(held, None, 1, failure)),
        ),
        (
            "the learned handle",
            checked(|failure| {
                // SAFETY: nothing is lent.
                unsafe { lunarlight_learned_sent(None, NOTHING, 0, NO_SECRETS, 0, failure) }
            }),
        ),
        (
            "the clock",
            checked(|failure| lunarlight_told_set_ms(None, 1, failure)),
        ),
        (
            "the clock",
            checked(|failure| lunarlight_told_set_none(None, failure)),
        ),
    ] {
        assert_eq!(kept.unwrap_err().message, format!("{what} is null"));
    }

    lunarlight_gate_free(None);
    lunarlight_learned_free(None);
    lunarlight_told_free(None);
}
