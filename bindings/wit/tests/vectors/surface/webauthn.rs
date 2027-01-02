//! `webauthn`, over the component.

use serde_json::Value;

use super::{Failure, typed, written};
use crate::caller::nightworksio::lunarlight::webauthn as wit;

refused!(wit::Failure);

/// A request's fields.
struct Asked(Value);

impl Asked {
    fn of(request: &str) -> Self {
        Self(serde_json::from_str(request).unwrap())
    }

    fn text(&self, name: &str) -> &str {
        self.0[name].as_str().unwrap()
    }

    fn texts(&self, name: &str) -> Vec<String> {
        let listed = self.0.get(name).cloned();
        listed.map_or_else(Vec::new, |listed| serde_json::from_value(listed).unwrap())
    }

    fn now(&self) -> wit::Instant {
        serde_json::from_value(self.0["now"].clone()).unwrap()
    }
}

pub fn configuration(configuration: &str) -> Result<(), Failure> {
    Ok(wit::configuration(configuration)?)
}

pub fn begin_registration(request: &str, random: &[u8]) -> Result<String, Failure> {
    let asked = Asked::of(request);
    let user: wit::User = typed(&asked.0["user"].to_string(), &[]).unwrap();
    let (configuration, excluded) = (asked.text("configuration"), asked.texts("excluded"));
    let begun = wit::begin_registration(configuration, asked.now(), &user, &excluded, random)?;
    Ok(written(&begun))
}

pub fn begin_authentication(request: &str, random: &[u8]) -> Result<String, Failure> {
    let asked = Asked::of(request);
    let (configuration, allowed) = (asked.text("configuration"), asked.texts("allowed"));
    let begun = wit::begin_authentication(configuration, asked.now(), &allowed, random)?;
    Ok(written(&begun))
}

pub fn finish_registration(request: &str) -> Result<String, Failure> {
    let asked = Asked::of(request);
    let registered = wit::finish_registration(
        asked.text("configuration"),
        asked.text("ceremony"),
        asked.text("response"),
        asked.now(),
    )?;
    Ok(written(&registered))
}

pub fn finish_authentication(request: &str) -> Result<String, Failure> {
    let asked = Asked::of(request);
    let authenticated = wit::finish_authentication(
        asked.text("configuration"),
        asked.text("ceremony"),
        asked.text("response"),
        asked.text("record"),
        asked.now(),
    )?;
    Ok(written(&authenticated))
}

pub fn record(json: &str) -> Result<String, Failure> {
    Ok(wit::record(json)?)
}

pub fn ceremony(json: &str) -> Result<String, Failure> {
    Ok(wit::ceremony(json)?)
}
