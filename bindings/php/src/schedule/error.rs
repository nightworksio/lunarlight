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

impl Field {
    /// The crate's field this case is.
    pub(super) const fn read(self) -> lunarlight_schedule::Field {
        match self {
            Self::Minute => lunarlight_schedule::Field::Minute,
            Self::Hour => lunarlight_schedule::Field::Hour,
            Self::Day => lunarlight_schedule::Field::Day,
            Self::Month => lunarlight_schedule::Field::Month,
            Self::Weekday => lunarlight_schedule::Field::Weekday,
        }
    }
}

/// Why a text is not a schedule or a quiet window, by the name each has in
/// every language. An object PHP makes with no constructor holds the
/// first, which PHP never makes of a final class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The text is longer than 1024 bytes, which no schedule needs.
    #[default]
    TooLong,
    /// The expression does not have five fields.
    Fields,
    /// The text starts with `@` and is none of the shortcuts.
    Shortcut,
    /// A field names a month or a day by a word: only numbers are read.
    Name,
    /// A field holds `L`, `W`, `#` or `?`, which other dialects of cron
    /// read and this one does not.
    Special,
    /// A part of a field is no number, range or step.
    Value,
    /// A number is outside its field's bounds.
    OutOfBounds,
    /// A range starts after it ends.
    Backwards,
    /// A step is zero, or larger than the field's most value, or follows a
    /// single number.
    Step,
    /// The expression names only days its months never have.
    Never,
    /// A quiet window is not two times of day joined by `-`.
    Window,
    /// A time of day has an hour past 23 or a minute past 59.
    Time,
    /// A quiet window starts and ends at the same minute.
    NoWidth,
    /// A weekly window's days are not names of days joined by `,` and `-`,
    /// or a part of one is kept on no day.
    Days,
    /// A weekly window holds every minute of the week.
    Always,
    /// An interval is of no minute, or of more than those of 365 days.
    Interval,
}

impl Reason {
    /// Every case, in the order they are declared.
    const ALL: [Self; 16] = [
        Self::TooLong,
        Self::Fields,
        Self::Shortcut,
        Self::Name,
        Self::Special,
        Self::Value,
        Self::OutOfBounds,
        Self::Backwards,
        Self::Step,
        Self::Never,
        Self::Window,
        Self::Time,
        Self::NoWidth,
        Self::Days,
        Self::Always,
        Self::Interval,
    ];

    /// The name of the case, the crate's kind.
    const fn name(self) -> &'static str {
        match self {
            Self::TooLong => "too_long",
            Self::Fields => "fields",
            Self::Shortcut => "shortcut",
            Self::Name => "name",
            Self::Special => "special",
            Self::Value => "value",
            Self::OutOfBounds => "out_of_bounds",
            Self::Backwards => "backwards",
            Self::Step => "step",
            Self::Never => "never",
            Self::Window => "window",
            Self::Time => "time",
            Self::NoWidth => "no_width",
            Self::Days => "days",
            Self::Always => "always",
            Self::Interval => "interval",
        }
    }

    /// The case of the crate's kind, or none where the crate refuses for a
    /// reason PHP has no case for yet.
    fn of(kind: &str) -> Option<Self> {
        enumeration::case_of(&Self::ALL, Self::name, &kind)
    }
}

// `Never` is the name of one of PHP's types, which `#[php_enum]` refuses as
// the name of a case.
enumeration::enumeration!(Reason, "Lunarlight\\Schedule\\Reason", [
    TooLong = "TooLong": "too_long",
    Fields = "Fields": "fields",
    Shortcut = "Shortcut": "shortcut",
    Name = "Name": "name",
    Special = "Special": "special",
    Value = "Value": "value",
    OutOfBounds = "OutOfBounds": "out_of_bounds",
    Backwards = "Backwards": "backwards",
    Step = "Step": "step",
    Never = "Never": "never",
    Window = "Window": "window",
    Time = "Time": "time",
    NoWidth = "NoWidth": "no_width",
    Days = "Days": "days",
    Always = "Always": "always",
    Interval = "Interval": "interval",
]);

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
        let made = Reason::of(refusal.kind())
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
