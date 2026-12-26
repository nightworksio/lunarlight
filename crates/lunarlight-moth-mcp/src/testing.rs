//! What the tests share: the types of a tool's arguments and of what it
//! gives.

use lunarlight_moth_contract::Typed;
use serde::{Deserialize, Serialize};

/// The arguments of the tests' tool.
#[derive(Debug, Deserialize)]
pub(crate) struct City {
    pub(crate) city: String,
}

impl Typed for City {
    const NAME: &str = "City";
    const SCHEMA: &str = r#"{"type":"object","properties":{"city":{"type":"string","minLength":1},"mail":{"type":"string","format":"email"}},"required":["city"]}"#;
}

/// What the tests' tool gives.
#[derive(Debug, Serialize)]
pub(crate) struct Forecast {
    pub(crate) rain: bool,
}

impl Typed for Forecast {
    const NAME: &str = "Forecast";
    const SCHEMA: &str =
        r#"{"type":"object","properties":{"rain":{"type":"boolean"}},"required":["rain"]}"#;
}
