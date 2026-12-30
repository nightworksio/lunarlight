//! When an expression fires and whether a quiet window holds, over the
//! bridge's `schedule` module, whose doc writes every request and answer.
//!
//! A zone is made once, from its file with `lunarlight_zone_tzif` or by its
//! name with `lunarlight_zone_named`, and asked as often as wanted.

use std::mem::MaybeUninit;

use lunarlight_bridge::schedule::{self, Zone};

use crate::abi::{
    Broken, LunarlightBuffer, LunarlightFailure, LunarlightStatus, answered, answered_or_none,
    called, handed, handle, held, place, text,
};

/// A time zone.
pub struct LunarlightZone(Zone, Broken);

handle!(LunarlightZone(Zone));

/// The zone the time zone database the library carries names by the text at
/// `name`, such as `Europe/Amsterdam`, in a build with the feature `zones`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[cfg(feature = "zones")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_zone_named(
    name: *const u8,
    name_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightZone>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `name_len` bytes at `name`.
        let name = unsafe { text(name, name_len) }?;
        Ok(handed(out, LunarlightZone::of(Zone::named(name)?)))
    })
}

/// The zone whose file in the time zone database is the bytes at `bytes`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_zone_tzif(
    bytes: *const u8,
    bytes_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightZone>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `bytes_len` bytes at `bytes`.
        let bytes = unsafe { crate::abi::bytes(bytes, bytes_len) }?;
        Ok(handed(out, LunarlightZone::of(Zone::tzif(bytes)?)))
    })
}

/// Frees `zone`. A null `zone` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_zone_free(zone: Option<Box<LunarlightZone>>) {
    drop(zone);
}

/// The expression the text at `expression` is, read: the values of each field
/// by its name, and `either_day`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_schedule_cron(
    expression: *const u8,
    expression_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `expression_len` bytes at `expression`.
        let expression = unsafe { text(expression, expression_len) }?;
        Ok(answered(out, schedule::cron(expression)?))
    })
}

/// The first instants an interval fires at after another, as a JSON list,
/// which no zone has a say in: the JSON at `asked` writes `{ "minutes",
/// "after", "count" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_schedule_interval(
    asked: *const u8,
    asked_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        // SAFETY: the caller lends `asked_len` bytes at `asked`.
        let asked = unsafe { text(asked, asked_len) }?;
        Ok(answered(out, schedule::interval(asked)?))
    })
}

/// The first instants an expression fires at after another, on the zone's wall
/// clock, as a JSON list: the JSON at `firing` writes `{ "cron", "after",
/// "count" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_schedule_fires(
    zone: Option<&LunarlightZone>,
    firing: *const u8,
    firing_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let zone = held(zone, "the zone")?;
        // SAFETY: the caller lends `firing_len` bytes at `firing`.
        let firing = unsafe { text(firing, firing_len) }?;
        Ok(answered(out, zone.0.fires(firing)?))
    })
}

/// The stretch of a window of every day that each instant is in or comes
/// before, as a JSON list: the JSON at `asked` writes `{ "window", "at" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_schedule_quiet(
    zone: Option<&LunarlightZone>,
    asked: *const u8,
    asked_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let zone = held(zone, "the zone")?;
        // SAFETY: the caller lends `asked_len` bytes at `asked`.
        let asked = unsafe { text(asked, asked_len) }?;
        Ok(answered(out, zone.0.quiet(asked)?))
    })
}

/// The same of a window of chosen days of the week: `{ "written",
/// "stretches" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_schedule_weekly(
    zone: Option<&LunarlightZone>,
    asked: *const u8,
    asked_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let zone = held(zone, "the zone")?;
        // SAFETY: the caller lends `asked_len` bytes at `asked`.
        let asked = unsafe { text(asked, asked_len) }?;
        Ok(answered(out, zone.0.weekly(asked)?))
    })
}

/// The instant a time on the zone's wall clock stands for, which the JSON at
/// `placed` writes, `{ "wall", "gap" }`, or the buffer that holds nothing
/// past the last instant there is.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_schedule_instant(
    zone: Option<&LunarlightZone>,
    placed: *const u8,
    placed_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let out = place(out)?;
        let zone = held(zone, "the zone")?;
        // SAFETY: the caller lends `placed_len` bytes at `placed`.
        let placed = unsafe { text(placed, placed_len) }?;
        Ok(answered_or_none(out, zone.0.instant(placed)?))
    })
}
