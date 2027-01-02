//! `statement`, over the component.

use super::{Failure, typed, unsaid, written};
use crate::caller::nightworksio::lunarlight::statement as wit;

refused!(wit::Failure);

pub fn detect(bytes: &[u8]) -> Option<String> {
    let format = serde_json::to_value(wit::detect(bytes).unwrap()?).unwrap();
    Some(format.as_str().unwrap().to_owned())
}

pub fn read_statements(bytes: &[u8], options: &str) -> Result<String, Failure> {
    let given: serde_json::Value = serde_json::from_str(options).unwrap();
    let mut whole = given.clone();
    whole["limits"] = given.get("limits").cloned().unwrap_or_else(|| ().into());
    if whole["limits"].is_null() {
        whole["limits"] = serde_json::json!({});
    }
    let options_read: Option<wit::Options> = typed(&whole.to_string(), &[]);
    // A limit there is not is a field no record has, which serde passes over,
    // and one that is null is none left out: the world has no word for it.
    let known = |options: &wit::Options| {
        let names = serde_json::to_value(options.limits).unwrap();
        let asked = whole["limits"].as_object().unwrap();
        let said = |(name, limit): (&String, &serde_json::Value)| {
            !limit.is_null() && names.get(name).is_some()
        };
        asked.iter().all(said)
    };
    let Some(asked) = options_read.filter(known) else {
        unsaid("statement.options");
        return lunarlight_bridge::statement::read_statements(bytes, options);
    };
    Ok(written(&wit::read_statements(bytes, asked)?))
}
