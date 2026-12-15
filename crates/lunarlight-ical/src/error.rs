//! Why a calendar is not read or not written.

use std::fmt;

/// What is wrong with a calendar file, or with a calendar to be written.
///
/// None holds a part of the file: a value may be anything its author wrote,
/// a credential included, and an error is the thing most often printed.
/// [`Error::line`] says where to look instead.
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
        }
    }

    /// The limit the file passed, for a kind that is one.
    const fn most(self) -> Option<usize> {
        match self {
            Self::TooLarge { most }
            | Self::LineTooLong { most }
            | Self::TooManyComponents { most }
            | Self::TooManyProperties { most }
            | Self::TooManyParams { most }
            | Self::TooDeep { most } => Some(most),
            _ => None,
        }
    }

    /// What the limit counts, for a kind that is one, as one and as many,
    /// so that a message says `1 level` and `2 levels`.
    const fn units(self) -> [&'static str; 2] {
        match self {
            Self::TooManyComponents { .. } => ["component", "components"],
            Self::TooManyProperties { .. } => ["property", "properties"],
            Self::TooManyParams { .. } => ["value", "values"],
            Self::TooDeep { .. } => ["level", "levels"],
            _ => ["byte", "bytes"],
        }
    }
}

/// What is wrong, without where or how much: `a line is longer than is
/// read`.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::TooLarge { .. } => "the file is larger than is read",
            Self::LineTooLong { .. } => "a line is longer than is read",
            Self::TooManyComponents { .. } => "the file has more components than are read",
            Self::TooManyProperties { .. } => "the file has more properties than are read",
            Self::TooManyParams { .. } => "the file has more parameter values than are read",
            Self::TooDeep { .. } => "components nest deeper than is read",
            Self::NotText => "a line is not UTF-8",
            Self::Syntax => "a line is not a content line",
            Self::Unclosed => "a component is not ended",
            Self::Mismatched => "an END ends no component begun",
            Self::Outside => "a property is outside every component",
            Self::Empty => "the file holds no calendar",
            Self::NotCalendar => "a component outside every other is not a VCALENDAR",
            Self::Several => "the file holds more than one calendar",
            Self::Value => "a value cannot be read or written as its type",
            Self::EndAndDuration => "an event has both an end and a duration",
            Self::Zone => "a time zone is neither defined nor known",
            Self::Year => "a time is outside the years 0 to 9999",
            Self::Name => "a name is not letters, digits and -",
            Self::Control => "a value holds a control character",
        })
    }
}

/// Why a calendar was refused, and where.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Error {
    kind: Kind,
    line: Option<usize>,
}

impl Error {
    /// The error of `kind`, about the whole file or the whole calendar.
    pub(crate) const fn whole(kind: Kind) -> Self {
        Self { kind, line: None }
    }

    /// The error of `kind`, on the line `line`, or on none where it is
    /// `None`.
    pub(crate) const fn at(kind: Kind, line: Option<usize>) -> Self {
        Self { kind, line }
    }

    /// The error of `kind`, on the line `line`.
    pub(crate) const fn on(kind: Kind, line: usize) -> Self {
        Self {
            kind,
            line: Some(line),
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

    /// The line it is on, counted from one: the line the content line that
    /// is refused starts on, before its folds are joined. `None` for what is
    /// about the whole file, and for every refusal to write.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        self.line
    }
}

/// `line 3: a line is longer than is read, which is 4096 bytes`.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(f, "line {line}: ")?;
        }
        write!(f, "{}", self.kind)?;
        match (self.kind.most(), self.kind.units()) {
            (Some(1), [one, _]) => write!(f, ", which is 1 {one}"),
            (Some(most), [_, many]) => write!(f, ", which is {most} {many}"),
            (None, _) => Ok(()),
        }
    }
}

/// The kind and the line, each a field of its own, as a log reads them.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.kind)
            .field("line", &self.line)
            .finish()
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_error_says_its_line_its_kind_and_its_limit() {
        let error = Error::on(Kind::LineTooLong { most: 4096 }, 3);
        assert_eq!(
            error.to_string(),
            "line 3: a line is longer than is read, which is 4096 bytes"
        );
        assert_eq!(error.kind(), "line_too_long");
        assert_eq!(error.reason(), Kind::LineTooLong { most: 4096 });
        assert_eq!(error.line(), Some(3));
        assert_eq!(
            Error::whole(Kind::Name).to_string(),
            "a name is not letters, digits and -"
        );
        assert_eq!(
            Error::at(Kind::TooDeep { most: 2 }, None).to_string(),
            "components nest deeper than is read, which is 2 levels"
        );
        assert_eq!(
            format!("{:?}", Error::on(Kind::Syntax, 1)),
            "Error { kind: Syntax, line: Some(1) }"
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
        assert_eq!(Kind::Value.most(), None);
    }
}
