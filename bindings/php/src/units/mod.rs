//! `Lunarlight\Units\…`: sizes in bytes, read and written in decimal and
//! in binary units, each by its own symbol, and lengths of time and rates
//! in words, over the crate.
//!
//! A text is read as UTF-8, each piece that is none read as U+FFFD, which
//! no number or unit holds, so such a text is refused as the crate refuses
//! it. A refusal holds the kind of fault and the unit a slip of one meant,
//! nothing of the text.

mod error;
mod size;
mod time;

use ext_php_rs::builders::{FunctionBuilder, ModuleBuilder};
use ext_php_rs::exception::PhpResult;
use ext_php_rs::flags::DataType;
use ext_php_rs::types::Zval;
use ext_php_rs::zend::ExecuteData;

pub(crate) use error::{Reason, TimeError, TimeReason, UnitsError};
pub(crate) use size::{Bare, Places, Size, System, Unit, Written};
pub(crate) use time::{Duration, Rate, TimeUnit};

use crate::{cases, failure};

/// The classes of the component.
pub(crate) fn register(module: ModuleBuilder) -> ModuleBuilder {
    module
        .enumeration::<Bare>()
        .class::<UnitsError>()
        .class::<TimeError>()
        .class::<Size>()
        .class::<Places>()
        .class::<Written>()
        .class::<Duration>()
        .class::<Rate>()
}

/// The enums whose cases have methods, which `#[php_impl]` cannot give a
/// case: `Reason` and `TimeReason` say what they mean, `System` its step
/// and its units, and `Unit` and `TimeUnit` how long one is.
///
/// # Errors
///
/// Where PHP refuses an enum, which it does only for a name in use.
pub(crate) fn startup() -> ext_php_rs::error::Result<()> {
    let says = FunctionBuilder::new("says", says).returns(DataType::String, false, false);
    let time_says = FunctionBuilder::new("says", time_says).returns(DataType::String, false, false);
    let step = FunctionBuilder::new("step", step).returns(DataType::Long, false, false);
    let units = FunctionBuilder::new("units", units).returns(DataType::Array, false, false);
    let bytes = FunctionBuilder::new("bytes", bytes).returns(DataType::Long, false, false);
    let milliseconds =
        FunctionBuilder::new("milliseconds", milliseconds).returns(DataType::Long, false, false);
    cases::register::<Reason>(vec![says])
        .and_then(|()| cases::register::<TimeReason>(vec![time_says]))
        .and_then(|()| cases::register::<System>(vec![step, units]))
        .and_then(|()| cases::register::<Unit>(vec![bytes]))
        .and_then(|()| cases::register::<TimeUnit>(vec![milliseconds]))
}

/// `count` as PHP's integer, which holds every count the crate answers: a
/// size is at most `Size::MOST_BYTES`, and a length of time at most
/// `Duration::MOST_MILLISECONDS`.
///
/// # Errors
///
/// An `Error` past it, which the crate answers none of.
fn whole(count: impl TryInto<i64>) -> PhpResult<i64> {
    // Made before it is known to be needed, as no count is past it, and a
    // closure for it would be code no call runs.
    let past = failure::failed(
        "a count PHP's integer holds",
        "the crate answered one past it",
    );
    count.try_into().or(Err(past))
}

/// `Reason::says()`: what the reason means, in the crate's words.
extern "C" fn says(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let said = cases::this::<Reason>(call).map(|reason| reason.read().to_string());
        cases::answer(answered, said);
    });
}

/// `TimeReason::says()`: what the reason means, in the crate's words.
extern "C" fn time_says(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let said = cases::this::<TimeReason>(call).map(|reason| reason.read().to_string());
        cases::answer(answered, said);
    });
}

/// `System::step()`: how many of a unit the next one is, 1000 or 1024.
extern "C" fn step(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let step = cases::this::<System>(call).and_then(|system| whole(system.read().step()));
        cases::answer(answered, step);
    });
}

/// `System::units()`: its units, bytes first.
extern "C" fn units(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let units = cases::this::<System>(call).map(|system| system.read().units().map(Unit::of));
        cases::answer(answered, units.map(Vec::from));
    });
}

/// `Unit::bytes()`: how many bytes one of it is.
extern "C" fn bytes(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let bytes = cases::this::<Unit>(call).and_then(|unit| whole(unit.read().bytes()));
        cases::answer(answered, bytes);
    });
}

/// `TimeUnit::milliseconds()`: how many milliseconds one of it is.
extern "C" fn milliseconds(call: &mut ExecuteData, answered: &mut Zval) {
    crate::fault::caught(|| {
        if call.parser().parse().is_err() {
            return;
        }
        let milliseconds =
            cases::this::<TimeUnit>(call).and_then(|unit| whole(unit.read().milliseconds()));
        cases::answer(answered, milliseconds);
    });
}
