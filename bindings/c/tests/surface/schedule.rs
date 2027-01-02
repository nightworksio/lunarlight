//! The bridge's `schedule` module, through the C ABI.

#[cfg(feature = "zones")]
use lunarlight_c::schedule::lunarlight_zone_named;
use lunarlight_c::schedule::{
    LunarlightZone, lunarlight_schedule_cron, lunarlight_schedule_fires,
    lunarlight_schedule_instant, lunarlight_schedule_interval, lunarlight_schedule_quiet,
    lunarlight_schedule_weekly, lunarlight_zone_free, lunarlight_zone_tzif,
};

use super::{Failure, Instant, Owned, called, text, text_or_none};

/// A time zone.
pub struct Zone(pub Owned<LunarlightZone>);

impl Zone {
    #[cfg(feature = "zones")]
    pub fn named(name: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the name is lent for the call.
            unsafe { lunarlight_zone_named(name.as_ptr(), name.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_zone_free)))
    }

    pub fn tzif(bytes: &[u8]) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_zone_tzif(bytes.as_ptr(), bytes.len(), out, failure) }
        })
        .map(|made| Self(Owned::new(made, lunarlight_zone_free)))
    }

    pub fn fires(&self, firing: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_schedule_fires(
                    self.0.lent(),
                    firing.as_ptr(),
                    firing.len(),
                    out,
                    failure,
                )
            }
        })
        .map(text)
    }

    pub fn quiet(&self, asked: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_schedule_quiet(self.0.lent(), asked.as_ptr(), asked.len(), out, failure)
            }
        })
        .map(text)
    }

    pub fn weekly(&self, asked: &str) -> Result<String, Failure> {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_schedule_weekly(self.0.lent(), asked.as_ptr(), asked.len(), out, failure)
            }
        })
        .map(text)
    }

    pub fn instant(&self, placed: &str) -> Result<Option<Instant>, Failure> {
        called(|out, failure| {
            // SAFETY: the text is lent for the call.
            unsafe {
                lunarlight_schedule_instant(
                    self.0.lent(),
                    placed.as_ptr(),
                    placed.len(),
                    out,
                    failure,
                )
            }
        })
        .map(|at| text_or_none(at).map(|at| serde_json::from_str(&at).unwrap()))
    }
}

pub fn cron(expression: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the expression is lent for the call.
        unsafe { lunarlight_schedule_cron(expression.as_ptr(), expression.len(), out, failure) }
    })
    .map(text)
}

pub fn interval(asked: &str) -> Result<String, Failure> {
    called(|out, failure| {
        // SAFETY: the text is lent for the call.
        unsafe { lunarlight_schedule_interval(asked.as_ptr(), asked.len(), out, failure) }
    })
    .map(text)
}
