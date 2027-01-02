//! The redactor and its stream.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};

use super::{Report, Rules, Sighting, invalid, value};
use crate::failure;
use crate::secret::Secret;

/// Removes credentials, by every rule it was made with at once.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Redactor")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Redactor {
    engine: lunarlight_redact::Redactor,
    marker: String,
}

impl Redactor {
    /// The redactor `engine`, which writes `marker`: what a `Learned` hands
    /// out.
    pub(super) const fn of(engine: lunarlight_redact::Redactor, marker: String) -> Self {
        Self { engine, marker }
    }

    /// The crate's redactor, which a trace's texts pass through.
    #[cfg(feature = "trace")]
    pub(crate) const fn engine(&self) -> &lunarlight_redact::Redactor {
        &self.engine
    }

    /// `text` without what the rules match.
    pub(super) fn written(&self, text: &[u8]) -> Vec<u8> {
        redacted(&self.engine, text, &mut Report::__construct())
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
            let engine = rules.redactor().map_err(invalid)?;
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
    #[php(sensitive(text))]
    pub fn text(&self, text: BinarySlice<u8>, report: Option<&mut Report>) -> Binary<u8> {
        let mut fired = Report::__construct();
        let redacted = redacted(&self.engine, text.into(), &mut fired);
        if let Some(report) = report {
            report.0.add_all(&fired.0);
        }
        Binary::from(redacted)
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
    #[php(sensitive(text))]
    pub fn taken(&self, text: BinarySlice<u8>) -> Vec<Secret> {
        let text: &[u8] = text.into();
        let taken = self.engine.taken(&String::from_utf8_lossy(text));
        taken
            .iter()
            .map(|value| Secret::made(value.expose().as_bytes(), None))
            .collect()
    }

    /// Every secret the rules find in `text`, in the order they stand: what
    /// `taken` takes, told without a part of it.
    ///
    /// The engine reads text, so bytes that are no part of a character are
    /// read as U+FFFD, and a place after them counts its three bytes.
    #[php(sensitive(text))]
    pub fn scan(&self, text: BinarySlice<u8>) -> Vec<Sighting> {
        let text: &[u8] = text.into();
        let found = self.engine.scan(&String::from_utf8_lossy(text));
        found.iter().map(Sighting::of).collect()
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
        let mut fired = Report::__construct();
        let redacted =
            value::Walk::new(&self.engine, &self.marker, &mut fired).redacted(value, 0)?;
        if let Some(report) = report {
            report.0.add_all(&fired.0);
        }
        Ok(redacted)
    }

    /// The name of each known value this looks for nowhere, as it is shorter
    /// than `Rules::withShortestKnown()` says: null for one without a name,
    /// and never a value. Each is shown wherever it is written, so a caller
    /// that finds any here warns of it, or refuses to go on.
    pub fn left_out(&self) -> Vec<Option<String>> {
        self.engine.left_out().to_vec()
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
    #[php(defaults(longestLine = 65536))]
    pub fn stream(&self, longestLine: i64) -> Result<Stream, PhpException> {
        let longest = usize::try_from(longestLine).map_err(|_| {
            failure::value_error(format!(
                "a stream reads lines of 0 bytes or more whole, and {longestLine} is fewer"
            ))
        })?;
        let report = ZendClassObject::new(Report::__construct()).into_zval(false)?;
        Ok(Stream {
            engine: self.engine.stream().longest_line(longest),
            report,
        })
    }
}

/// What is left of `text` once the rules have read it, and what fired.
pub(super) fn text(
    engine: &lunarlight_redact::Redactor,
    text: &str,
) -> (String, lunarlight_redact::Report) {
    let mut fired = lunarlight_redact::Report::default();
    let left = engine.text_reported(text, &mut fired).into_owned();
    (left, fired)
}

/// `text` as the crate's `Redactor::text` answers it.
///
/// UTF-8 stays UTF-8: a caller's shape may match half a character, and what
/// is left of it is written as U+FFFD. Bytes that are not UTF-8 come back as
/// bytes, which a stream answers exactly as the text would be: it reads
/// them as one line, however long, as a stream reads each line of up to
/// the longest it is given whole.
pub(super) fn redacted(
    engine: &lunarlight_redact::Redactor,
    text: &[u8],
    report: &mut Report,
) -> Vec<u8> {
    let (redacted, fired) = if let Ok(text) = std::str::from_utf8(text) {
        let (left, fired) = self::text(engine, text);
        (left.into_bytes(), fired)
    } else {
        let mut stream = engine.stream().longest_line(text.len());
        let mut out = stream.push(text);
        out.extend(stream.finish());
        (out, stream.report().clone())
    };
    report.0.add_all(&fired);
    redacted
}

/// Redacts text that arrives in pieces.
#[php_class]
#[php(name = "Lunarlight\\Redact\\Stream")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Stream {
    engine: lunarlight_redact::Stream,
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
        report.0.clone_from(self.engine.report());
        Ok(())
    }
}
