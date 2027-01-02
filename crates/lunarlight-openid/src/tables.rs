//! What the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read: every refusal's kind and what it
//! says, in the order the refusals are declared, with `{what}` and
//! `{timing}` for what they name; every timing's name and the end of a
//! sentence it is; the algorithms a token is checked with by their JWS
//! names; and the bounds it is read and checked within.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::{ALGORITHMS, FEWEST_RSA_BITS, LEEWAY, MOST_TOKEN_BYTES, Timing, TokenError};

/// Every refusal, in the order its variant is declared.
fn refusals() -> Vec<TokenError> {
    let what = || "{what}".to_owned();
    vec![
        TokenError::Malformed { what: what() },
        TokenError::WrongSignature,
        TokenError::OutsideTolerance {
            timing: Timing::Expired,
        },
        TokenError::UnusableKey,
        TokenError::UnknownKey,
        TokenError::Algorithm,
        TokenError::Critical,
        TokenError::UnfitKey,
        TokenError::WrongIssuer,
        TokenError::WrongAudience,
        TokenError::WrongNonce,
        TokenError::StaleSignIn,
        TokenError::WrongClaim { what: what() },
    ]
}

/// Where the variant of `refused` is declared. The match names every
/// variant, so one added to `TokenError` does not build here until it has its
/// place, and the test asks that `refusals` puts it there.
const fn place(refused: &TokenError) -> usize {
    match refused {
        TokenError::Malformed { .. } => 0,
        TokenError::WrongSignature => 1,
        TokenError::OutsideTolerance { .. } => 2,
        TokenError::UnusableKey => 3,
        TokenError::UnknownKey => 4,
        TokenError::Algorithm => 5,
        TokenError::Critical => 6,
        TokenError::UnfitKey => 7,
        TokenError::WrongIssuer => 8,
        TokenError::WrongAudience => 9,
        TokenError::WrongNonce => 10,
        TokenError::StaleSignIn => 11,
        TokenError::WrongClaim { .. } => 12,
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
