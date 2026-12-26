//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the bounds an answer and
//! the code of a refusal are read within, the bounds the parameters a
//! browser comes back with are read within, the bytes a verifier is drawn
//! from and the most characters a verifier and a state hold, how long a
//! token is held, how long a device waits between two requests for its
//! token, and how long a provider's keys are kept, with the bounds they
//! are read within. Every length of time is in whole seconds, as the twins
//! count it.

use lunarlight_crypto::Limits;
use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::answer::{MOST_CODE, MOST_DEPTH};
use crate::token::MOST_ANSWER_BYTES;
use crate::{
    DRAWN_BYTES, Device, Held, MOST_CALLBACK_BYTES, MOST_CALLBACK_FIELDS, MOST_STATE_CHARS,
    MOST_VERIFIER_CHARS, Polling, ProviderKeys,
};

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "DRAWN_BYTES": DRAWN_BYTES,
            "HELD_LONGEST": Held::LONGEST.as_secs(),
            "HELD_MARGIN": Held::MARGIN.as_secs(),
            "INTERVAL": Device::INTERVAL.as_secs(),
            "KEYS_BETWEEN": ProviderKeys::BETWEEN.as_secs(),
            "KEYS_LAST": ProviderKeys::LAST.as_secs(),
            "KEYS_LEAST": ProviderKeys::LEAST.as_secs(),
            "KEYS_MOST": ProviderKeys::MOST.as_secs(),
            "KEYS_MOST_BYTES": Limits::new().most_bytes(),
            "KEYS_MOST_KEYS": Limits::new().most_keys(),
            "MOST_ANSWER_BYTES": MOST_ANSWER_BYTES,
            "MOST_ANSWER_DEPTH": MOST_DEPTH,
            "MOST_CALLBACK_BYTES": MOST_CALLBACK_BYTES,
            "MOST_CALLBACK_FIELDS": MOST_CALLBACK_FIELDS,
            "MOST_CODE": MOST_CODE,
            "MOST_STATE_CHARS": MOST_STATE_CHARS,
            "MOST_VERIFIER_CHARS": MOST_VERIFIER_CHARS,
            "SHORTEST": Polling::SHORTEST.as_secs(),
            "SLOWER": Polling::SLOWER.as_secs(),
        }))
        .unwrap();
}
