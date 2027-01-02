//! Cron expressions and quiet windows, on the wall clock of a zone, and
//! intervals.

use lunarlight_bridge::{Failure as Failed, schedule};
use serde_json::json;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::schedule::{
    Expression, Failure, Gap, Guest, GuestZone, Refusal, Stretch, Week, Zone,
};
use crate::bindings::exports::nightworksio::lunarlight::time::Instant;
use crate::crossing::{self, answered, kind, quiet};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        let field = failure.detail.get("field").cloned();
        Self {
            kind: kind(&failure, field, Refusal::Other),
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

    fn fires(&self, cron: String, after: Instant, count: u32) -> Result<Vec<Instant>, Failure> {
        let firing = json!({ "cron": cron, "after": after, "count": count });
        Ok(answered(&self.0.fires(&firing.to_string())?)?)
    }

    fn quiet(&self, window: String, at: Vec<Instant>) -> Result<Vec<Stretch>, Failure> {
        let asked = json!({ "window": window, "at": at });
        Ok(answered(&self.0.quiet(&asked.to_string())?)?)
    }

    fn weekly(&self, window: String, at: Vec<Instant>) -> Result<Week, Failure> {
        let asked = json!({ "window": window, "at": at });
        Ok(answered(&self.0.weekly(&asked.to_string())?)?)
    }

    fn instant(&self, wall: String, gap: Gap) -> Result<Option<Instant>, Failure> {
        let placed = json!({ "wall": wall, "gap": gap });
        let at = self.0.instant(&placed.to_string())?;
        Ok(at.map(crossing::answered_instant))
    }
}

impl Guest for Component {
    type Zone = Placed;

    fn cron(text: String) -> Result<Expression, Failure> {
        quiet();
        Ok(answered(&schedule::cron(&text)?)?)
    }

    fn interval(minutes: u32, after: Instant, count: u32) -> Result<Vec<Instant>, Failure> {
        quiet();
        let asked = json!({ "minutes": minutes, "after": after, "count": count });
        Ok(answered(&schedule::interval(&asked.to_string())?)?)
    }
}
