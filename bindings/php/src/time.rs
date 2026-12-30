//! Instants, between PHP's dates and the engines'.

use ext_php_rs::exception::PhpException;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ClassEntry;
use jiff::Timestamp;

use crate::{failure, php};

#[cfg(any(
    feature = "activitypub",
    feature = "backoff",
    feature = "http",
    feature = "redact",
    feature = "schedule",
    feature = "token",
    feature = "webhook",
    feature = "webpush"
))]
/// The instant `clock` tells, a `Lunarlight\Clock\Clock` or a PSR-20
/// `ClockInterface`, by its `now()`, or this moment where it is left out, as
/// PHP's clock tells it.
///
/// # Errors
///
/// A `TypeError` where `clock` is neither, what its `now()` throws, as it
/// is, and what [`instant`] refuses of what it answers.
pub(crate) fn told(clock: Option<&Zval>) -> Result<Timestamp, PhpException> {
    // The clocks a caller hands over where it tells the time: the extension's
    // own, and PSR-20's, which a framework's clock implements. Both ask
    // `now()` for a `DateTimeImmutable`, and an extension cannot implement an
    // interface PHP code declares, so either is taken. Where one is not
    // declared, as PSR-20's without `psr/clock` or the extension's in a build
    // without `clock`, a clock of it is never handed over.
    const CLOCKS: [&str; 2] = ["Lunarlight\\Clock\\Clock", "Psr\\Clock\\ClockInterface"];

    let Some(clock) = clock.filter(|clock| !clock.is_null()) else {
        return instant(None);
    };
    let clock = clock
        .object()
        .filter(|clock| {
            CLOCKS
                .iter()
                .filter_map(|name| ClassEntry::try_find(name))
                .any(|entry| clock.instance_of(entry))
        })
        .ok_or_else(|| {
            failure::type_error(
                "a Lunarlight\\Clock\\Clock or a Psr\\Clock\\ClockInterface was expected",
            )
        })?;
    let now = clock.try_call_method("now", vec![])?;
    // What `now()` threw is still pending, and PHP throws it as it is, in
    // place of the refusal of the nothing it answered.
    instant(Some(&now))
}

/// The instant `when` names, a `DateTimeInterface`, or this moment where it
/// is left out, as PHP's clock tells it.
///
/// # Errors
///
/// A `TypeError` where `when` is no date or its instant is outside what the
/// engine reads, and an `Error` where the date does not say its instant: a
/// date that cannot be read is never read as the first second of 1970.
pub(crate) fn instant(when: Option<&Zval>) -> Result<Timestamp, PhpException> {
    let now;
    let when = if let Some(when) = when.filter(|when| !when.is_null()) {
        when
    } else {
        now = failure::new("DateTimeImmutable", vec![])?;
        &now
    };
    let date = when
        .object()
        .filter(|date| {
            ClassEntry::try_find("DateTimeInterface").is_some_and(|entry| date.instance_of(entry))
        })
        .ok_or_else(|| failure::type_error("a DateTimeInterface was expected"))?;
    let unreadable = |what: &str| failure::failed("the date cannot be read", what);
    let seconds = date
        .try_call_method("getTimestamp", vec![])?
        .long()
        .ok_or_else(|| unreadable("getTimestamp() answered no whole number"))?;
    let micros = php::text(&date.try_call_method("format", vec![&"u"])?)?;
    let micros: i32 = std::str::from_utf8(&micros)
        .ok()
        .and_then(|micros| micros.parse().ok())
        .filter(|micros| (0..1_000_000).contains(micros))
        .ok_or_else(|| unreadable("format('u') answered no microseconds"))?;
    Timestamp::new(seconds, micros.saturating_mul(1000))
        .map_err(|_| failure::type_error("the date is outside the years the engine reads"))
}

#[cfg(any(
    feature = "clock",
    feature = "http",
    feature = "ical",
    feature = "schedule",
    feature = "secret"
))]
/// The instant `at` names, which is a date: where a date is asked for,
/// `null` is refused rather than read as this moment.
///
/// # Errors
///
/// A `TypeError` where `at` is no date or its instant is outside what the
/// engines read, and what [`instant`] refuses of it.
pub(crate) fn given(at: &Zval) -> Result<Timestamp, PhpException> {
    if at.is_null() {
        return Err(failure::type_error("a DateTimeInterface was expected"));
    }
    instant(Some(at))
}

#[cfg(any(
    feature = "clock",
    feature = "http",
    feature = "ical",
    feature = "schedule",
    feature = "secret",
    feature = "webhook"
))]
/// `instant` as a `DateTimeImmutable` in UTC, as
/// `DateTimeImmutable::createFromTimestamp` makes one.
///
/// PHP reads `U.u` as the whole second and then a fraction after it, so an
/// instant before 1970 is written from the second before it: the instant's
/// own parts are both below zero there, and `-0.-250000` is no date.
///
/// # Errors
///
/// Whatever PHP throws for it.
pub(crate) fn date(instant: Timestamp) -> Result<Zval, PhpException> {
    let (mut seconds, mut micros) = (instant.as_second(), instant.subsec_microsecond());
    if micros < 0 {
        seconds = seconds.saturating_sub(1);
        micros = micros.saturating_add(1_000_000);
    }
    if micros == 0 {
        failure::call("DateTimeImmutable::createFromTimestamp", vec![&seconds])
    } else {
        let at = format!("{seconds}.{micros:06}");
        failure::call("DateTimeImmutable::createFromFormat", vec![&"U.u", &at])
    }
}

/// The clock an engine that cannot call PHP back reads: the moment PHP's
/// clock told before the call, which every clone of it tells. Each object
/// that holds one is told its own time, so one never reads another's. Until
/// it is told, it tells the first instant there is.
#[cfg(feature = "redact")]
#[derive(Clone)]
pub(crate) struct Told(std::sync::Arc<std::sync::Mutex<Timestamp>>);

#[cfg(feature = "redact")]
impl Default for Told {
    fn default() -> Self {
        Self(std::sync::Arc::new(std::sync::Mutex::new(Timestamp::MIN)))
    }
}

#[cfg(feature = "redact")]
impl Told {
    /// Tells it the time.
    pub(crate) fn set(&self, now: Timestamp) {
        // Nothing that holds the lock can panic, so a poisoned lock holds
        // what it held.
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = now;
    }
}

#[cfg(feature = "redact")]
impl lunarlight_clock::Clock for Told {
    fn now(&self) -> Timestamp {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}
