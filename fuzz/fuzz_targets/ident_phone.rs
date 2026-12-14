//! `lunarlight_ident::Phone::read_in` reads any text as a phone number,
//! under any plan of dialling, without stopping the process, and answers
//! each as it promises.
//!
//! A number it reads is `+` and from `Phone::LEAST_DIGITS` to E.164's
//! `Phone::MOST_DIGITS` digits, the first not a zero, read from a text of
//! at most `MOST_BYTES`; it reads again as itself, with no plan and under
//! the plan, and the digits dialled for it from the plan's country are no
//! more than a prefix and the number. A text in international form is read
//! the same whatever the plan. A text it refuses is refused by the kind
//! its text calls for: too long past the bound, empty without a digit, a
//! character none of a number's, and a number not in international form
//! only where the text has no `+`.

#![no_main]

use libfuzzer_sys::arbitrary::{self, Arbitrary};
use libfuzzer_sys::fuzz_target;
use lunarlight_ident::{
    Dialling, Kind, MOST_BYTES, MOST_PREFIX_DIGITS, PHONE_SEPARATORS, Phone, SEPARATORS, SPACES,
    Scheme,
};

#[derive(Debug, Arbitrary)]
struct Input {
    /// The plan's calling code, read into 1 to 999.
    code: u16,
    /// Its trunk and exit prefixes, each kept only where the plan takes it.
    trunk: Option<String>,
    exit: Option<String>,
    text: String,
}

fuzz_target!(|input: Input| {
    let plan = plan(&input);
    let text = input.text.as_str();
    let read = Phone::read_in(text, &plan);
    // A text in international form needs no plan, and any plan reads it
    // the same.
    if let Ok(international) = Phone::read(text) {
        assert_eq!(read.as_ref(), Ok(&international), "{text:?}");
    }
    match read {
        Ok(phone) => {
            assert!(text.len() <= MOST_BYTES, "{text:?}");
            let digits = phone.digits();
            assert_eq!(phone.as_str(), format!("+{digits}"));
            assert_eq!(phone.to_string(), phone.as_str());
            assert!(
                (Phone::LEAST_DIGITS..=Phone::MOST_DIGITS).contains(&digits.len()),
                "{text:?} is read as {phone}"
            );
            assert!(digits.bytes().all(|byte| byte.is_ascii_digit()), "{phone}");
            assert!(!digits.starts_with('0'), "{phone}");
            assert_eq!(Phone::read(phone.as_str()).as_ref(), Ok(&phone));
            assert_eq!(Phone::read_in(phone.as_str(), &plan).as_ref(), Ok(&phone));
            let dialled = phone.dialled_from(&plan);
            assert!(
                dialled.bytes().all(|byte| byte.is_ascii_digit()),
                "{dialled}"
            );
            assert!(
                dialled.len() <= MOST_PREFIX_DIGITS + Phone::MOST_DIGITS,
                "{dialled}"
            );
        }
        Err(refused) => {
            assert_eq!(refused.scheme(), Scheme::Phone);
            match refused.reason() {
                Kind::TooLong => assert!(text.len() > MOST_BYTES),
                Kind::Empty => assert!(!text.bytes().any(|byte| byte.is_ascii_digit())),
                Kind::Character => assert!(text.chars().any(|character| !written(character))),
                Kind::National => assert!(!text.contains('+'), "{text:?}"),
                Kind::Form | Kind::Length => {}
                other => panic!("{text:?} is refused as {other:?}, which no number is"),
            }
            if refused.reason() != Kind::TooLong {
                assert!(text.len() <= MOST_BYTES, "{text:?}");
            }
        }
    }
});

/// The plan the input names, with each prefix it takes.
fn plan(input: &Input) -> Dialling {
    let code = input.code % 999 + 1;
    let mut plan = Dialling::new(code).expect("a code from 1 to 999 is one");
    if let Some(trunk) = &input.trunk {
        plan = plan.clone().trunk(trunk).unwrap_or(plan);
    }
    if let Some(exit) = &input.exit {
        plan = plan.clone().exit(exit).unwrap_or(plan);
    }
    plan
}

/// Whether `character` is one a phone number is written with.
fn written(character: char) -> bool {
    character.is_ascii_digit()
        || character == '+'
        || SPACES.contains(&character)
        || SEPARATORS.contains(&character)
        || PHONE_SEPARATORS.contains(&character)
}
