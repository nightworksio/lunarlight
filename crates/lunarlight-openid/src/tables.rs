//! What the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read: every refusal's kind and what it
//! says, in the order the refusals are declared, with `{what}` and
//! `{timing}` for what they name; every timing's name and the end of a
//! sentence it is; the algorithms a token is checked with by their JWS
//! names; and the bounds it is read and checked within.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{ALGORITHMS, FEWEST_RSA_BITS, LEEWAY, MOST_TOKEN_BYTES, Refused, Timing};

/// Every refusal, in the order its variant is declared.
fn refusals() -> Vec<Refused> {
    let what = || "{what}".to_owned();
    vec![
        Refused::Malformed { what: what() },
        Refused::WrongSignature,
        Refused::OutsideTolerance {
            timing: Timing::Expired,
        },
        Refused::UnusableKey,
        Refused::UnknownKey,
        Refused::Algorithm,
        Refused::Critical,
        Refused::UnfitKey,
        Refused::WrongIssuer,
        Refused::WrongAudience,
        Refused::WrongNonce,
        Refused::StaleSignIn,
        Refused::WrongClaim { what: what() },
    ]
}

/// Where the variant of `refused` is declared. The match names every
/// variant, so one added to `Refused` does not build here until it has its
/// place, and the test asks that `refusals` puts it there.
const fn place(refused: &Refused) -> usize {
    match refused {
        Refused::Malformed { .. } => 0,
        Refused::WrongSignature => 1,
        Refused::OutsideTolerance { .. } => 2,
        Refused::UnusableKey => 3,
        Refused::UnknownKey => 4,
        Refused::Algorithm => 5,
        Refused::Critical => 6,
        Refused::UnfitKey => 7,
        Refused::WrongIssuer => 8,
        Refused::WrongAudience => 9,
        Refused::WrongNonce => 10,
        Refused::StaleSignIn => 11,
        Refused::WrongClaim { .. } => 12,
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
                .map(|refused| {
                    let said = refused.to_string();
                    let expired = Timing::Expired.to_string();
                    [refused.kind().to_owned(), said.replace(&expired, "{timing}")]
                })
                .collect::<Vec<_>>(),
            "TIMINGS": Timing::ALL
                .iter()
                .map(|timing| [timing.name().to_owned(), timing.to_string()])
                .collect::<Vec<_>>(),
            "FEWEST_RSA_BITS": FEWEST_RSA_BITS,
            "MOST_TOKEN_BYTES": MOST_TOKEN_BYTES,
            "ALGORITHMS": ALGORITHMS
                .iter()
                .map(|algorithm| algorithm.jws())
                .collect::<Vec<_>>(),
            "LEEWAY": LEEWAY.as_secs(),
        }))
        .unwrap();
}
