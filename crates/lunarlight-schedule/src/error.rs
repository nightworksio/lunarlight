//! Why a text is not a schedule or a quiet window.

use lunarlight_said::Message;

use crate::Interval;
use crate::messages;

/// A field of a cron expression, by where it stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Field {
    /// The first field: the minute, 0 to 59.
    Minute,
    /// The second field: the hour, 0 to 23.
    Hour,
    /// The third field: the day of the month, 1 to 31.
    Day,
    /// The fourth field: the month, 1 to 12.
    Month,
    /// The fifth field: the day of the week, 0 to 7, Sunday both first and
    /// last.
    Weekday,
}

impl Field {
    /// Every field, in the order an expression writes them.
    pub const ALL: [Self; 5] = [
        Self::Minute,
        Self::Hour,
        Self::Day,
        Self::Month,
        Self::Weekday,
    ];

    /// The field's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Minute => "minute",
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Month => "month",
            Self::Weekday => "weekday",
        }
    }

    /// The least and the most value the field takes, both included.
    #[must_use]
    pub const fn bounds(self) -> (u8, u8) {
        match self {
            Self::Minute => (0, 59),
            Self::Hour => (0, 23),
            Self::Day => (1, 31),
            Self::Month => (1, 12),
            Self::Weekday => (0, 7),
        }
    }

    /// The largest step the field takes: how many minutes an hour has and
    /// hours a day, and the most value of any other field.
    ///
    /// A step that long names the first value of `*` or of a range alone, as
    /// every cron reads it: `*/60` is once an hour and `*/24` once a day,
    /// which is what their writer meant too. A longer one, such as `*/90` in
    /// the minutes, fires once an hour as well and is meant to say something
    /// else, so it is refused.
    #[must_use]
    pub const fn most_step(self) -> u8 {
        match self {
            Self::Minute => 60,
            Self::Hour => 24,
            Self::Day | Self::Month | Self::Weekday => self.bounds().1,
        }
    }
}

/// Why a text is not a schedule or a quiet window.
///
/// Each holds numbers and the field it is about, and nothing of the text, so
/// any of them may be printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Error {
    /// The text is longer than `limit` bytes, which no schedule needs.
    TooLong {
        /// The most bytes a text may have.
        limit: usize,
    },
    /// The expression has `found` fields where it needs five.
    Fields {
        /// How many fields it has.
        found: usize,
    },
    /// The text starts with `@` and is not one of the shortcuts:
    /// `@hourly`, `@daily`, `@midnight`, `@weekly`, `@monthly`, `@yearly`
    /// and `@annually`. `@reboot` is among those refused, because it names
    /// no time.
    Shortcut,
    /// A field names a month or a day by a word, such as `JAN` or `MON`.
    /// Only numbers are read, so that one schedule has one spelling and no
    /// language's names are assumed.
    Name {
        /// The field the word is in.
        field: Field,
    },
    /// A field holds `L`, `W`, `#` or `?`, which other dialects of cron read
    /// (the last day, the nearest weekday, the nth weekday, no value) and
    /// this one does not: one reader that took them and another that did not
    /// would fire the same text on different days.
    Special {
        /// The field it is in.
        field: Field,
    },
    /// A part of a field is not a number, a range, `*` or one of those with
    /// a step: empty, signed, or holding something else.
    Value {
        /// The field it is in.
        field: Field,
    },
    /// A number is outside its field's bounds.
    OutOfBounds {
        /// The field it is in.
        field: Field,
    },
    /// A range starts after it ends, such as `5-1`. Cron has never read one
    /// as wrapping around, so it is refused rather than guessed.
    Backwards {
        /// The field it is in.
        field: Field,
    },
    /// A step is zero, or larger than the field takes, as
    /// [`Field::most_step`] says, or follows a single number, as `5/15` does. Crons read that last one three ways,
    /// as the one number, as up to the field's end, or not at all, so it
    /// is refused rather than read as one of them.
    Step {
        /// The field it is in.
        field: Field,
    },
    /// The expression names only days its months never have, such as the
    /// 30th of February, so it would never fire.
    Never,
    /// A quiet window is not two times of day joined by `-`, each written
    /// `H:MM` or `HH:MM`.
    Window,
    /// A time of day has an hour past 23 or a minute past 59.
    Time,
    /// A quiet window starts and ends at the same minute. It would read as a
    /// window while muting nothing, so it is none.
    NoWidth,
    /// A weekly window's days are not names of days, `Mon` to `Sun`, alone
    /// or as ranges, joined by `,`; or a part of one is kept on no day.
    Days,
    /// A weekly window holds every minute of the week. It has no stretch
    /// that ends, so something held back for it would never go: a window
    /// always in force is no window.
    Always,
    /// An interval is of no minute, or of more than those of 365 days.
    Interval,
}

