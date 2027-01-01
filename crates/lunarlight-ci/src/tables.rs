//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: the variables each CI hands
//! a job its ID token in, the bounds a token and an answer are read
//! within, every CI by its name and its title, every kind of error by its
//! name, with what a `uses:` refusal says, and the most bytes of a step's
//! summary.

use lunarlight_testkit::tables::Tables;
use serde_json::json;

use crate::command::OutputError;
use crate::id_token::{IdTokenKind, MOST_ID_TOKEN_ANSWER_BYTES};
use crate::workflow::{UsesError, UsesKind};
use crate::{
    AZURE_ACCESS_TOKEN, AZURE_API_VERSION, AZURE_REQUEST_URL, AZURE_SERVICE_CONNECTION,
    BITBUCKET_TOKEN, CIRCLECI_TOKENS, Ci, GITHUB_REQUEST_TOKEN, GITHUB_REQUEST_URL,
    MOST_ID_TOKEN_BYTES, MOST_STEP_SUMMARY_BYTES,
};

/// Every kind of a refused ID token, in the order the enum declares them.
const ID_TOKEN_KINDS: [IdTokenKind; 13] = [
    IdTokenKind::NoCi,
    IdTokenKind::Unsupported,
    IdTokenKind::Unnamed,
    IdTokenKind::NotSet,
    IdTokenKind::NotGranted,
    IdTokenKind::BadToken,
    IdTokenKind::Address,
    IdTokenKind::Refused,
    IdTokenKind::TooLong,
    IdTokenKind::Unanswered,
    IdTokenKind::Unreadable,
    IdTokenKind::Audience,
    IdTokenKind::Unreachable,
];

/// Every kind of an output not written, in the order the enum declares
/// them.
const OUTPUT_KINDS: [OutputError; 3] = [
    OutputError::Name,
    OutputError::Delimiter,
    OutputError::DelimiterInValue,
];

/// Every kind of a refused `uses:`, in the order the enum declares them.
const USES_KINDS: [UsesKind; 4] = [
    UsesKind::Empty,
    UsesKind::Expression,
    UsesKind::NoReference,
    UsesKind::Malformed,
];

#[test]
fn the_tables_are_the_constants() {
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "AZURE_ACCESS_TOKEN": AZURE_ACCESS_TOKEN,
            "AZURE_API_VERSION": AZURE_API_VERSION,
            "AZURE_REQUEST_URL": AZURE_REQUEST_URL,
            "AZURE_SERVICE_CONNECTION": AZURE_SERVICE_CONNECTION,
            "BITBUCKET_TOKEN": BITBUCKET_TOKEN,
            "CIRCLECI_TOKENS": CIRCLECI_TOKENS,
            "CIS": Ci::ALL.map(|ci| json!([ci.name(), ci.title()])),
            "GITHUB_REQUEST_TOKEN": GITHUB_REQUEST_TOKEN,
            "GITHUB_REQUEST_URL": GITHUB_REQUEST_URL,
            "ID_TOKEN_KINDS": ID_TOKEN_KINDS.map(IdTokenKind::name),
            "MOST_ID_TOKEN_ANSWER_BYTES": MOST_ID_TOKEN_ANSWER_BYTES,
            "MOST_ID_TOKEN_BYTES": MOST_ID_TOKEN_BYTES,
            "MOST_STEP_SUMMARY_BYTES": MOST_STEP_SUMMARY_BYTES,
            "OUTPUT_KINDS": OUTPUT_KINDS.map(OutputError::kind),
            "USES_KINDS": USES_KINDS.map(|kind| json!([kind.name(), UsesError::of(kind).to_string()])),
        }))
        .unwrap();
}
