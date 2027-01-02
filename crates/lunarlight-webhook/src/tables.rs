//! What the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read: the name of every vendor of the
//! catalogue, every refusal's kind and what it says, in the order the
//! refusals are declared, with `{what}`, `{reason}` and `{timing}` for what
//! they name, and every timing's name and the end of a sentence it is; and
//! the bounds a pushed token is read within, and each cloud of the Bot
//! Framework with its issuer and its metadata, its leeway and the claim
//! that names its service; and the most signatures of a delivery that are tried, and the
//! widest tolerance a caller may set, in seconds. They are written from a
//! build with `id-token`, which holds them all. The algorithms and the
//! leeway of an ID token are `lunarlight-openid`'s, in its tables.

#![cfg(feature = "id-token")]

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::openid::{self, BOT_FRAMEWORK_LEEWAY, BotFramework, SERVICE_URL};
use crate::{MOST_SIGNATURES, MOST_TOLERANCE, Scheme, SeenError, Timing, VerifyError, vendors};

/// Every refusal, in the order its variant is declared.
fn refusals() -> Vec<VerifyError> {
    let what = || "{what}".to_owned();
    vec![
        VerifyError::Missing { what: what() },
        VerifyError::Repeated { what: what() },
        VerifyError::Malformed { what: what() },
        VerifyError::WrongSignature,
        VerifyError::OutsideTolerance {
            timing: Timing::Expired,
        },
        VerifyError::Replayed,
        VerifyError::Unidentified,
        VerifyError::Unkept {
            reason: SeenError::new("{reason}"),
        },
        VerifyError::NoKey,
        VerifyError::UnusableKey,
        VerifyError::UnknownKey,
        VerifyError::Unaddressed,
        VerifyError::Algorithm,
        VerifyError::Critical,
        VerifyError::UnfitKey,
        VerifyError::WrongIssuer,
        VerifyError::WrongAudience,
        VerifyError::WrongAccount,
        VerifyError::WrongNonce,
        VerifyError::StaleSignIn,
        VerifyError::WrongClaim { what: what() },
    ]
}

/// Where the variant of `refused` is declared. The match names every
/// variant, so one added to `VerifyError` does not build here until it has its
/// place, and the test asks that `refusals` puts it there.
fn place(refused: &VerifyError) -> usize {
    match refused {
        VerifyError::Missing { .. } => 0,
        VerifyError::Repeated { .. } => 1,
        VerifyError::Malformed { .. } => 2,
        VerifyError::WrongSignature => 3,
        VerifyError::OutsideTolerance { .. } => 4,
        VerifyError::Replayed => 5,
        VerifyError::Unidentified => 6,
        VerifyError::Unkept { .. } => 7,
        VerifyError::NoKey => 8,
        VerifyError::UnusableKey => 9,
        VerifyError::UnknownKey => 10,
        VerifyError::Unaddressed => 11,
        VerifyError::Algorithm => 12,
        VerifyError::Critical => 13,
        VerifyError::UnfitKey => 14,
        VerifyError::WrongIssuer => 15,
        VerifyError::WrongAudience => 16,
        VerifyError::WrongAccount => 17,
        VerifyError::WrongNonce => 18,
        VerifyError::StaleSignIn => 19,
        VerifyError::WrongClaim { .. } => 20,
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
            "VENDORS": vendors::ALL.iter().map(Scheme::name).collect::<Vec<_>>(),
            "BOT_FRAMEWORK_CLOUDS": BotFramework::ALL
                .iter()
                .map(|cloud| [cloud.name(), cloud.issuer(), cloud.metadata()])
                .collect::<Vec<_>>(),
            "BOT_FRAMEWORK_LEEWAY": BOT_FRAMEWORK_LEEWAY.as_secs(),
            "SERVICE_URL": SERVICE_URL,
            "FEWEST_RSA_BITS": openid::FEWEST_RSA_BITS,
            "MOST_SIGNATURES": MOST_SIGNATURES,
            "MOST_TOLERANCE": MOST_TOLERANCE.as_secs(),
            "MOST_TOKEN_BYTES": openid::MOST_TOKEN_BYTES,
            "TOKEN_SKEW": openid::SKEW,
        }))
        .unwrap();
}
