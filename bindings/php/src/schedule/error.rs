//! `Lunarlight\Schedule\ScheduleError`, its `Reason` and the `Field` it is
//! about.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_schedule::Error;

use crate::entries::runtime_exception;
#[cfg(feature = "problem")]
use crate::problem::{Code, Explain, PhpInterfaceExplain, Problem, explained};
use crate::thrown::{Made, thrown_by_factories};
use crate::{enumeration, failure};

/// A field of a cron expression, by where it stands, under the name it
/// has in every language.
#[php_enum]
#[php(name = "Lunarlight\\Schedule\\Field")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// The first field: the minute, 0 to 59.
    #[php(value = "minute")]
    Minute,
    /// The second field: the hour, 0 to 23.
    #[php(value = "hour")]
    Hour,
    /// The third field: the day of the month, 1 to 31.
    #[php(value = "day")]
    Day,
    /// The fourth field: the month, 1 to 12.
    #[php(value = "month")]
    Month,
    /// The fifth field: the day of the week, 0 to 7, Sunday both first and
    /// last.
    #[php(value = "weekday")]
    Weekday,
}

crate::mirrored::mirrored!(
    Field,
    lunarlight_schedule::Field,
    read,
    [Minute, Hour, Day, Month, Weekday]
);

// `Never` is the name of one of PHP's types, which `#[php_enum]` refuses as
// the name of a case.
enumeration::enumeration!(
    /// Why a text is not a schedule or a quiet window, by the name each has in
    /// every language. An object PHP makes with no constructor holds the
    /// first, which PHP never makes of a final class of an extension.
    Reason = "Lunarlight\\Schedule\\Reason", default TooLong, [
        /// The text is longer than 1024 bytes, which no schedule needs.
        TooLong = "TooLong": "too_long",
        /// The expression does not have five fields.
        Fields = "Fields": "fields",
        /// The text starts with `@` and is none of the shortcuts.
        Shortcut = "Shortcut": "shortcut",
        /// A field names a month or a day by a word: only numbers are read.
        Name = "Name": "name",
        /// A field holds `L`, `W`, `#` or `?`, which other dialects of cron
        /// read and this one does not.
        Special = "Special": "special",
        /// A part of a field is no number, range or step.
        Value = "Value": "value",
        /// A number is outside its field's bounds.
        OutOfBounds = "OutOfBounds": "out_of_bounds",
        /// A range starts after it ends.
        Backwards = "Backwards": "backwards",
        /// A step is zero, or larger than the field's most value, or follows a
        /// single number.
        Step = "Step": "step",
        /// The expression names only days its months never have.
        Never = "Never": "never",
        /// A quiet window is not two times of day joined by `-`.
        Window = "Window": "window",
        /// A time of day has an hour past 23 or a minute past 59.
        Time = "Time": "time",
        /// A quiet window starts and ends at the same minute.
        NoWidth = "NoWidth": "no_width",
        /// A weekly window's days are not names of days joined by `,` and `-`,
        /// or a part of one is kept on no day.
        Days = "Days": "days",
        /// A weekly window holds every minute of the week.
        Always = "Always": "always",
        /// An interval is of no minute, or of more than those of 365 days.
        Interval = "Interval": "interval",
    ]
);

/// Why a text is not a schedule or a quiet window: the reason and the
/// field it is about. It holds nothing of the text, so it may be printed.
#[php_class]
#[cfg_attr(
    feature = "problem",
    php(implements(crate::problem::PhpInterfaceRefusal))
)]
#[php(name = "Lunarlight\\Schedule\\ScheduleError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = thrown_by_factories)]
pub struct ScheduleError {
    reason: Reason,
    field: Option<Field>,
    refusal: Error,
}

/// A refusal of a text too long, which PHP never makes of a final class of
/// an extension with no constructor.
impl Default for ScheduleError {
    fn default() -> Self {
        Self {
            reason: Reason::default(),
            field: None,
            refusal: Error::TooLong {
                limit: lunarlight_schedule::MOST_BYTES,
            },
        }
    }
}

#[php_impl]
impl ScheduleError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// The field of the expression it is about, where it is about one.
    #[php(getter)]
    pub fn get_field(&self) -> Option<Field> {
        self.field
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.refusal.kind()
    }
}

impl ScheduleError {
    /// The crate's refusal, to be thrown. One of a kind or about a field PHP
    /// has no case for yet is an `Error` that names it, which no build of the
    /// extension's own crate makes.
    pub(crate) fn thrown(refusal: Error) -> PhpException {
        let unknown = refusal.kind();
        let field = refusal
            .field()
            .map(|field| Field::try_from(field.name()).ok());
        let made = Reason::try_from(unknown)
            .ok()
            .zip(field.map_or(Some(None), |field| field.map(Some)))
            .map(|(reason, field)| {
                let fields = Self {
                    reason,
                    field,
                    refusal,
                };
                Made::of(fields, &refusal)
            });
        made.map(Made::thrown)
            .ok_or(unknown)
            .unwrap_or_else(failure::uncased)
    }
}

/// A refusal turns into the problem its reader sees, under the code the
/// caller gives it, as the crate explains it, with its message as the
/// detail.
#[cfg(feature = "problem")]
#[php_impl_interface]
impl Explain for ScheduleError {
    fn explain(&self, code: &Code) -> Result<Problem, PhpException> {
        Ok(explained(&self.refusal, code))
    }
}
