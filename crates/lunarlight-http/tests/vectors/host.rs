//! The `host/` cases: a text read as a host name, as the head of
//! `vectors.rs` describes them.

use lunarlight_http::{HostName, host};
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The answer to a vector of `case` below `host/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    let text = input.name.as_deref().expect("the vector names a host name");
    if case.starts_with("host/special/") {
        return json!({ "ok": {
            "special_use": host::special_use(text),
            "customary": host::customary(text),
        } });
    }
    let read = HostName::new(text);
    if case.starts_with("host/read/") {
        match read {
            Ok(name) => json!({ "ok": {
                "folded": name.folded(),
                "rooted": name.is_rooted(),
                "labels": name.labels().collect::<Vec<_>>(),
            } }),
            Err(refused) => json!({ "error": refused.kind() }),
        }
    } else if case.starts_with("host/refused/") {
        let refused = read.expect_err("the vector names a text that is refused");
        json!({ "ok": { "kind": refused.kind(), "at": refused.at() } })
    } else if case.starts_with("host/same/") {
        let other = input.other.as_deref().expect("the vector names another");
        let other = HostName::new(other).expect("the other is a host name");
        json!({ "ok": read.expect("the name is a host name") == other })
    } else {
        panic!("{case} is no kind of case this runner knows");
    }
}
