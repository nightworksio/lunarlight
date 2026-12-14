//! `Lunarlight\Units\UnitsError` and `TimeError`, with their `Reason` and
//! `TimeReason`.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_units::{self as units, time};

use super::{TimeUnit, Unit};
use crate::entries::runtime_exception;
use crate::enumeration;
use crate::failure;
use crate::thrown::{Made, made_by_factories};

/// Why a text is not a size, by the name it has in every language. An
/// object PHP makes with no constructor holds the first, which PHP never
/// makes of a final class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Reason {
    /// The text holds nothing but white space.
    #[default]
    Empty,
    /// The text is longer than any size is written in, and was not read.
    TooLong,
    /// The number is not digits with at most one point between two of
    /// them.
    Number,
    /// The number has more digits after its point than any unit tells
    /// apart by a byte.
    Places,
    /// A count of bytes has a fraction: a byte is not split.
    PartialByte,
    /// The unit is none this reads.
    Unit,
    /// The unit is not written as its symbol, and could mean thousands,
    /// 1024s or bits.
    Ambiguous,
    /// The size is more bytes than a signed count of 64 bits holds.
    TooLarge,
}

impl Reason {
    /// Every case, in the order they are declared.
    const ALL: [Self; 8] = [
        Self::Empty,
        Self::TooLong,
        Self::Number,
        Self::Places,
        Self::PartialByte,
        Self::Unit,
        Self::Ambiguous,
        Self::TooLarge,
    ];

    /// The crate's error this case is, naming no unit it meant.
    pub(crate) const fn read(self) -> units::Error {
        match self {
            Self::Empty => units::Error::Empty,
            Self::TooLong => units::Error::TooLong,
            Self::Number => units::Error::Number,
            Self::Places => units::Error::Places,
            Self::PartialByte => units::Error::PartialByte,
            Self::Unit => units::Error::Unit { meant: None },
            Self::Ambiguous => units::Error::Ambiguous,
            Self::TooLarge => units::Error::TooLarge,
        }
    }

    /// The case of the crate's error, by its kind, or none where the crate
    /// refuses for a reason PHP has no case for yet.
    fn of(error: units::Error) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|case| case.read().kind() == error.kind())
    }
}

enumeration::enumeration!(Reason, "Lunarlight\\Units\\Reason", [
    Empty = "Empty": "empty",
    TooLong = "TooLong": "too_long",
    Number = "Number": "number",
    Places = "Places": "places",
    PartialByte = "PartialByte": "partial_byte",
    Unit = "Unit": "unit",
    Ambiguous = "Ambiguous": "ambiguous",
    TooLarge = "TooLarge": "too_large",
]);

/// Why a text is not a size: the kind of fault, and the unit a slip of one
/// most likely meant. It holds nothing of the text, so it may be printed
/// wherever the text may not.
#[php_class]
#[php(name = "Lunarlight\\Units\\UnitsError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct UnitsError {
    reason: Reason,
    meant: Option<Unit>,
}

#[php_impl]
impl UnitsError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> Reason {
        self.reason
    }

    /// Where a unit there is not is a slip of a symbol, as `MBB` is of
    /// `MB`, the unit of that symbol: one of the units' own, so the error
    /// still holds nothing of the text.
    #[php(getter)]
    pub fn get_meant(&self) -> Option<Unit> {
        self.meant
    }

    /// What is wrong.
    pub fn reason(&self) -> Reason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.read().kind()
    }

    /// What follows the words of `Reason::Unit` where it names the symbol
    /// the unit most likely meant, in the crate's words.
    pub fn meant_says(meant: &str) -> String {
        units::Error::meant_says(meant)
    }
}

impl UnitsError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's
    /// own crate makes: it is made before it is known to be needed, as a
    /// closure for it would be code no refusal runs.
    pub(crate) fn thrown(error: units::Error) -> PhpException {
        let unknown = failure::failed(
            "the crate refused for a reason PHP has no case for",
            error.kind(),
        );
        let meant = match error {
            units::Error::Unit { meant: Some(meant) } => Unit::named(meant),
            _ => None,
        };
        let made = Reason::of(error).map(|reason| {
            let fields = Self { reason, meant };
            Made::new(fields, error.to_string())
        });
        made.map_or(unknown, Made::thrown)
    }
}

