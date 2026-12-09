//! The constants the twins in other languages hold themselves to, written
//! into `tables.json` for their tests to read: every bound, the boundaries
//! and the words of the dialogue, and what each kind of error says, by its
//! name.

use lunarlight_testkit::tables::Tables;
use serde_json::{Map, Value, json};

use crate::address::ATEXT;
use crate::error::tests::KINDS;
use crate::{
    BOUNDARY, Error, MIXED_BOUNDARY, MOST_ADDRESS, MOST_ATTACHMENTS, MOST_BASE64_LINE,
    MOST_ENCODED_LINE, MOST_ENCODED_WORD, MOST_FIELD_NAME, MOST_FILENAME, MOST_HEADER_LINE,
    MOST_LABEL, MOST_LINE, MOST_LOCAL, MOST_MEDIA_TYPE, MOST_MESSAGE_ID, MOST_NAME,
    MOST_QUOTED_LINE, MOST_RECIPIENTS, MOST_REPLY_LINES, QUIT, RELATED_BOUNDARY,
};

#[test]
fn the_tables_are_the_constants() {
    let kinds: Map<String, Value> = KINDS
        .iter()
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
            "MOST_REPLY_LINES": MOST_REPLY_LINES,
            "QUIT": QUIT,
            "RELATED_BOUNDARY": RELATED_BOUNDARY,
        }))
        .unwrap();
}