impl Error {
    /// The error's kind, in `snake_case`: what a caller matches on, whatever
    /// the message is worded as, and what a vector expects.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::TooLong { .. } => "too_long",
            Self::Fields { .. } => "fields",
            Self::Shortcut => "shortcut",
            Self::Name { .. } => "name",
            Self::Special { .. } => "special",
            Self::Value { .. } => "value",
            Self::OutOfBounds { .. } => "out_of_bounds",
            Self::Backwards { .. } => "backwards",
            Self::Step { .. } => "step",
            Self::Never => "never",
            Self::Window => "window",
            Self::Time => "time",
            Self::NoWidth => "no_width",
            Self::Days => "days",
            Self::Always => "always",
            Self::Interval => "interval",
        }
    }

    /// The field the error is about, where it is about one.
    #[must_use]
    pub const fn field(self) -> Option<Field> {
        match self {
            Self::Name { field }
            | Self::Special { field }
            | Self::Value { field }
            | Self::OutOfBounds { field }
            | Self::Backwards { field }
            | Self::Step { field } => Some(field),
            _ => None,
        }
    }
}

impl Field {
    /// What the field is called.
    const fn said(self) -> Message<'static> {
        match self {
            Self::Minute => messages::field_minute(),
            Self::Hour => messages::field_hour(),
            Self::Day => messages::field_day(),
            Self::Month => messages::field_month(),
            Self::Weekday => messages::field_weekday(),
        }
    }
}

impl Error {
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLong { limit } => lunarlight_said::refused::text_too_long(limit).into(),
            Self::Fields { found } => messages::kind_fields(found),
            Self::Shortcut => messages::kind_shortcut(),
            Self::Name { field } => messages::kind_name(&field.said()).into_owned(),
            Self::Special { field } => messages::kind_special(&field.said()).into_owned(),
            Self::Value { field } => messages::kind_value(&field.said()).into_owned(),
            Self::OutOfBounds { field } => {
                let (low, high) = field.bounds();
                messages::kind_out_of_bounds(&field.said(), low, high).into_owned()
            }
            Self::Backwards { field } => messages::kind_backwards(&field.said()).into_owned(),
            Self::Step { field } => {
                messages::kind_step(&field.said(), field.most_step()).into_owned()
            }
            Self::Never => messages::kind_never(),
            Self::Window => messages::kind_window(),
            Self::Time => messages::kind_time(),
            Self::NoWidth => messages::kind_no_width(),
            Self::Days => messages::kind_days(),
            Self::Always => messages::kind_always(),
            Self::Interval => messages::kind_interval(Interval::MOST_MINUTES),
        }
    }
}

