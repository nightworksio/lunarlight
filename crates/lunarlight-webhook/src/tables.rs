//! What the twins in other languages hold themselves to, written into
//! `tables.json` for their tests to read: the name of every vendor of the
//! catalogue, every refusal's kind and what it says, in the order the
//! refusals are declared, with `{what}`, `{reason}` and `{timing}` for what
//! they name, and every timing's name and the end of a sentence it is; and
//! the bounds a token is read within, the algorithms an ID token is checked
//! with by their JWS names, and each cloud of the Bot Framework with its
//! issuer and its metadata, its leeway and the claim that names its
//! service; and the most signatures of a delivery that are tried, and the
//! widest tolerance a caller may set, in seconds. They are written from a
//! build with `id-token`, which holds them all.

#![cfg(feature = "id-token")]

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::openid::{self, BOT_FRAMEWORK_LEEWAY, BotFramework, SERVICE_URL};
use crate::{MOST_SIGNATURES, MOST_TOLERANCE, Refused, Scheme, SeenError, Timing, vendors};

/// Every refusal, in the order its variant is declared.
fn refusals() -> Vec<Refused> {
    let what = || "{what}".to_owned();
    vec![
        Refused::Missing { what: what() },
        Refused::Repeated { what: what() },
        Refused::Malformed { what: what() },
        Refused::WrongSignature,
        Refused::OutsideTolerance {
            timing: Timing::Expired,
        },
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
        Refused::Critical,
        Refused::UnfitKey,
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
        Refused::OutsideTolerance { .. } => 4,
        Refused::Replayed => 5,
        Refused::Unidentified => 6,
        Refused::Unkept { .. } => 7,
        Refused::NoKey => 8,
        Refused::UnusableKey => 9,
        Refused::UnknownKey => 10,
        Refused::Unaddressed => 11,
        Refused::Algorithm => 12,
        Refused::Critical => 13,
        Refused::UnfitKey => 14,
        Refused::WrongIssuer => 15,
        Refused::WrongAudience => 16,
        Refused::WrongAccount => 17,
        Refused::WrongNonce => 18,
        Refused::StaleSignIn => 19,
        Refused::WrongClaim { .. } => 20,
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
            "MOST_TOKEN_BYTES": openid::MOST,
            "TOKEN_SKEW": openid::SKEW,
            "TOKEN_ALGORITHMS": openid::ALGORITHMS
                .iter()
                .map(|algorithm| algorithm.jws())
                .collect::<Vec<_>>(),
            "TOKEN_LEEWAY": openid::id_token::LEEWAY.as_secs(),
        }))
        .unwrap();
}
