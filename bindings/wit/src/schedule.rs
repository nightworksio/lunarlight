//! Cron expressions and quiet windows, on the wall clock of a zone, and
//! intervals.

use lunarlight_bridge::{Failure as Failed, schedule};
use serde_json::json;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::schedule::{
    Expression, Failure, Gap, Guest, GuestZone, Refusal, Stretch, Week, Zone,
};
use crate::crossing::{answered, kind, quiet};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        let field = failure.detail.get("field").cloned();
        Self {
            kind: kind(&failure, None, Refusal::Other),
            field: field.and_then(|field| serde_json::from_value(field).ok()),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// A time zone.
pub struct Placed(schedule::Zone);

impl GuestZone for Placed {
    fn named(name: String) -> Result<Zone, Failure> {
        quiet();
        Ok(Zone::new(Self(schedule::Zone::named(&name)?)))
    }

    fn tzif(bytes: Vec<u8>) -> Result<Zone, Failure> {
        quiet();
        Ok(Zone::new(Self(schedule::Zone::tzif(&bytes)?)))
    }

    fn fires(&self, cron: String, after: String, count: u32) -> Result<Vec<String>, Failure> {
        let firing = json!({ "cron": cron, "after": after, "count": count });
        Ok(answered(&self.0.fires(&firing.to_string())?)?)
    }

    fn quiet(&self, window: String, at: Vec<String>) -> Result<Vec<Stretch>, Failure> {
        let asked = json!({ "window": window, "at": at });
        Ok(answered(&self.0.quiet(&asked.to_string())?)?)
    }

    fn weekly(&self, window: String, at: Vec<String>) -> Result<Week, Failure> {
        let asked = json!({ "window": window, "at": at });
        Ok(answered(&self.0.weekly(&asked.to_string())?)?)
    }

    fn instant(&self, wall: String, gap: Gap) -> Result<Option<String>, Failure> {
        let placed = json!({ "wall": wall, "gap": gap });
        Ok(self.0.instant(&placed.to_string())?)
    }
}

impl Guest for Component {
    type Zone = Placed;

    fn cron(text: String) -> Result<Expression, Failure> {
        quiet();
        Ok(answered(&schedule::cron(&text)?)?)
    }

    fn interval(minutes: u32, after: String, count: u32) -> Result<Vec<String>, Failure> {
        quiet();
        let asked = json!({ "minutes": minutes, "after": after, "count": count });
        Ok(answered(&schedule::interval(&asked.to_string())?)?)
    }
}
