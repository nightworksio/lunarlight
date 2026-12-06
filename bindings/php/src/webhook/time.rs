//! Instants, between PHP's dates and the engine's.

use ext_php_rs::exception::PhpException;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ClassEntry;
use jiff::Timestamp;

use crate::{failure, php};

/// The instant `when` names, a `DateTimeInterface`, or this moment where it
/// is left out, as PHP's clock tells it.
///
/// # Errors
///
/// A `TypeError` where `when` is no date, and an `Error` where its instant is
/// outside what the engine reads.
pub(super) fn instant(when: Option<&Zval>) -> Result<Timestamp, PhpException> {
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
    let seconds = date
        .try_call_method("getTimestamp", vec![])?
        .long()
        .unwrap_or_default();
    let micros = php::text(&date.try_call_method("format", vec![&"u"])?)?;
    let micros: i32 = std::str::from_utf8(&micros)
        .ok()
        .and_then(|micros| micros.parse().ok())
        .unwrap_or_default();
    Timestamp::new(seconds, micros.saturating_mul(1000))
        .map_err(|_| failure::type_error("the date is outside the years the engine reads"))
}

/// `instant` as a `DateTimeImmutable` in UTC, as the package's
/// `DateTimeImmutable::createFromTimestamp` makes one.
///
/// # Errors
///
/// Whatever PHP throws for it.
pub(super) fn date(instant: Timestamp) -> Result<Zval, PhpException> {
    let seconds = instant.as_second();
    let micros = instant.subsec_microsecond();
    if micros == 0 {
        failure::call("DateTimeImmutable::createFromTimestamp", vec![&seconds])
    } else {
        let at = format!("{seconds}.{micros:06}");
        failure::call("DateTimeImmutable::createFromFormat", vec![&"U.u", &at])
    }
}
