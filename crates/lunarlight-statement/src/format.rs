//! Telling which format a file is in, and reading it as that.
//!
//! A person uploads "the export from my bank" and does not know what it
//! is called. [`detect`] looks at the start of the file and nothing more:
//! it parses no entry, so it is cheap enough to run on anything, and a
//! file it names may still be refused by the reader. [`read`] does both.

use std::fmt;
use std::str::FromStr;

use lunarlight_said::Message;
use serde::{Serialize, Serializer};

use crate::csv::{Delimiter, Row, rows};
use crate::csv::{Named, Positional};
use crate::error::Error;
use crate::limit::Options;
use crate::messages;
use crate::model::Statement;
use crate::text::decode;
use crate::{camt, coda, mt940, paypal};

/// How much of a file [`detect`] looks at. Every format names itself well
/// before this.
const HEAD: usize = 8192;

/// A format this crate reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Format {
    /// CAMT.052, the account report during the day.
    Camt052,
    /// CAMT.053, the statement of a day.
    Camt053,
    /// CAMT.054, the notification of single bookings.
    Camt054,
    /// MT940, the SWIFT customer statement.
    Mt940,
    /// CODA, the coded statement of Belgian banks.
    Coda,
    /// The activity export of a PayPal account.
    PaypalCsv,
    /// The CSV export of ASN Bank.
    AsnCsv,
    /// The CSV export of ING in the Netherlands.
    IngNlCsv,
    /// The CSV export of N26.
    N26Csv,
    /// The CSV export of Revolut.
    RevolutCsv,
}

// `Format::named`, the value whose name is the one asked for.
lunarlight_named::named!(Format);

impl Format {
    /// Every format, in the order [`detect`] tries them.
    pub const ALL: [Self; 10] = [
        Self::Camt052,
        Self::Camt053,
        Self::Camt054,
        Self::Mt940,
        Self::Coda,
        Self::PaypalCsv,
        Self::AsnCsv,
        Self::IngNlCsv,
        Self::N26Csv,
        Self::RevolutCsv,
    ];

    /// The name of the format, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Camt052 => "camt052",
            Self::Camt053 => "camt053",
            Self::Camt054 => "camt054",
            Self::Mt940 => "mt940",
            Self::Coda => "coda",
            Self::PaypalCsv => "paypal-csv",
            Self::AsnCsv => "asn-csv",
            Self::IngNlCsv => "ing-nl-csv",
            Self::N26Csv => "n26-csv",
            Self::RevolutCsv => "revolut-csv",
        }
    }

    /// Reads `bytes` as this format.
    ///
    /// The three CAMT messages are read by one reader, which takes
    /// whichever of them the document is.
    ///
    /// # Errors
    ///
    /// What the format's own reader refuses.
    pub fn read(self, bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
        match self {
            Self::Camt052 | Self::Camt053 | Self::Camt054 => camt::read(bytes, options),
            Self::Mt940 => mt940::read(bytes, options),
            Self::Coda => coda::read(bytes, options),
            Self::PaypalCsv => paypal::read(bytes, options),
            Self::AsnCsv => Positional::ASN.read(bytes, options),
            Self::IngNlCsv => Named::ING_NL.read(bytes, options),
            Self::N26Csv => Named::N26.read(bytes, options),
            Self::RevolutCsv => Named::REVOLUT.read(bytes, options),
        }
    }
}

impl fmt::Display for Format {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Reads a format by its name, as [`Format::named`] does, and refuses a
/// name there is not in the words every language refuses it in.
impl FromStr for Format {
    type Err = NoSuchFormat;

    fn from_str(name: &str) -> Result<Self, NoSuchFormat> {
        Self::named(name).ok_or_else(|| NoSuchFormat {
            name: name.to_owned(),
            meant: Self::nearest(name).map(Self::name),
        })
    }
}

/// A format was named that there is not.
///
/// It is the caller's mistake and says nothing of a file. Its message
/// quotes the name as Rust's `{:?}` writes a string, so a name with a
/// control character in it is seen for what it is, and every language
/// writes the same message for it. Where the name is a slip of one there
/// is, `nearest` of `lunarlight-named` within its standard budget, the
/// message names that one too: `mt940` for `MT940`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoSuchFormat {
    name: String,
    // The format it meant is a suggestion and not a reason, and the enums
    // of the crate an error holds are the reasons its `reason()` answers;
    // so it is held by its name, as the message writes it.
    meant: Option<&'static str>,
}

