//! `schedule`, over the component.

use serde::Deserialize;
use serde_json::{Value, json};

use super::{Failure, failed, written};
use crate::caller::nightworksio::lunarlight::schedule as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        let detail = json!({ "field": failure.field });
        failed(&failure.kind, failure.message, |_| detail)
    }
}

/// The text `asked` holds as `name`.
fn text<'a>(asked: &'a Value, name: &str) -> &'a str {
    asked[name].as_str().unwrap()
}

/// The window `asked` holds, and the instants it is asked about.
fn windowed(asked: &str) -> (String, Vec<String>) {
    let asked: Value = serde_json::from_str(asked).unwrap();
    let at = serde_json::from_value(asked["at"].clone()).unwrap();
    (text(&asked, "window").to_owned(), at)
}

pub struct Zone(wit::Zone);

/// What an interval is asked, as the runner writes it.
#[derive(Deserialize)]
struct Every {
    minutes: u32,
    after: String,
    count: u32,
}

impl Zone {
    pub fn named(name: &str) -> Result<Self, Failure> {
        Ok(Self(wit::Zone::named(name)?))
    }

    pub fn fires(&self, firing: &str) -> Result<String, Failure> {
        let asked: Value = serde_json::from_str(firing).unwrap();
        let count = u32::try_from(asked["count"].as_u64().unwrap()).unwrap();
        let fires = self
            .0
            .fires(text(&asked, "cron"), text(&asked, "after"), count)?;
        Ok(written(&fires))
    }

    pub fn quiet(&self, asked: &str) -> Result<String, Failure> {
        let (window, at) = windowed(asked);
        Ok(written(&self.0.quiet(&window, &at)?))
    }

    pub fn weekly(&self, asked: &str) -> Result<String, Failure> {
        let (window, at) = windowed(asked);
        Ok(written(&self.0.weekly(&window, &at)?))
    }

    pub fn instant(&self, placed: &str) -> Result<Option<String>, Failure> {
        let asked: Value = serde_json::from_str(placed).unwrap();
        let gap = serde_json::from_value(asked["gap"].clone()).unwrap();
        Ok(self.0.instant(text(&asked, "wall"), gap)?)
    }
}

pub fn cron(expression: &str) -> Result<String, Failure> {
    Ok(written(&wit::cron(expression)?))
}

pub fn interval(asked: &str) -> Result<String, Failure> {
    let asked: Every = serde_json::from_str(asked).unwrap();
    let fires = wit::interval(asked.minutes, &asked.after, asked.count)?;
    Ok(written(&fires))
}
