//! The redactor and its stream.

use std::borrow::Cow;

use ext_php_rs::binary::Binary;
use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::convert::IntoZval;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendClassObject, ZendHashTable, Zval};
use lunarlight_bridge::redact as bridge;
use lunarlight_bridge::secret::Secret as Known;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{Fired, Keys, Report, Shape, invalid, value};
use crate::bridged::Lent;
use crate::secret::Secret;
use crate::{bridged, failure, php};

/// What stands in place of what is removed, unless another is given: the
/// bridge's, which is the engine's own default.
const MARKER: &str = bridge::MARKER;

/// Removes credentials, by every rule it was made with at once.
#[php_class]
#[php(name = "Lunarlight\\Native\\Redact\\Redactor")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
pub struct Redactor {
    engine: bridge::Redactor,
    marker: String,
}

impl Redactor {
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
    pub(super) fn written(&self, text: &[u8]) -> PhpResult<Vec<u8>> {
        redacted(&self.engine, text, &mut Report::default())
    }
}

#[php_impl]
impl Redactor {
    /// The longest line a stream reads whole, unless it is told otherwise.
    const LONGEST_LINE: i64 = 64 * 1024;

    /// A redactor of the rules given, and of everything that ships where a
    /// rule is left out. A known value is named by its key where that is
    /// text, a list of them is named by its key whatever that is, and an
    /// empty one is left out. With `named_known`, each known value is
    /// written as `[REDACTED:NAME]` where its name can be shown.
    ///
    /// With `references`, a secret's name under one of those keys is left,
    /// and a marker `[REDACTED:NAME]` that names one, where the name is
    /// words of capitals and digits joined by `_`. Each of `handed`, values
    /// shown to a person on purpose, is left where it stands alone, and an
    /// empty one is left out.
    ///
    /// # Errors
    ///
    /// An `InvalidRule` where a rule cannot be made, and a
    /// `TypeError` where a shape, a known value or a value handed is not
    /// one, or where a known value, its name or a value handed is not
    /// UTF-8.
    #[php(
        defaults(marker = MARKER, named_known = false),
        sensitive(known, handed)
    )]
    pub fn __construct(
        marker: String,
        keys: Option<&Keys>,
        shapes: Option<&ZendHashTable>,
        known: Option<&ZendHashTable>,
        named_known: bool,
        references: Option<&Keys>,
        handed: Option<&ZendHashTable>,
    ) -> PhpResult<Self> {
        let mut rules = serde_json::Map::new();
        rules.insert("marker".to_owned(), json!(marker));
        rules.insert("named_known".to_owned(), json!(named_known));
        if let Some(keys) = keys {
            rules.insert("keys".to_owned(), json!(keys.0));
        }
        if let Some(shapes) = shapes {
            let mut given = Vec::new();
            for shape in shapes.values() {
                let shape = shape
                    .extract::<ClassRef<Shape>>()
                    .ok_or_else(|| crate::failure::type_error("a shape was expected"))?;
                given.push(shape.rule.clone());
            }
            rules.insert("shapes".to_owned(), Value::Array(given));
        }
        // Each known value is lent to the bridge as a secret, with its name,
        // and the rules name it by its place: no value is written into them.
        let mut lent = Lent::default();
        let mut places = Vec::new();
        for (key, given) in known.into_iter().flat_map(ZendHashTable::iter) {
            // A list is every value of one name, and the key is that name
            // whatever it is: PHP keys an array by `7` where it is given the
            // name `'7'`.
            if let Some(values) = given.array() {
                let name = String::from_utf8(super::value::key_bytes(&key))
                    .map_err(|_| not_text("the name of a known value"))?;
                for value in values.values() {
                    if let Some(value) = known_value(value, "a known value")? {
                        places.push(lent.hand(Known::new(&value, Some(&name))));
                    }
                }
            } else if let Some(value) = known_value(given, "a known value")? {
                let name = match key {
                    ext_php_rs::types::ArrayKey::Long(_) => None,
                    name => Some(
                        String::from_utf8(super::value::key_bytes(&name))
                            .map_err(|_| not_text("the name of a known value"))?,
                    ),
                };
                places.push(lent.hand(Known::new(&value, name.as_deref())));
            }
        }
        rules.insert("known".to_owned(), json!(places));
        if let Some(references) = references {
            rules.insert("references".to_owned(), json!(references.0));
        }
        // A value handed is lent as a known one is, with no name.
        let mut handing = Vec::new();
        for given in handed.into_iter().flat_map(ZendHashTable::values) {
            if let Some(value) = known_value(given, "a value handed")? {
                handing.push(lent.hand(Known::new(&value, None)));
            }
        }
        rules.insert("handed".to_owned(), json!(handing));
        let rules = Value::Object(rules).to_string();
        let engine = bridge::Redactor::new(&rules, &lent.all()).map_err(invalid)?;
        Ok(Self { engine, marker })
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
    ) -> PhpResult<Binary<u8>> {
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
    pub fn taken(&self, text: BinarySlice<u8>) -> PhpResult<Vec<Secret>> {
        let text: &[u8] = text.into();
        let taken: Vec<String> = bridged::typed(self.engine.taken(&String::from_utf8_lossy(text)))?;
        Ok(taken
            .iter()
            .map(|value| Secret::made(value.as_bytes(), None))
            .collect())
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
    /// A `ValueError` for a longest line below zero, as PHP refuses an
    /// argument out of its range.
    #[php(defaults(longest_line = 65536))]
    pub fn stream(&self, longest_line: i64) -> PhpResult<Stream> {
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

/// The text of one known value, or nothing where it is empty. A string is
/// read where it is, so the value is copied only into the secret that
/// holds it.
///
/// # Errors
///
/// A `TypeError` where it is not UTF-8, or has no text.
fn known_value<'v>(value: &'v Zval, what: &str) -> PhpResult<Option<Cow<'v, [u8]>>> {
    let value = match php::bytes(value) {
        Some(bytes) => Cow::Borrowed(bytes),
        None => Cow::Owned(php::text(value)?),
    };
    if value.is_empty() {
        return Ok(None);
    }
    // The engine looks for text. Read lossily, a value that is not UTF-8
    // would be looked for as another value and never found, and the
    // credential would stay in every line, so such a value is refused.
    if std::str::from_utf8(&value).is_err() {
        return Err(not_text(what));
    }
    Ok(Some(value))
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
pub(super) fn text(engine: &bridge::Redactor, text: &str) -> PhpResult<(String, Fired)> {
    let Texted { text, report } = bridged::typed(engine.text(text))?;
    Ok((text, report))
}

/// That `what` is not UTF-8, which is all the engine's rules are made of.
pub(super) fn not_text(what: &str) -> PhpException {
    crate::failure::type_error(format!(
        "{what} is not UTF-8, which the engine's rules cannot look for"
    ))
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
) -> PhpResult<Vec<u8>> {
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
#[php(name = "Lunarlight\\Native\\Redact\\Stream")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable))]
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
        let fired: Fired = bridged::typed(self.engine.report())?;
        report.0.clear();
        report.add(&fired);
        Ok(())
    }
}
