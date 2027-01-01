//! Why a calendar is not read or not written.

use std::fmt;

use lunarlight_lines::{Place, on_line};
use lunarlight_said::Message;

use crate::messages;

/// What is wrong with a calendar file, or with a calendar to be written.
///
/// None holds a part of the file: a value may be anything its author wrote,
/// a credential included, and an error is the thing most often printed.
/// [`Error::place`] says where to look instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The file has more bytes than are read.
    TooLarge {
        /// The most bytes read.
        most: usize,
    },
    /// A line, once its folds are joined, is longer than is read.
    LineTooLong {
        /// The most bytes of a line read.
        most: usize,
    },
    /// The file has more components than are read.
    TooManyComponents {
        /// The most components read.
        most: usize,
    },
    /// The file has more properties than are read.
    TooManyProperties {
        /// The most properties read.
        most: usize,
    },
    /// The file has more parameter values than are read.
    TooManyParams {
        /// The most parameter values read.
        most: usize,
    },
    /// Components nest deeper than is read.
    TooDeep {
        /// The deepest nesting read, the calendar itself being one.
        most: usize,
    },
    /// A line is not UTF-8, once its folds are joined.
    NotText,
    /// A line is not a content line: no name, no `:` after the name and the
    /// parameters, a parameter with no `=`, a quote left open, or a control
    /// character but the tab.
    Syntax,
    /// A component is not ended before the file is.
    Unclosed,
    /// An `END` ends no component, or another one than the last begun.
    Mismatched,
    /// A property stands outside every component.
    Outside,
    /// The file holds no calendar at all.
    Empty,
    /// A component outside every other is not a `VCALENDAR`.
    NotCalendar,
    /// The file holds more than the one calendar asked for.
    Several,
    /// A value an event is placed by cannot be read as its type, or is given
    /// twice.
    Value,
    /// An event has both a `DTEND` and a `DURATION`, which RFC 5545 forbids,
    /// so there is no telling which one it ends by.
    EndAndDuration,
    /// A `TZID` names a zone the file does not define and the caller's
    /// database does not have.
    Zone,
    /// A time to be written is outside the years 0 to 9999, which four
    /// digits write.
    Year,
    /// A name to be written is not letters, digits and `-`.
    Name,
    /// A value to be written as it is holds a control character, which
    /// would end its line early.
    Control,
    /// An event to be written has a rule but no start, or a rule, an
    /// `RDATE`, an `EXDATE` or a `RECURRENCE-ID` that is not of its start's
    /// kind, a day or a date-time: a calendar that reads it would guess, and
    /// this crate's reader refuses it as a [`Value`](Self::Value).
    Recurrence,
    /// The calendar has more times than are worked out, so what is known of
    /// when it is busy may not be all.
    CutShort,
}

impl Kind {
    /// The kind's name, in `snake_case`, the same in every language: the
    /// word a vector expects.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooLarge { .. } => "too_large",
            Self::LineTooLong { .. } => "line_too_long",
            Self::TooManyComponents { .. } => "too_many_components",
            Self::TooManyProperties { .. } => "too_many_properties",
            Self::TooManyParams { .. } => "too_many_params",
            Self::TooDeep { .. } => "too_deep",
            Self::NotText => "not_text",
            Self::Syntax => "syntax",
            Self::Unclosed => "unclosed",
            Self::Mismatched => "mismatched",
            Self::Outside => "outside",
            Self::Empty => "empty",
            Self::NotCalendar => "not_calendar",
            Self::Several => "several",
            Self::Value => "value",
            Self::EndAndDuration => "end_and_duration",
            Self::Zone => "zone",
            Self::Year => "year",
            Self::Name => "name",
            Self::Control => "control",
            Self::Recurrence => "recurrence",
            Self::CutShort => "cut_short",
        }
    }
}

impl Kind {
    /// What is wrong, without where or how much: `a line is longer than is
    /// read`.
    fn message(self) -> Message<'static> {
        match self {
            Self::TooLarge { .. } => lunarlight_said::refused::file_too_large().into(),
            Self::LineTooLong { .. } => messages::kind_line_too_long(),
            Self::TooManyComponents { .. } => messages::kind_too_many_components(),
            Self::TooManyProperties { .. } => messages::kind_too_many_properties(),
            Self::TooManyParams { .. } => messages::kind_too_many_params(),
            Self::TooDeep { .. } => messages::kind_too_deep(),
            Self::NotText => messages::kind_not_text(),
            Self::Syntax => messages::kind_syntax(),
            Self::Unclosed => messages::kind_unclosed(),
            Self::Mismatched => messages::kind_mismatched(),
            Self::Outside => messages::kind_outside(),
            Self::Empty => messages::kind_empty(),
            Self::NotCalendar => messages::kind_not_calendar(),
            Self::Several => messages::kind_several(),
            Self::Value => messages::kind_value(),
            Self::EndAndDuration => messages::kind_end_and_duration(),
            Self::Zone => messages::kind_zone(),
            Self::Year => messages::kind_year(),
            Self::Name => messages::kind_name(),
            Self::Control => messages::kind_control(),
            Self::Recurrence => messages::kind_recurrence(),
            Self::CutShort => messages::kind_cut_short(),
        }
    }

    /// What is wrong, and the limit the file passed for a kind that is one:
    /// `, which is 2 levels`.
    fn within(self) -> Message<'static> {
        let what = self.message();
        let what = match self {
            Self::TooLarge { most } | Self::LineTooLong { most } => {
                messages::part_bytes(&what, most)
            }
            Self::TooManyComponents { most } => messages::part_components(&what, most),
            Self::TooManyProperties { most } => messages::part_properties(&what, most),
            Self::TooManyParams { most } => messages::part_values(&what, most),
            Self::TooDeep { most } => messages::part_levels(&what, most),
            _ => return what,
        };
        what.into_owned()
    }
}

