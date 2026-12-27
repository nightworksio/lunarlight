//! Which engines the component holds.

use std::collections::BTreeMap;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::carried::Guest;
use crate::crossing::{answered, quiet};

impl Guest for Component {
    fn versions() -> Vec<(String, String)> {
        quiet();
        let versions: BTreeMap<String, String> =
            answered(&lunarlight_bridge::versions()).unwrap_or_default();
        versions.into_iter().collect()
    }
}
