//! The redactor and its stream.

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};

use lunarlight_secret::Secret;

use super::{Keys, Report, Shape, invalid, value};
use crate::php;

/// What stands in place of what is removed, unless another is given.
const MARKER: &str = "[REDACTED]";

/// Removes credentials, by every rule it was made with at once.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Redactor")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Redactor {
    engine: lunarlight_redact::Redactor,
    marker: String,
}

#[php_impl]
impl Redactor {
    /// The longest line a stream reads whole, unless it is told otherwise.
    const LONGEST_LINE: i64 = 64 * 1024;

    /// A redactor of the rules given, and of everything that ships where a
    /// rule is left out. A known value is named by its key where that is
    /// text, a list of them is named by its key whatever that is, and an
    /// empty one is left out.
    ///
    /// # Errors
    ///
    /// The package's `InvalidRule` where a rule cannot be made, and a
    /// `TypeError` where a shape or a known value is not one, or where a
    /// known value or its name is not UTF-8.
    #[php(defaults(marker = MARKER), sensitive(known))]
    pub fn __construct(
        marker: String,
        keys: Option<&Keys>,
        shapes: Option<&ZendHashTable>,
        known: Option<&ZendHashTable>,
    ) -> PhpResult<Self> {
        let mut builder = lunarlight_redact::Redactor::builder().marker(&marker);
        if let Some(keys) = keys {
            builder = builder.keys(keys.0.clone());
        }
        if let Some(shapes) = shapes {
            let mut given = Vec::new();
            for shape in shapes.values() {
                let shape = shape
                    .extract::<ClassRef<Shape>>()
                    .ok_or_else(|| crate::failure::type_error("a shape was expected"))?;
                given.push(shape.0.clone());
            }
            builder = builder.shapes(given);
        }
        let mut secrets = Vec::new();
        for (key, given) in known.into_iter().flat_map(ZendHashTable::iter) {
            // A list is every value of one name, and the key is that name
            // whatever it is: PHP keys an array by `7` where it is given the
            // name `'7'`.
            if let Some(values) = given.array() {
                let name = String::from_utf8(super::value::key_bytes(&key))
                    .map_err(|_| not_text("the name of a known value"))?;
                for value in values.values() {
                    if let Some(value) = known_value(value)? {
                        secrets.push(Secret::named(name.clone(), value));
                    }
                }
            } else if let Some(value) = known_value(given)? {
                secrets.push(match key {
                    ext_php_rs::types::ArrayKey::Long(_) => Secret::new(value),
                    name => Secret::named(
                        String::from_utf8(super::value::key_bytes(&name))
                            .map_err(|_| not_text("the name of a known value"))?,
                        value,
                    ),
                });
            }
        }
        let engine = builder
            .known(secrets)
            .build()
            .map_err(|error| invalid(&error))?;
        Ok(Self { engine, marker })
    }

    /// `text` without what the rules match, adding what fired to `report`.
    #[php(sensitive(text))]
    pub fn text(&self, text: BinarySlice<u8>, report: Option<&mut Report>) -> Binary<u8> {
        let mut fired = Report::default();
        let redacted = redacted(&self.engine, text.into(), &mut fired);
        if let Some(report) = report {
            for (rule, count) in fired.0 {
                *report.0.entry(rule).or_default() += count;
            }
        }
        Binary::from(redacted)
    }

    /// `value` without whatever is under one of the keys, at any depth, and
    /// without what the rules over text match in every other string, as the
    /// package's `Redactor::value` answers it.
    ///
    /// # Errors
    ///
    /// Whatever PHP throws while it is read: a value is read as the package
    /// reads it, through PHP's own functions.
    #[php(sensitive(value))]
    pub fn value(&self, value: &Zval, report: Option<&mut Report>) -> PhpResult<Zval> {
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

    /// A stream that answers as `text` does, for text that arrives in pieces.
    ///
    /// # Errors
    ///
    /// A `ValueError` for a longest line below zero, as the package's
    /// `Redactor::stream` throws it.
    #[php(defaults(longest_line = 65536))]
    pub fn stream(&self, longest_line: i64) -> PhpResult<Stream> {
        let longest = usize::try_from(longest_line).map_err(|_| {
            PhpException::new(
                format!(
                    "a stream reads lines of 0 bytes or more whole, and {longest_line} is fewer"
                ),
                0,
                ext_php_rs::zend::ce::value_error(),
            )
        })?;
        let report = ZendClassObject::new(Report::default()).into_zval(false)?;
        Ok(Stream {
            engine: self.engine.stream().longest_line(longest),
            report,
        })
    }
}

/// The text of one known value, or nothing where it is empty.
///
/// # Errors
///
/// A `TypeError` where it is not UTF-8, or has no text.
fn known_value(value: &Zval) -> PhpResult<Option<String>> {
    let value = php::text(value)?;
    if value.is_empty() {
        return Ok(None);
    }
    // The engine looks for text. Read lossily, a value that is not UTF-8
    // would be looked for as another value and never found, and the
    // credential would stay in every line: the package looks for such a
    // value itself, and never hands it over.
    String::from_utf8(value)
        .map(Some)
        .map_err(|_| not_text("a known value"))
}

/// That `what` is not UTF-8, which is all the engine's rules are made of.
pub(super) fn not_text(what: &str) -> PhpException {
    crate::failure::type_error(format!(
        "{what} is not UTF-8; the package looks for it with its own code"
    ))
}

/// `text` as the package's `Redactor::text` answers it.
///
/// UTF-8 stays UTF-8: a caller's shape may match half a character, and what
/// is left of it is written as U+FFFD. Bytes that are not UTF-8 come back as
/// bytes, which a stream answers exactly as the text would be.
pub(super) fn redacted(
    engine: &lunarlight_redact::Redactor,
    text: &[u8],
    report: &mut Report,
) -> Vec<u8> {
    let mut fired = lunarlight_redact::Report::default();
    let redacted = if let Ok(text) = std::str::from_utf8(text) {
        engine
            .text_reported(text, &mut fired)
            .into_owned()
            .into_bytes()
    } else {
        let mut stream = engine.stream().longest_line(text.len().max(64 * 1024));
        let mut out = stream.push(text);
        out.extend(stream.finish());
        fired = stream.report().clone();
        out
    };
    report.add(&fired);
    redacted
}

/// Redacts text that arrives in pieces.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Stream")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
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
    pub fn push(&mut self, piece: BinarySlice<u8>) -> PhpResult<Binary<u8>> {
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
    pub fn finish(&mut self) -> PhpResult<Binary<u8>> {
        let out = self.engine.finish();
        self.reported()?;
        Ok(Binary::from(out))
    }

    /// Which rules have fired in what was answered so far.
    #[php(getter)]
    pub fn get_report(&self) -> Zval {
        self.report.shallow_clone()
    }
}

impl Stream {
    /// Writes what the engine counted into the report.
    fn reported(&self) -> PhpResult<()> {
        let mut report = self
            .report
            .try_extract::<ClassRefMut<Report>>()
            .map_err(PhpException::from)?;
        report.0.clear();
        report.add(self.engine.report());
        Ok(())
    }
}
