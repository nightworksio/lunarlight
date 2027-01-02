//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: every bound, the boundaries
//! and the words of the dialogue, what a step of it names next, and what
//! each kind of error says, by its name; and under `VENDORS` the same of
//! `vendors`, with the rule `aws` keeps the name of a refusal of Amazon
//! SES's by, which the twins follow as `vendors` does.
//!
//! The file holds `vendors`'s constants, so it is checked where that
//! feature is on, as every test is run in CI.

#![cfg(feature = "vendors")]

use lunarlight_ident::email::ATEXT;
use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value, json};

use crate::error::tests::KINDS;
use crate::{
    BOUNDARY, Error, MIXED_BOUNDARY, MOST_ADDRESS, MOST_ATTACHMENTS, MOST_BASE64_LINE, MOST_DOMAIN,
    MOST_ENCODED_LINE, MOST_ENCODED_WORD, MOST_FIELD_NAME, MOST_FILENAME, MOST_HEADER_LINE,
    MOST_LABEL, MOST_LINE, MOST_LOCAL, MOST_MEDIA_TYPE, MOST_MESSAGE_ID, MOST_NAME,
    MOST_QUOTED_LINE, MOST_RECIPIENTS, MOST_REPLY, MOST_REPLY_LINE, MOST_REPLY_LINES, QUIT,
    RELATED_BOUNDARY, Step,
};

/// The constants of `vendors`, with what each of its kinds of error says.
fn vendors() -> Value {
    use crate::vendors::error::tests::KINDS;
    use crate::vendors::{
        Error, FORM_BOUNDARY, MOST_ANSWER_BYTES, MOST_CODE, MOST_GMAIL_BYTES, MOST_GRAPH_BYTES,
        MOST_ID, MOST_MAILGUN_BYTES, MOST_MAILGUN_OPTIONS, MOST_MAILGUN_TAG, MOST_MAILGUN_TAGS,
        MOST_NAMED_TAG, MOST_POSTMARK_BYTES, MOST_POSTMARK_KEY, MOST_POSTMARK_METADATA,
        MOST_POSTMARK_RECIPIENTS, MOST_POSTMARK_TAG, MOST_POSTMARK_TAGS, MOST_POSTMARK_VALUE,
        MOST_RESEND_BYTES, MOST_RESEND_TO, MOST_SES_BYTES, MOST_SES_RECIPIENTS, Provider,
    };
    use lunarlight_aws::protocol::{
        MOST_ERROR_BYTES, MOST_ERROR_DEPTH, MOST_ERROR_NAME, THROTTLED,
    };
    let kinds: Map<String, Value> = KINDS
        .iter()
        .map(|&(kind, _)| {
            let error = Error::new(kind, Provider::Postmark);
            (error.kind().to_owned(), json!(kind.to_string()))
        })
        .collect();
    json!({
        "AWS_MOST_ERROR_BYTES": MOST_ERROR_BYTES,
        "AWS_MOST_ERROR_DEPTH": MOST_ERROR_DEPTH,
        "AWS_MOST_ERROR_NAME": MOST_ERROR_NAME,
        "AWS_THROTTLED": THROTTLED,
        "FORM_BOUNDARY": FORM_BOUNDARY,
        "KINDS": kinds,
        "MOST_ANSWER_BYTES": MOST_ANSWER_BYTES,
        "MOST_CODE": MOST_CODE,
        "MOST_GMAIL_BYTES": MOST_GMAIL_BYTES,
        "MOST_GRAPH_BYTES": MOST_GRAPH_BYTES,
        "MOST_ID": MOST_ID,
        "MOST_MAILGUN_BYTES": MOST_MAILGUN_BYTES,
        "MOST_MAILGUN_OPTIONS": MOST_MAILGUN_OPTIONS,
        "MOST_MAILGUN_TAG": MOST_MAILGUN_TAG,
        "MOST_MAILGUN_TAGS": MOST_MAILGUN_TAGS,
        "MOST_NAMED_TAG": MOST_NAMED_TAG,
        "MOST_POSTMARK_BYTES": MOST_POSTMARK_BYTES,
        "MOST_POSTMARK_KEY": MOST_POSTMARK_KEY,
        "MOST_POSTMARK_METADATA": MOST_POSTMARK_METADATA,
        "MOST_POSTMARK_RECIPIENTS": MOST_POSTMARK_RECIPIENTS,
        "MOST_POSTMARK_TAG": MOST_POSTMARK_TAG,
        "MOST_POSTMARK_TAGS": MOST_POSTMARK_TAGS,
        "MOST_POSTMARK_VALUE": MOST_POSTMARK_VALUE,
        "MOST_RESEND_BYTES": MOST_RESEND_BYTES,
        "MOST_RESEND_TO": MOST_RESEND_TO,
        "MOST_SES_BYTES": MOST_SES_BYTES,
        "MOST_SES_RECIPIENTS": MOST_SES_RECIPIENTS,
    })
}

#[test]
fn the_tables_are_the_constants() {
    // A connection's failure is `deliver`'s alone, which only this crate
    // carries, so the twins have no sentence for it.
    let kinds: Map<String, Value> = KINDS
        .iter()
        .filter(|&&(kind, _)| kind != crate::Kind::Unanswered)
        .map(|&(kind, _)| (Error::new(kind).kind().to_owned(), json!(kind.to_string())))
        .collect();
    Tables::new(env!("CARGO_MANIFEST_DIR"))
        .check(&json!({
            "ATEXT": ATEXT,
            "BOUNDARY": BOUNDARY,
            "KINDS": kinds,
            "MIXED_BOUNDARY": MIXED_BOUNDARY,
            "MOST_ADDRESS": MOST_ADDRESS,
            "MOST_ATTACHMENTS": MOST_ATTACHMENTS,
            "MOST_BASE64_LINE": MOST_BASE64_LINE,
            "MOST_DOMAIN": MOST_DOMAIN,
            "MOST_ENCODED_LINE": MOST_ENCODED_LINE,
            "MOST_ENCODED_WORD": MOST_ENCODED_WORD,
            "MOST_FIELD_NAME": MOST_FIELD_NAME,
            "MOST_FILENAME": MOST_FILENAME,
            "MOST_HEADER_LINE": MOST_HEADER_LINE,
            "MOST_LABEL": MOST_LABEL,
            "MOST_LINE": MOST_LINE,
            "MOST_LOCAL": MOST_LOCAL,
            "MOST_MEDIA_TYPE": MOST_MEDIA_TYPE,
            "MOST_MESSAGE_ID": MOST_MESSAGE_ID,
            "MOST_NAME": MOST_NAME,
            "MOST_QUOTED_LINE": MOST_QUOTED_LINE,
            "MOST_RECIPIENTS": MOST_RECIPIENTS,
            "MOST_REPLY": MOST_REPLY,
            "MOST_REPLY_LINE": MOST_REPLY_LINE,
            "MOST_REPLY_LINES": MOST_REPLY_LINES,
            "NEXTS": Step::NEXTS,
            "QUIT": QUIT,
            "RELATED_BOUNDARY": RELATED_BOUNDARY,
            "VENDORS": vendors(),
        }))
        .unwrap();
}