lunarlight_said::says!(Kind);

/// Why a calendar was refused, and where.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    place: Option<Place>,
}

impl Error {
    /// The error of `kind`, about the whole file or the whole calendar.
    pub(crate) const fn whole(kind: Kind) -> Self {
        Self { kind, place: None }
    }

    /// The error of `kind`, at `place`, or at none where it is `None`.
    pub(crate) const fn at(kind: Kind, place: Option<Place>) -> Self {
        Self { kind, place }
    }

    /// The error of `kind`, at `place`.
    pub(crate) const fn on(kind: Kind, place: Place) -> Self {
        Self {
            kind,
            place: Some(place),
        }
    }

    /// What is wrong.
    #[must_use]
    pub const fn reason(&self) -> Kind {
        self.kind
    }

    /// What is wrong, in `snake_case`: the [`name`](Kind::name) of the
    /// [`reason`](Self::reason), the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        self.kind.name()
    }

    /// Where it is: the first byte of the content line that is refused,
    /// counted from the start of the file, a byte order mark among them,
    /// and the line that content line starts on, before its folds are
    /// joined. A content line is the unit a refusal is about, and its folds
    /// would make a byte within it a byte of one fold or another. `None` for
    /// what is about the whole file, for a component or a property made
    /// rather than read, and for every refusal to write.
    #[must_use]
    pub const fn place(&self) -> Option<Place> {
        self.place
    }

    /// The line it is on, counted from one: the line of its
    /// [`place`](Self::place).
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        match self.place {
            Some(place) => Some(place.line()),
            None => None,
        }
    }
}

impl Error {
    /// `line 3: a line is longer than is read, which is 4096 bytes`.
    fn message(&self) -> Message<'static> {
        let what = self.kind.within();
        match self.place {
            Some(place) => on_line(place.line(), &what).into_owned(),
            None => what,
        }
    }
}

lunarlight_said::says!(Error);

/// The kind, the byte and the line, each a field of its own, as a log reads
/// them.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("at", &self.place.map(Place::offset))
            .field("line", &self.line())
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_says_its_line_its_kind_and_its_limit() {
        let error = Error::on(Kind::LineTooLong { most: 4096 }, Place::at(40, 3));
        assert_eq!(
            error.to_string(),
            "line 3: a line is longer than is read, which is 4096 bytes"
        );
        assert_eq!(error.kind(), "line_too_long");
        assert_eq!(error.reason(), Kind::LineTooLong { most: 4096 });
        assert_eq!(error.line(), Some(3));
        assert_eq!(error.place(), Some(Place::at(40, 3)));
        assert_eq!(Error::whole(Kind::Name).place(), None);
        assert_eq!(Error::whole(Kind::Name).line(), None);
        assert_eq!(
            Error::whole(Kind::Name).to_string(),
            "a name is not letters, digits and -"
        );
        assert_eq!(
            Error::at(Kind::TooDeep { most: 2 }, None).to_string(),
            "components nest deeper than is read, which is 2 levels"
        );
        assert_eq!(
            format!("{:?}", Error::on(Kind::Syntax, Place::at(0, 1))),
            "Error { kind: Syntax, at: Some(0), line: Some(1) }"
        );
        assert_eq!(
            format!("{:?}", Error::whole(Kind::Empty)),
            "Error { kind: Empty, at: None, line: None }"
        );
    }

    #[test]
    fn each_limit_is_counted_in_its_own_unit_agreeing_with_it() {
        let counted = [
            (Kind::TooLarge { most: 1 }, ", which is 1 byte"),
            (Kind::TooLarge { most: 2 }, ", which is 2 bytes"),
            (Kind::LineTooLong { most: 1 }, ", which is 1 byte"),
            (Kind::LineTooLong { most: 2 }, ", which is 2 bytes"),
            (
                Kind::TooManyComponents { most: 1 },
                ", which is 1 component",
            ),
            (
                Kind::TooManyComponents { most: 3 },
                ", which is 3 components",
            ),
            (Kind::TooManyProperties { most: 1 }, ", which is 1 property"),
            (
                Kind::TooManyProperties { most: 4 },
                ", which is 4 properties",
            ),
            (Kind::TooManyParams { most: 1 }, ", which is 1 value"),
            (Kind::TooManyParams { most: 5 }, ", which is 5 values"),
            (Kind::TooDeep { most: 1 }, ", which is 1 level"),
            (Kind::TooDeep { most: 6 }, ", which is 6 levels"),
        ];
        for (kind, unit) in counted {
            assert!(Error::whole(kind).to_string().ends_with(unit), "{kind}");
        }
        assert_eq!(
            Error::whole(Kind::Value).to_string(),
            "a value cannot be read or written as its type"
        );
        assert_eq!(
            lunarlight_said::Says::said(&Error::on(Kind::TooDeep { most: 6 }, Place::at(9, 3)))
                .json(),
            r#"{"id":"lines.on_line","arguments":{"line":3,"fault":{"id":"ical.part.levels","arguments":{"what":{"id":"ical.kind.too_deep","arguments":{}},"most":6}}}}"#
        );
    }
}
