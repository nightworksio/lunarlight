//! `Lunarlight\Schedule\…`: when a cron expression fires and whether a
//! quiet window holds, on every day or on chosen days of the week, read on
//! the wall clock of a time zone, the nights the clocks change included,
//! over the crate.
//!
//! A zone is its name in the IANA time zone database, read from the one the
//! extension carries, so every machine reads the same rules whatever its
//! system holds. The two nights a year a wall clock is not a line are
//! answered one way: a time the clocks skip happens at the instant they
//! jump, and a time they repeat the first time it is reached. An instant is
//! a `DateTimeInterface` handed over and a `DateTimeImmutable` in UTC
//! answered, and now is told by a clock, the extension's or PSR-20's.
//!
//! The crate makes an expression, a window, a part and a walk over a
//! schedule only by reading or asking for one, so their objects have no
//! value PHP could make before it refuses `new`, as it makes one of `Days`
//! and of `ScheduleError`: each such class has a private constructor of
//! its own, which refuses itself where reflection reaches it (`unmade`).

mod cron;
mod error;
mod fires;
mod interval;
mod quiet;
mod weekly;

use ext_php_rs::builders::ModuleBuilder;
use ext_php_rs::exception::PhpException;
use ext_php_rs::prelude::*;
use jiff::tz::TimeZone;

pub(crate) use cron::{Cron, Wall};
pub(crate) use error::{Field, Reason, ScheduleError};
pub(crate) use fires::{Fires, Schedule};
pub(crate) use interval::Interval;
pub(crate) use quiet::{Quiet, Stretch};
pub(crate) use weekly::{Days, Part, Weekly};

use crate::{failure, thrown};

/// What a wall-clock time the clocks skip stands for, as the crate's `Gap`
/// names it.
#[php_enum]
#[php(name = "Lunarlight\\Schedule\\Gap")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// The instant the clocks jump over it, once however many skipped times
    /// are asked for: every schedule and window reads its times so.
    #[php(value = "jump")]
    Jump,
    /// The time read with the offset from before the gap, so it moves on by
    /// the gap's length, as RFC 5545 places a calendar's times.
    #[php(value = "shift")]
    Shift,
}

impl Gap {
    /// The crate's gap this case is.
    const fn read(self) -> lunarlight_schedule::Gap {
        match self {
            Self::Jump => lunarlight_schedule::Gap::Jump,
            Self::Shift => lunarlight_schedule::Gap::Shift,
        }
    }
}

/// The zone the time zone database names `name`.
///
/// # Errors
///
/// A `ValueError` where it names none. It quotes no name, as it quotes
/// nothing PHP handed over.
fn zoned(name: &str) -> Result<TimeZone, PhpException> {
    let none = failure::value_error("the time zone database names no such zone");
    TimeZone::get(name).or(Err(none))
}

/// What the private constructor of a class the crate makes only by reading
/// answers, where reflection reaches it: the refusal PHP's `new` meets in
/// every class only the extension makes.
///
/// # Errors
///
/// Always.
fn unmade<T>() -> Result<T, PhpException> {
    Err(thrown::unmade_object())
}

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Field>()
        .enumeration::<Gap>()
        .class::<ScheduleError>()
        .class::<Wall>()
        .class::<Cron>()
        .class::<Schedule>()
        .class::<Interval>()
        .class::<Fires>()
        .class::<Stretch>()
        .class::<Quiet>()
        .class::<Days>()
        .class::<Part>()
        .class::<Weekly>()
}