/// Why a text is not a length of time or a rate, by the name it has in
/// every language. An object PHP makes with no constructor holds the
/// first, which PHP never makes of a final class of an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeReason {
    /// The text holds nothing but white space.
    #[default]
    Empty,
    /// The text is longer than any length of time or rate is written in,
    /// and was not read.
    TooLong,
    /// The number is not decimal digits alone.
    Number,
    /// The unit is none this reads, or there is none.
    Unit,
    /// The unit is a symbol written in another case, which could mean
    /// another length: `M` is a month to some programs.
    Ambiguous,
    /// The length of time is more milliseconds than every language holds
    /// as a whole number.
    TooLarge,
    /// The text is no rate: a count, a slash and a unit.
    Rate,
    /// The rate counts none in its time.
    Zero,
    /// The rate counts more than a count of 32 bits holds.
    TooMany,
}

impl TimeReason {
    /// Every case, in the order they are declared.
    const ALL: [Self; 9] = [
        Self::Empty,
        Self::TooLong,
        Self::Number,
        Self::Unit,
        Self::Ambiguous,
        Self::TooLarge,
        Self::Rate,
        Self::Zero,
        Self::TooMany,
    ];

    /// The crate's error this case is, naming no unit it meant.
    pub(crate) const fn read(self) -> time::Error {
        match self {
            Self::Empty => time::Error::Empty,
            Self::TooLong => time::Error::TooLong,
            Self::Number => time::Error::Number,
            Self::Unit => time::Error::Unit { meant: None },
            Self::Ambiguous => time::Error::Ambiguous,
            Self::TooLarge => time::Error::TooLarge,
            Self::Rate => time::Error::Rate,
            Self::Zero => time::Error::Zero,
            Self::TooMany => time::Error::TooMany,
        }
    }

    /// The case of the crate's error, by its kind, or none where the crate
    /// refuses for a reason PHP has no case for yet.
    fn of(error: time::Error) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|case| case.read().kind() == error.kind())
    }
}

enumeration::enumeration!(TimeReason, "Lunarlight\\Units\\TimeReason", [
    Empty = "Empty": "empty",
    TooLong = "TooLong": "too_long",
    Number = "Number": "number",
    Unit = "Unit": "unit",
    Ambiguous = "Ambiguous": "ambiguous",
    TooLarge = "TooLarge": "too_large",
    Rate = "Rate": "rate",
    Zero = "Zero": "zero",
    TooMany = "TooMany": "too_many",
]);

/// Why a text is not a length of time or a rate: the kind of fault, and
/// the unit a slip of one most likely meant. It holds nothing of the text,
/// so it may be printed wherever the text may not.
#[php_class]
#[php(name = "Lunarlight\\Units\\TimeError")]
#[php(extends(ce = runtime_exception, stub = "\\RuntimeException"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct TimeError {
    reason: TimeReason,
    meant: Option<TimeUnit>,
}

#[php_impl]
impl TimeError {
    /// What is wrong.
    #[php(getter)]
    pub fn get_reason(&self) -> TimeReason {
        self.reason
    }

    /// Where a unit there is not is a slip of a symbol, as `hh` is of `h`,
    /// the unit of that symbol: one of the units' own, so the error still
    /// holds nothing of the text.
    #[php(getter)]
    pub fn get_meant(&self) -> Option<TimeUnit> {
        self.meant
    }

    /// What is wrong.
    pub fn reason(&self) -> TimeReason {
        self.reason
    }

    /// What is wrong, in `snake_case`: the name of the reason, the same in
    /// every language.
    pub fn kind(&self) -> &'static str {
        self.reason.read().kind()
    }
}

impl TimeError {
    /// The crate's refusal, to be thrown. One of a kind PHP has no case for
    /// yet is an `Error` that names it, which no build of the extension's
    /// own crate makes: it is made before it is known to be needed, as a
    /// closure for it would be code no refusal runs.
    pub(crate) fn thrown(error: time::Error) -> PhpException {
        let unknown = failure::failed(
            "the crate refused for a reason PHP has no case for",
            error.kind(),
        );
        let meant = match error {
            time::Error::Unit { meant: Some(meant) } => TimeUnit::named(meant),
            _ => None,
        };
        let made = TimeReason::of(error).map(|reason| {
            let fields = Self { reason, meant };
            Made::new(fields, error.to_string())
        });
        made.map_or(unknown, Made::thrown)
    }
}
