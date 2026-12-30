//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds an answer and
//! the code of a refusal are read within, the bounds the parameters a
//! browser comes back with are read within, the bytes a verifier is drawn
//! from and the most characters a verifier and a state hold, how long a
//! token is held, how long a device waits between two requests for its
//! token, and how long a provider's keys are kept, with the bounds they
//! are read within; and how far a clock may be off as an access token is
//! read, how long and how many answers about one are kept, and the claims
//! that tell one from an ID token. Every length of time is in whole seconds,
//! as the twins count it.

use lunarlight_crypto::Limits;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::answer::{MOST_CODE, MOST_DEPTH};
use crate::token::MOST_ANSWER_BYTES;
use crate::token_form::{IN_AN_ID_TOKEN, OF_AN_ID_TOKEN};
use crate::{
    AccessTokens, DRAWN_BYTES, Device, Held, Introspector, MOST_CALLBACK_BYTES,
    MOST_CALLBACK_FIELDS, MOST_STATE_CHARS, MOST_VERIFIER_CHARS, Polling, ProviderKeys,
    ProviderMetadata,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ACCESS_LEEWAY": AccessTokens::LEEWAY.as_secs(),
            "DRAWN_BYTES": DRAWN_BYTES,
            "HELD_LONGEST": Held::LONGEST.as_secs(),
            "HELD_MARGIN": Held::MARGIN.as_secs(),
            "INTERVAL": Device::INTERVAL.as_secs(),
            "INTROSPECTED_KEEP": Introspector::KEEP.as_secs(),
            "INTROSPECTED_LEEWAY": Introspector::LEEWAY.as_secs(),
            "INTROSPECTED_LONGEST": Introspector::LONGEST.as_secs(),
            "INTROSPECTED_MOST_KEPT": Introspector::MOST_KEPT,
            "INTROSPECTED_MOST_REFUSED": Introspector::MOST_REFUSED,
            "INTROSPECTED_REFUSED": Introspector::REFUSED.as_secs(),
            "IN_AN_ID_TOKEN": IN_AN_ID_TOKEN.as_slice(),
            "KEYS_BETWEEN": ProviderKeys::BETWEEN.as_secs(),
            "KEYS_LAST": ProviderKeys::LAST.as_secs(),
            "KEYS_LEAST": ProviderKeys::LEAST.as_secs(),
            "KEYS_MOST": ProviderKeys::MOST.as_secs(),
            "KEYS_MOST_BYTES": Limits::new().most_bytes(),
            "KEYS_MOST_KEYS": Limits::new().most_keys(),
            "METADATA_BETWEEN": ProviderMetadata::BETWEEN.as_secs(),
            "METADATA_LAST": ProviderMetadata::LAST.as_secs(),
            "METADATA_LEAST": ProviderMetadata::LEAST.as_secs(),
            "METADATA_MOST": ProviderMetadata::MOST.as_secs(),
            "MOST_ANSWER_BYTES": MOST_ANSWER_BYTES,
            "MOST_ANSWER_DEPTH": MOST_DEPTH,
            "MOST_CALLBACK_BYTES": MOST_CALLBACK_BYTES,
            "MOST_CALLBACK_FIELDS": MOST_CALLBACK_FIELDS,
            "MOST_CODE": MOST_CODE,
            "MOST_STATE_CHARS": MOST_STATE_CHARS,
            "MOST_VERIFIER_CHARS": MOST_VERIFIER_CHARS,
            "OF_AN_ID_TOKEN": OF_AN_ID_TOKEN,
            "SHORTEST": Polling::SHORTEST.as_secs(),
            "SLOWER": Polling::SLOWER.as_secs(),
        }))
        .unwrap();
}
