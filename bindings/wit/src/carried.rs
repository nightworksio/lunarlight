//! Which engines the component holds.

use std::collections::BTreeMap;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::carried::{Failure, Guest, Refusal};
use crate::crossing::{answered, quiet};

refused!(Failure, Refusal);

impl Guest for Component {
    fn versions() -> Result<Vec<(String, String)>, Failure> {
        quiet();
        let versions: BTreeMap<String, String> = answered(&lunarlight_bridge::versions())?;
        Ok(versions.into_iter().collect())
    }
}
