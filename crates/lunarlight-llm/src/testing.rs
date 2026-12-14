//! What the tests of several modules share.

use serde_json::json;

use crate::Schema;

/// A schema of one field, `priority`, which is `high` or `low`.
pub(crate) fn schema() -> Schema {
    Schema::new(json!({
        "type": "object",
        "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
        "required": ["priority"],
        "additionalProperties": false
    }))
    .unwrap()
}