lunarlight_said::says!(Error);

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    /// Holds each of `errors` to its kind, its sentence and its message's id.
    fn each_says(errors: &[(Error, &str, &str)]) {
        for (error, kind, message) in errors {
            assert_eq!(
                (error.kind(), error.to_string().as_str()),
                (*kind, *message)
            );
            // A text longer than is read is said as every reader says it.
            let id = match *kind {
                "too_long" => "said.refused.text_too_long".to_owned(),
                _ => format!("schedule.kind.{kind}"),
            };
            assert_eq!(lunarlight_said::Says::said(error).id(), id);
        }
    }

    #[test]
    fn each_error_has_a_kind_and_a_message_without_the_text() {
        let errors = [
            (
                Error::TooLong { limit: 9 },
                "too_long",
                "the text is longer than 9 bytes",
            ),
            (
                Error::Fields { found: 4 },
                "fields",
                "the expression has 4 fields where it needs five",
            ),
            (
                Error::Fields { found: 1 },
                "fields",
                "the expression has 1 field where it needs five",
            ),
            (
                Error::Shortcut,
                "shortcut",
                "the shortcut is none of @hourly, @daily, @midnight, @weekly, @monthly, @yearly and @annually",
            ),
            (
                Error::Name {
                    field: Field::Weekday,
                },
                "name",
                "the weekday field names a word where it needs a number",
            ),
            (
                Error::Special { field: Field::Day },
                "special",
                "the day field holds L, W, # or ?, which this cron does not read",
            ),
            (
                Error::Value {
                    field: Field::Minute,
                },
                "value",
                "the minute field holds a part that is no number, range or step",
            ),
            (
                Error::OutOfBounds { field: Field::Hour },
                "out_of_bounds",
                "the hour field holds a number outside 0 to 23",
            ),
            (
                Error::Backwards {
                    field: Field::Month,
                },
                "backwards",
                "the month field holds a range that starts after it ends",
            ),
            (
                Error::Step {
                    field: Field::Minute,
                },
                "step",
                "the minute field holds a step that is not 1 to 60, or one after a single number",
            ),
            (
                Error::Never,
                "never",
                "the expression names only days its months never have",
            ),
        ];
        each_says(&errors);
    }

    #[test]
    fn each_error_of_a_window_or_an_interval_has_a_kind_and_a_message() {
        let errors = [
            (
                Error::Window,
                "window",
                "the window is not two times of day joined by -",
            ),
            (
                Error::Time,
                "time",
                "the window holds an hour past 23 or a minute past 59",
            ),
            (
                Error::NoWidth,
                "no_width",
                "the window starts and ends at the same minute",
            ),
            (
                Error::Days,
                "days",
                "the days are not names of days joined by , and -",
            ),
            (
                Error::Always,
                "always",
                "the window holds every minute of the week",
            ),
            (
                Error::Interval,
                "interval",
                "the interval is not 1 to 525600 minutes",
            ),
        ];
        for (error, kind, message) in errors {
            assert_eq!((error.kind(), error.to_string().as_str()), (kind, message));
            // A text longer than is read is said as every reader says it.
            let id = match kind {
                "too_long" => "said.refused.text_too_long".to_owned(),
                _ => format!("schedule.kind.{kind}"),
            };
            assert_eq!(lunarlight_said::Says::said(&error).id(), id);
        }
    }

    #[test]
    fn a_refusal_holds_its_field_as_a_message_and_its_bounds() {
        assert_eq!(
            lunarlight_said::Says::said(&Error::TooLong { limit: 9 }).json(),
            r#"{"id":"said.refused.text_too_long","arguments":{"limit":9}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&Error::Fields { found: 4 }).json(),
            r#"{"id":"schedule.kind.fields","arguments":{"found":4}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&Error::OutOfBounds { field: Field::Hour }).json(),
            r#"{"id":"schedule.kind.out_of_bounds","arguments":{"field":{"id":"schedule.field.hour","arguments":{}},"low":0,"high":23}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&Error::Step {
                field: Field::Minute
            })
            .json(),
            r#"{"id":"schedule.kind.step","arguments":{"field":{"id":"schedule.field.minute","arguments":{}},"high":60}}"#
        );
        assert_eq!(
            lunarlight_said::Says::said(&Error::Interval).json(),
            r#"{"id":"schedule.kind.interval","arguments":{"most":525600}}"#
        );
    }

    #[test]
    fn an_error_about_a_field_names_it() {
        for field in Field::ALL {
            let about = [
                Error::Name { field },
                Error::Special { field },
                Error::Value { field },
                Error::OutOfBounds { field },
                Error::Backwards { field },
                Error::Step { field },
            ];
            for error in about {
                assert_eq!(error.field(), Some(field), "{error:?}");
            }
        }
        let about_none = [
            Error::TooLong { limit: 9 },
            Error::Fields { found: 6 },
            Error::Shortcut,
            Error::Never,
            Error::Window,
            Error::Time,
            Error::NoWidth,
            Error::Days,
            Error::Always,
            Error::Interval,
        ];
        for error in about_none {
            assert_eq!(error.field(), None, "{error:?}");
        }
    }

    #[test]
    fn each_field_has_a_name_and_bounds() {
        let names: Vec<_> = Field::ALL.iter().map(|field| field.name()).collect();
        assert_eq!(names, ["minute", "hour", "day", "month", "weekday"]);
        let bounds: Vec<_> = Field::ALL.iter().map(|field| field.bounds()).collect();
        assert_eq!(bounds, [(0, 59), (0, 23), (1, 31), (1, 12), (0, 7)]);
    }
}
