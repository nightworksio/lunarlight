//! The `coding/` cases: a content coding chosen, and what an answer says of
//! the choice, as the head of `vectors.rs` describes them.

use lunarlight_http::coding::{choose, vary, weakened};
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// The answer to a vector below `coding/`.
pub(crate) fn answer(case: &str, input: &Input) -> Json {
    let field = input.field.as_deref();
    match case.split('/').nth(1) {
        Some("choose") => {
            let offered = input.offered.as_ref().expect("the vector offers codings");
            let offered: Vec<&str> = offered.iter().map(String::as_str).collect();
            json!({ "ok": choose(field, &offered) })
        }
        Some("vary") => {
            let name = input.name.as_deref().expect("the vector names a header");
            json!({ "ok": vary(field, name) })
        }
        Some("weakened") => {
            let text = input.text.as_deref().expect("the vector names a text");
            json!({ "ok": weakened(text) })
        }
        _ => panic!("{case} is no kind of case this runner knows"),
    }
}
