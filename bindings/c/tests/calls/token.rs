//! `token`: each call answered as the bridge answers it, a token, a code
//! or a TOTP code made handed back as a handle, and a text that is none, or
//! an answer with nowhere to go, refused.

use std::ptr;

use lunarlight_bridge::secret::{Answer as HeldAnswer, Secret as Held};
use lunarlight_bridge::token as bridge;
use lunarlight_c::token::{
    lunarlight_token_code_holds, lunarlight_token_code_kept, lunarlight_token_code_mint,
    lunarlight_token_hash, lunarlight_token_mint, lunarlight_token_random, lunarlight_token_read,
    lunarlight_token_totp_check, lunarlight_token_totp_code,
};

use super::surface::secret::{Answer, Secret, made};
use super::surface::token::{
    code_holds, code_kept, code_mint, hash, mint, random, read_token, totp_check, totp_code,
};
use super::surface::{Failure, Out, called};
use super::{NOT_UTF8, NOWHERE, UNREAD, declined, said, unplaced};

/// A shared key, as a JWK: 32 bytes of 7, and so nobody's.
fn shared() -> Vec<u8> {
    let key = lunarlight_encoding::encode_base64url(&[7; 32]);
    format!(r#"{{"kty":"oct","k":"{key}"}}"#).into_bytes()
}

/// A TOTP secret, in base32.
const TOTP: &[u8] = b"JBSWY3DPEHPK3PXPJBSWY3DPEHPK3PXP";

/// An answer as the vectors compare it: its JSON and each secret's value.
type Shown = Result<(String, Vec<Vec<u8>>), Failure>;

fn shown(answer: Result<Answer, Failure>) -> Shown {
    answer.map(|answer| {
        let values = answer.secrets().iter().map(Secret::expose).collect();
        (answer.json().to_owned(), values)
    })
}

fn held(answer: Result<HeldAnswer, Failure>) -> Shown {
    answer.map(|answer| {
        let values = answer
            .secrets()
            .iter()
            .map(|secret| secret.expose().to_vec())
            .collect();
        (answer.json().to_owned(), values)
    })
}

#[test]
fn a_token_minted_read_and_hashed_answers_as_the_bridge_s() {
    let shared = shared();
    let (key, key_held) = (Secret::new(&shared, None), Held::new(&shared, None));
    let minting = r#"{ "signing": { "id": "k1", "jwk": { "secret": 0 } }, "purpose": "invite", "lasts": 60, "now": { "milliseconds": 1800000000500 } }"#;
    for nonce in [[7; 16].as_slice(), &[]] {
        assert_eq!(
            shown(mint(minting, nonce, &[&key])),
            held(bridge::mint(minting, nonce, &[&key_held]))
        );
    }
    let minted = mint(minting, &[7; 16], &[&key]).unwrap();
    let value = minted.secrets()[0].expose();
    let (token, token_held) = (Secret::new(&value, None), Held::new(&value, None));
    let reading = r#"{ "keys": [{ "id": "k1", "jwk": { "secret": 0 } }], "purpose": "invite", "now": { "milliseconds": 1800000001000 }, "token": { "secret": 1 } }"#;
    for request in [reading, "{}"] {
        assert_eq!(
            read_token(request, &[&key, &token]),
            bridge::read_token(request, &[&key_held, &token_held])
        );
    }
    for random_bytes in [[0; 32].as_slice(), &[0; 31]] {
        assert_eq!(
            shown(random(random_bytes)),
            held(bridge::random(random_bytes))
        );
    }
    for request in [r#"{ "token": { "secret": 0 } }"#, "{}"] {
        assert_eq!(
            hash(request, &[&token]),
            bridge::hash(request, &[&token_held])
        );
    }
}

#[test]
fn a_one_time_code_answers_as_the_bridge_s() {
    let shared = shared();
    let (key, key_held) = (Secret::new(&shared, None), Held::new(&shared, None));
    let coding = r#"{ "key": { "secret": 0 }, "purpose": "sign-in", "subject": "ada" }"#;
    for drawn in [[3; 32].as_slice(), &[]] {
        assert_eq!(
            shown(code_mint(coding, drawn, &[&key])),
            held(bridge::code_mint(coding, drawn, &[&key_held]))
        );
    }
    let minted = code_mint(coding, &[3; 32], &[&key]).unwrap();
    let value = minted.secrets()[0].expose();
    let (code, code_held) = (Secret::new(&value, None), Held::new(&value, None));
    let kept = r#"{ "key": { "secret": 0 }, "purpose": "sign-in", "subject": "ada", "code": { "secret": 1 } }"#;
    for request in [kept, coding] {
        assert_eq!(
            code_kept(request, &[&key, &code]),
            bridge::code_kept(request, &[&key_held, &code_held])
        );
    }
    let kept_form: serde_json::Value = serde_json::from_str(minted.json()).unwrap();
    let holds = format!(
        r#"{{ "key": {{ "secret": 0 }}, "purpose": "sign-in", "subject": "ada", "kept": {}, "presented": {{ "secret": 1 }} }}"#,
        kept_form["kept"]
    );
    for request in [holds.as_str(), coding] {
        assert_eq!(
            code_holds(request, &[&key, &code]),
            bridge::code_holds(request, &[&key_held, &code_held])
        );
    }
}

#[test]
fn a_totp_code_answers_as_the_bridge_s() {
    let (secret, secret_held) = (Secret::new(TOTP, None), Held::new(TOTP, None));
    for request in [r#"{ "secret": { "secret": 0 }, "step": 1 }"#, "{}"] {
        assert_eq!(
            totp_code(request, &[&secret]).map(|code| code.expose()),
            bridge::totp_code(request, &[&secret_held]).map(|code| code.expose().to_vec())
        );
    }
    let code = totp_code(r#"{ "secret": { "secret": 0 }, "step": 1 }"#, &[&secret]).unwrap();
    let value = code.expose();
    let (presented, presented_held) = (Secret::new(&value, None), Held::new(&value, None));
    let checking = r#"{ "secret": { "secret": 0 }, "now": { "milliseconds": 30000 }, "presented": { "secret": 1 } }"#;
    for request in [checking, "{}"] {
        assert_eq!(
            totp_check(request, &[&secret, &presented]),
            bridge::totp_check(request, &[&secret_held, &presented_held])
        );
    }
}

#[test]
fn a_text_that_is_none_is_refused() {
    let (none, none_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    let refused = [
        declined(made(|out, minted, failure| {
            // SAFETY: the request is lent for the call.
            unsafe {
                lunarlight_token_mint(
                    none,
                    none_len,
                    none,
                    0,
                    ptr::null(),
                    0,
                    out,
                    minted,
                    failure,
                )
            }
        })),
        declined(made(|out, minted, failure| {
            // SAFETY: the request is lent for the call.
            unsafe {
                lunarlight_token_code_mint(
                    none,
                    none_len,
                    none,
                    0,
                    ptr::null(),
                    0,
                    out,
                    minted,
                    failure,
                )
            }
        })),
        declined(called(|out, failure| {
            // SAFETY: the request is lent for the call.
            unsafe { lunarlight_token_totp_code(none, none_len, ptr::null(), 0, out, failure) }
        })),
    ];
    for failure in &refused {
        assert_eq!(said(failure), UNREAD);
    }
    let texts = [
        lunarlight_token_read,
        lunarlight_token_hash,
        lunarlight_token_code_kept,
        lunarlight_token_code_holds,
        lunarlight_token_totp_check,
    ];
    for call in texts {
        let refused = declined(called(|out, failure| {
            // SAFETY: the request is lent for the call.
            unsafe { call(none, none_len, ptr::null(), 0, out, failure) }
        }));
        assert_eq!(said(&refused), UNREAD);
    }
}

#[test]
fn an_answer_with_nowhere_to_go_is_refused() {
    let (none, none_len) = (NOT_UTF8.as_ptr(), NOT_UTF8.len());
    unplaced(|failure| {
        let mut minted = Out::uninit();
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_token_mint(
                none,
                none_len,
                none,
                0,
                ptr::null(),
                0,
                None,
                Some(&mut minted),
                failure,
            )
        }
    });
    unplaced(|failure| {
        let mut minted = Out::uninit();
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_token_code_mint(
                none,
                none_len,
                none,
                0,
                ptr::null(),
                0,
                None,
                Some(&mut minted),
                failure,
            )
        }
    });
    unplaced(|failure| {
        let mut minted = Out::uninit();
        // SAFETY: nothing is lent.
        unsafe { lunarlight_token_random(none, 0, None, Some(&mut minted), failure) }
    });
    let unlisted = [
        declined(made(|out, _, failure| {
            // SAFETY: the request is lent for the call.
            unsafe {
                lunarlight_token_mint(none, none_len, none, 0, ptr::null(), 0, out, None, failure)
            }
        })),
        declined(made(|out, _, failure| {
            // SAFETY: the request is lent for the call.
            unsafe {
                lunarlight_token_code_mint(
                    none,
                    none_len,
                    none,
                    0,
                    ptr::null(),
                    0,
                    out,
                    None,
                    failure,
                )
            }
        })),
        declined(made(|out, _, failure| {
            // SAFETY: nothing is lent.
            unsafe { lunarlight_token_random(none, 0, out, None, failure) }
        })),
    ];
    for failure in &unlisted {
        assert_eq!(said(failure), ("request", NOWHERE));
    }
    unplaced(|failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_token_totp_code(none, none_len, ptr::null(), 0, None, failure) }
    });
    let texts = [
        lunarlight_token_read,
        lunarlight_token_hash,
        lunarlight_token_code_kept,
        lunarlight_token_code_holds,
        lunarlight_token_totp_check,
    ];
    for call in texts {
        unplaced(|failure| {
            // SAFETY: the request is lent for the call.
            unsafe { call(none, none_len, ptr::null(), 0, None, failure) }
        });
    }
}
