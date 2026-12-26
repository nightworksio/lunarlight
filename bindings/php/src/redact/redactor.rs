//! The redactor and its stream.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};
use lunarlight_bridge::redact as bridge;
use serde::Deserialize;

use super::{Fired, Report, Rules, Sighting, invalid, value};
use crate::secret::Secret;
use crate::{bridged, failure};

/// Removes credentials, by every rule it was made with at once.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Redactor")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Redactor {
    engine: bridge::Redactor,
    marker: String,
}

impl Redactor {
    /// The redactor `engine`, which writes `marker`: what a `Learned` hands
    /// out.
    pub(super) const fn of(engine: bridge::Redactor, marker: String) -> Self {
        Self { engine, marker }
    }

    /// The bridge's redactor, which a trace's texts pass through.
    #[cfg(feature = "trace")]
    pub(crate) const fn bridge(&self) -> &bridge::Redactor {
        &self.engine
    }

    /// `text` without what the rules match.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    pub(super) fn written(&self, text: &[u8]) -> Result<Vec<u8>, PhpException> {
        redacted(&self.engine, text, &mut Report::default())
    }
}

#[php_impl]
impl Redactor {
    /// The longest line a stream reads whole, unless it is told otherwise.
    const LONGEST_LINE: i64 = 64 * 1024;

    /// A redactor of `rules`, or of everything that ships where they are
    /// left out.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` where a rule cannot be made.
    pub fn __construct(rules: Option<&Rules>) -> Result<Self, PhpException> {
        Rules::given(rules, |rules| {
            let engine = bridge::Redactor::new(rules.rules(), &rules.secrets()).map_err(invalid)?;
            Ok(Self::of(engine, rules.marker().to_owned()))
        })
    }

    /// What a dump shows of it: the marker it writes, and none of the
    /// values it knows.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("marker", self.marker.as_str())?;
        Ok(shown)
    }

    /// `text` without what the rules match, adding what fired to `report`.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    #[php(sensitive(text))]
    pub fn text(
        &self,
        text: BinarySlice<u8>,
        report: Option<&mut Report>,
    ) -> Result<Binary<u8>, PhpException> {
        let mut fired = Report::default();
        let redacted = redacted(&self.engine, text.into(), &mut fired)?;
        if let Some(report) = report {
            for (rule, count) in fired.0 {
                *report.0.entry(rule).or_default() += count;
            }
        }
        Ok(Binary::from(redacted))
    }

    /// What `text` takes out of `text`: the text each marker it writes
    /// stands for, in the order of the markers. A marker that was in `text`
    /// already is none of them.
    ///
    /// Each is a `Secret` with no name, as the crate answers it: what was
    /// taken out of a text is what nobody may print, so it is shown as its
    /// redaction and leaves only through `expose()`.
    ///
    /// The engine reads text, so bytes that are no part of a character are
    /// read as U+FFFD, and a value that holds one is written with it.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    #[php(sensitive(text))]
    pub fn taken(&self, text: BinarySlice<u8>) -> Result<Vec<Secret>, PhpException> {
        let text: &[u8] = text.into();
        let taken: Vec<String> = bridged::typed(self.engine.taken(&String::from_utf8_lossy(text)))?;
        Ok(taken
            .iter()
            .map(|value| Secret::made(value.as_bytes(), None))
            .collect())
    }

    /// Every secret the rules find in `text`, in the order they stand: what
    /// `taken` takes, told without a part of it.
    ///
    /// The engine reads text, so bytes that are no part of a character are
    /// read as U+FFFD, and a place after them counts its three bytes.
    ///
    /// # Errors
    ///
    /// None in practice: the bridge answers JSON of the shape it writes.
    #[php(sensitive(text))]
    pub fn scan(&self, text: BinarySlice<u8>) -> Result<Vec<Sighting>, PhpException> {
        let text: &[u8] = text.into();
        bridged::typed(self.engine.scan(&String::from_utf8_lossy(text)))
    }

    /// `value` without whatever is under one of the keys, at any depth, and
    /// without what the rules over text match in every other string, as the
    /// crate's `Redactor::value` answers it.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it is read: a value is read through PHP's
    /// own functions.
    #[php(sensitive(value))]
    pub fn value(&self, value: &Zval, report: Option<&mut Report>) -> Result<Zval, PhpException> {
        let mut fired = Report::default();
        let redacted =
            value::Walk::new(&self.engine, &self.marker, &mut fired).redacted(value, 0)?;
        if let Some(report) = report {
            for (rule, count) in fired.0 {
                *report.0.entry(rule).or_default() += count;
            }
        }
        Ok(redacted)
    }

    /// A stream that answers as `text` does, for text that arrives in pieces,
    /// but for one answer: what eight readings leave goes with its whole
    /// line, and beside a known value that spans lines a stream takes out the
    /// side it is on alone.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a longest line below zero, as PHP refuses an
    /// argument out of its range.
    #[php(defaults(longest_line = 65536))]
    pub fn stream(&self, longest_line: i64) -> Result<Stream, PhpException> {
        let longest = usize::try_from(longest_line).map_err(|_| {
            failure::value_error(format!(
                "a stream reads lines of 0 bytes or more whole, and {longest_line} is fewer"
            ))
        })?;
        let report = ZendClassObject::new(Report::default()).into_zval(false)?;
        Ok(Stream {
            engine: self.engine.stream(Some(longest)),
            report,
        })
    }
}

