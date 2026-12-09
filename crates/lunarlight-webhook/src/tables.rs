//! What the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read: the name of every vendor of the
//! catalogue, and every refusal's kind and what it says, in the order the
//! refusals are declared, with `{what}` and `{reason}` for what they name.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{Refused, Scheme, SeenError, vendors};

/// Every refusal, in the order its variant is declared.
fn refusals() -> Vec<Refused> {
    let what = || "{what}".to_owned();
    vec![
        Refused::Missing { what: what() },
        Refused::Repeated { what: what() },
        Refused::Malformed { what: what() },
        Refused::WrongSignature,
        Refused::OutsideTolerance,
        Refused::Replayed,
        Refused::Unidentified,
        Refused::Unkept {
            reason: SeenError::new("{reason}"),
        },
        Refused::NoKey,
        Refused::UnusableKey,
        Refused::UnknownKey,
        Refused::Unaddressed,
        Refused::Algorithm,
        Refused::WrongIssuer,
        Refused::WrongAudience,
        Refused::WrongAccount,
        Refused::WrongNonce,
        Refused::StaleSignIn,
        Refused::WrongClaim { what: what() },
    ]
}

/// Where the variant of `refused` is declared. The match names every
/// variant, so one added to `Refused` does not build here until it has its
/// place, and the test asks that `refusals` puts it there.
fn place(refused: &Refused) -> usize {
    match refused {
        Refused::Missing { .. } => 0,
        Refused::Repeated { .. } => 1,
        Refused::Malformed { .. } => 2,
        Refused::WrongSignature => 3,
        Refused::OutsideTolerance => 4,
        Refused::Replayed => 5,
        Refused::Unidentified => 6,
        Refused::Unkept { .. } => 7,
        Refused::NoKey => 8,
        Refused::UnusableKey => 9,
        Refused::UnknownKey => 10,
        Refused::Unaddressed => 11,
        Refused::Algorithm => 12,
        Refused::WrongIssuer => 13,
        Refused::WrongAudience => 14,
        Refused::WrongAccount => 15,
        Refused::WrongNonce => 16,
        Refused::StaleSignIn => 17,
        Refused::WrongClaim { .. } => 18,
    }
}

#[test]
fn the_tables_are_the_constants() {
    let refusals = refusals();
    for (at, refused) in refusals.iter().enumerate() {
        assert_eq!(place(refused), at, "{}", refused.kind());
    }
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "REFUSALS": refusals
                .iter()
                .map(|refused| [refused.kind().to_owned(), refused.to_string()])
                .collect::<Vec<_>>(),
            "VENDORS": vendors::ALL.iter().map(Scheme::name).collect::<Vec<_>>(),
        }))
        .unwrap();
}