impl NoSuchFormat {
    /// The name of this refusal, the same in every language.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "no_such_format"
    }

    /// The name that was given.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The format the name most likely meant, where it is near one.
    #[must_use]
    pub fn meant(&self) -> Option<Format> {
        self.meant.and_then(Format::named)
    }
}

impl NoSuchFormat {
    fn message(&self) -> Message<'_> {
        match self.meant {
            Some(meant) => messages::unmade_no_such_format_meant(&self.name, meant),
            None => messages::unmade_no_such_format(&self.name),
        }
    }
}

lunarlight_said::says!(NoSuchFormat);

impl std::error::Error for NoSuchFormat {}

impl Serialize for Format {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.name())
    }
}

/// Which CAMT message an XML document is: by the namespace it declares,
/// or by its message element where a bank left the namespace out.
fn camt(head: &str) -> Option<Format> {
    let marks = [
        (Format::Camt052, "xsd:camt.052.", "BkToCstmrAcctRpt"),
        (Format::Camt053, "xsd:camt.053.", "BkToCstmrStmt"),
        (Format::Camt054, "xsd:camt.054.", "BkToCstmrDbtCdtNtfctn"),
    ];
    let declared = marks
        .iter()
        .find(|(_, namespace, _)| head.contains(namespace));
    let shaped = || marks.iter().find(|(_, _, element)| head.contains(element));
    declared.or_else(shaped).map(|(format, _, _)| *format)
}

/// Which CSV export a first row belongs to.
fn csv(first: &Row) -> Option<Format> {
    if paypal::speaks(first) {
        Some(Format::PaypalCsv)
    } else if Named::ING_NL.recognises(first) {
        Some(Format::IngNlCsv)
    } else if Named::N26.recognises(first) {
        Some(Format::N26Csv)
    } else if Named::REVOLUT.recognises(first) {
        Some(Format::RevolutCsv)
    } else if Positional::ASN.recognises(first) {
        Some(Format::AsnCsv)
    } else {
        None
    }
}

/// The format `bytes` are in, by how they start, or `None` when it is
/// none this crate reads.
///
/// Only the first eight kilobytes are looked at and no entry is parsed,
/// so the answer is a promise of nothing: the reader still decides
/// whether the file can be read.
#[must_use]
pub fn detect(bytes: &[u8]) -> Option<Format> {
    let cut = bytes.len() > HEAD;
    let head = bytes.get(..HEAD).unwrap_or(bytes);
    // A cut through UTF-16 may part a surrogate pair, whose first half is
    // then alone at the end: the head without that unit is read instead.
    let head = decode(head)
        .or_else(|refused| {
            let shorter = head.get(..HEAD.saturating_sub(2)).filter(|_| cut);
            shorter.map_or(Err(refused), decode)
        })
        .ok()?;
    // What was cut off mid-line is not a line to judge by.
    let whole = head
        .rfind('\n')
        .filter(|_| cut)
        .and_then(|end| head.get(..end));
    let head = whole.unwrap_or(&head).trim_start();
    if head.starts_with('<') {
        return camt(head);
    }
    if head
        .lines()
        .any(|line| line.trim_start().starts_with(":20:"))
    {
        return Some(Format::Mt940);
    }
    let first = head.lines().next().unwrap_or_default();
    if coda::heads(first) {
        return Some(Format::Coda);
    }
    let rows = rows(head, Delimiter::Comma, &Options::in_year(0).limits).ok()?;
    csv(rows.iter().find(|row| !row.is_blank())?)
}

/// Detects the format of `bytes` and reads them as it.
///
/// # Errors
///
/// [`Error::NotThisFormat`] when [`detect`] names no format, and otherwise
/// what the format's reader refuses.
pub fn read(bytes: &[u8], options: &Options) -> Result<(Format, Vec<Statement>), Error> {
    let format = detect(bytes).ok_or(Error::NotThisFormat)?;
    Ok((format, format.read(bytes, options)?))
}

#[cfg(test)]
mod tests;