/// What the bridge answers of a text, `{ "text", "report" }`.
#[derive(Deserialize)]
struct Texted {
    /// What is left of the text.
    text: String,
    /// What fired.
    report: Fired,
}

/// What the bridge answers of a text: what is left of it, and what fired.
pub(super) fn text(engine: &bridge::Redactor, text: &str) -> Result<(String, Fired), PhpException> {
    let Texted { text, report } = bridged::typed(engine.text(text))?;
    Ok((text, report))
}

/// `text` as the crate's `Redactor::text` answers it.
///
/// UTF-8 stays UTF-8: a caller's shape may match half a character, and what
/// is left of it is written as U+FFFD. Bytes that are not UTF-8 come back as
/// bytes, which a stream answers exactly as the text would be: it reads
/// them as one line, however long, as a stream reads each line of up to
/// the longest it is given whole.
///
/// # Errors
///
/// None in practice: the bridge answers JSON of the shape it writes.
pub(super) fn redacted(
    engine: &bridge::Redactor,
    text: &[u8],
    report: &mut Report,
) -> Result<Vec<u8>, PhpException> {
    let (redacted, fired) = if let Ok(text) = std::str::from_utf8(text) {
        let (left, fired) = self::text(engine, text)?;
        (left.into_bytes(), fired)
    } else {
        let mut stream = engine.stream(Some(text.len()));
        let mut out = stream.push(text);
        out.extend(stream.finish());
        (out, bridged::typed(stream.report())?)
    };
    report.add(&fired);
    Ok(redacted)
}

/// Redacts text that arrives in pieces.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Stream")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Stream {
    engine: bridge::Stream,
    /// The `Report` it keeps up to date, the same object for its life.
    report: Zval,
}

#[php_impl]
impl Stream {
    /// Takes the next piece, and answers the redacted text that no later
    /// piece can change.
    ///
    /// # Errors
    ///
    /// Where its report is in use elsewhere at that moment.
    #[php(sensitive(piece))]
    pub fn push(&mut self, piece: BinarySlice<u8>) -> Result<Binary<u8>, PhpException> {
        let piece: &[u8] = piece.into();
        let out = self.engine.push(piece);
        self.reported()?;
        Ok(Binary::from(out))
    }

    /// Answers the rest, redacted as it stands.
    ///
    /// # Errors
    ///
    /// Where its report is in use elsewhere at that moment.
    pub fn finish(&mut self) -> Result<Binary<u8>, PhpException> {
        let out = self.engine.finish();
        self.reported()?;
        Ok(Binary::from(out))
    }

    /// Which rules have fired in what was answered so far.
    #[php(getter)]
    pub fn get_report(&self) -> Zval {
        self.report.shallow_clone()
    }

    /// What a dump shows of it: its report, and nothing it holds back.
    ///
    /// # Errors
    ///
    /// Memory for the array.
    pub fn __debug_info(&self) -> Result<ZBox<ZendHashTable>, PhpException> {
        let mut shown = ZendHashTable::new();
        shown.insert("report", self.report.shallow_clone())?;
        Ok(shown)
    }
}

impl Stream {
    /// Writes what the engine counted into the report.
    fn reported(&self) -> Result<(), PhpException> {
        let mut report = self
            .report
            .try_extract::<ClassRefMut<Report>>()
            .map_err(PhpException::from)?;
        let fired: Fired = bridged::typed(self.engine.report())?;
        report.0.clear();
        report.add(&fired);
        Ok(())
    }
}
