//! A schema read: every keyword of every schema found, each held as what
//! a check asks of it, and every reference resolved.

use std::collections::BTreeSet;
use std::fmt;

use lunarlight_json::{Node, Options, Pointer, Value, parse};

use crate::error::{Bound, Error, Kind};
use crate::index::{Index, Place, Text, uri_of};
use crate::keyword::KEYWORDS;
use crate::limits::Limits;
use crate::model::{Constant, Preset};
use crate::number::{Decimal, MOST_DIVISOR_DIGITS};
use crate::regex::{Refused, Regex};
use crate::value::Json;

/// The types `type` names, each a bit of a set.
pub(crate) const TYPES: [(&str, u8); 7] = [
    ("null", 1),
    ("boolean", 2),
    ("object", 4),
    ("array", 8),
    ("number", 16),
    ("string", 32),
    ("integer", 64),
];

/// One schema, read.
pub(crate) enum Compiled {
    /// `true`, which every value meets, or `false`, which none does.
    Bool(bool),
    /// An object of keywords.
    Keywords(Box<Keywords>),
}

/// What each keyword of a schema asks, read once. A schema it names is
/// named by its place among them all.
#[derive(Default)]
pub(crate) struct Keywords {
    pub(crate) reference: Option<usize>,
    pub(crate) types: Option<u8>,
    pub(crate) constant: Option<Json>,
    pub(crate) enumeration: Option<Vec<Json>>,
    /// The strings of `enum`, which a string is looked up among at once.
    pub(crate) strings: BTreeSet<String>,
    pub(crate) multiple_of: Option<Decimal>,
    pub(crate) maximum: Option<Decimal>,
    pub(crate) exclusive_maximum: Option<Decimal>,
    pub(crate) minimum: Option<Decimal>,
    pub(crate) exclusive_minimum: Option<Decimal>,
    pub(crate) max_length: Option<u64>,
    pub(crate) min_length: Option<u64>,
    pub(crate) pattern: Option<Regex>,
    pub(crate) max_items: Option<u64>,
    pub(crate) min_items: Option<u64>,
    pub(crate) unique_items: bool,
    pub(crate) prefix_items: Vec<usize>,
    pub(crate) items: Option<usize>,
    pub(crate) contains: Option<usize>,
    pub(crate) min_contains: Option<u64>,
    pub(crate) max_contains: Option<u64>,
    pub(crate) max_properties: Option<u64>,
    pub(crate) min_properties: Option<u64>,
    pub(crate) required: Vec<String>,
    pub(crate) dependent_required: Vec<(String, Vec<String>)>,
    pub(crate) properties: Vec<(String, usize)>,
    /// The names of `properties`, which a member's key is looked up among
    /// at once.
    pub(crate) named: BTreeSet<String>,
    pub(crate) pattern_properties: Vec<(Regex, usize)>,
    pub(crate) additional_properties: Option<usize>,
    pub(crate) property_names: Option<usize>,
    pub(crate) dependent_schemas: Vec<(String, usize)>,
    pub(crate) all_of: Vec<usize>,
    pub(crate) any_of: Vec<usize>,
    pub(crate) one_of: Vec<usize>,
    pub(crate) not: Option<usize>,
    pub(crate) when: Option<usize>,
    pub(crate) then: Option<usize>,
    pub(crate) otherwise: Option<usize>,
    pub(crate) definitions: Vec<(String, usize)>,
    /// `contentSchema`, what a text holds as it is read, which asserts
    /// nothing.
    pub(crate) content: Option<usize>,
    pub(crate) title: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) format: Option<String>,
    /// What `default` says, as far as a type holds one.
    pub(crate) preset: Option<Preset>,
    /// Whether the keyword the caller marks a secret by says it is one.
    pub(crate) secret: bool,
    /// Every keyword it has, in the order they are written.
    pub(crate) present: Vec<&'static str>,
    /// The schemas it applies to the same value, which a cycle runs
    /// through, in the order they are written.
    pub(crate) in_place: Vec<usize>,
}

/// A schema, read from one document or several, every keyword of it taken
/// and every reference within the documents it was read from.
///
/// It holds nothing of the texts it was read from, so it is read once and
/// checks any number of values.
pub struct Schema {
    pub(crate) compiled: Vec<Compiled>,
    /// Where each schema is: its document and the JSON Pointer to it.
    pub(crate) places: Vec<(usize, Pointer)>,
    /// The name of each document, as the caller gave it.
    pub(crate) documents: Vec<String>,
    /// The schema that is each document's own value.
    pub(crate) roots: Vec<usize>,
    /// The document checked against.
    pub(crate) entry: usize,
    pub(crate) limits: Limits,
    /// Whether `format` asserts, as [`Schema::asserting_formats`] has it.
    pub(crate) formats: bool,
}

impl Schema {
    /// The schema `text` is, read within the default [`Limits`]. Its
    /// document is named `""`, so a `$ref` can name only a place within it.
    ///
    /// # Errors
    ///
    /// As [`Schema::read_all`] says.
    pub fn read(text: &str) -> Result<Self, Error> {
        Self::read_all("", &[("", text)], Limits::default())
    }

    /// The schema the document named `entry` is, read with every document
    /// of `documents`, each a name and its text, within `limits`.
    ///
    /// A name is a URI, or a path resolved against one of a scheme no
    /// other URI has, so `defs/Panel.json` names `../Code.json` as
    /// `Code.json`. A `$ref` resolves against the URI of its document, or
    /// of the nearest `$id` around it, to a document or a schema with an
    /// `$id`, and then by its fragment, a JSON Pointer or an `$anchor`.
    ///
    /// # Errors
    ///
    /// [`Error`] of the kind [`Kind::Json`] where a document is not JSON,
    /// [`Kind::TooLarge`] where it is longer than its bytes and
    /// [`Kind::TooDeep`] where it nests past its depth; [`Kind::Untaken`]
    /// where a schema anywhere in them uses a keyword not taken;
    /// [`Kind::Dialect`], [`Kind::Invalid`] and
    /// [`Kind::Pattern`] where one holds what it does not take;
    /// [`Kind::Remote`] where a `$ref` names a document not handed over, or
    /// `entry` is none of them; [`Kind::Unresolved`] where it names no
    /// schema within one; [`Kind::Duplicate`] where two documents or `$id`s
    /// name one URI, or an object has a key twice; [`Kind::Cycle`] where a
    /// schema reaches itself without reading into the value; and
    /// [`Kind::TooLarge`] where there are more documents, schemas,
    /// instructions of a pattern or digits of a `multipleOf` than the limits
    /// take, each bound naming which limit it passed. Each is the first
    /// found, in the order the documents are given and their text is
    /// written.
    pub fn read_all(
        entry: &str,
        documents: &[(&str, &str)],
        limits: Limits,
    ) -> Result<Self, Error> {
        Self::read_with(entry, documents, limits, None)
    }

    /// The schema the document named `entry` is, as
    /// [`read_all`](Self::read_all) reads it, with `secret` the keyword its
    /// caller marks a secret by, such as `x-secret`.
    ///
    /// The keyword is taken beside the others, says `true` or `false`, and
    /// asserts nothing of a value. The [`model`](Self::model) of the schema
    /// has what is so marked as a [`Type::Secret`](crate::Type::Secret), for a
    /// generator to write so that nothing prints it.
    ///
    /// ```
    /// use lunarlight_schema::{Limits, Schema, Type};
    ///
    /// let text = r#"{"type": "string", "x-secret": true}"#;
    /// assert!(Schema::read(text).is_err());
    /// let schema = Schema::read_marking("", &[("", text)], Limits::new(), "x-secret")?;
    /// assert!(matches!(schema.model()?.entry(), Type::Secret(_)));
    /// # Ok::<(), lunarlight_schema::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// As [`read_all`](Self::read_all), and [`Kind::Invalid`] where `secret`
    /// says neither `true` nor `false`: what is meant by another value is
    /// not guessed, as a secret taken for none is printed.
    pub fn read_marking(
        entry: &str,
        documents: &[(&str, &str)],
        limits: Limits,
        secret: &str,
    ) -> Result<Self, Error> {
        Self::read_with(entry, documents, limits, Some(secret))
    }

    /// The schema the document named `entry` is, a secret marked by
    /// `secret` where it names a keyword.
    fn read_with(
        entry: &str,
        documents: &[(&str, &str)],
        limits: Limits,
        secret: Option<&str>,
    ) -> Result<Self, Error> {
        if let Some((name, _)) = documents.get(limits.most_documents()) {
            let past = Kind::TooLarge {
                what: Bound::Documents,
                limit: limits.most_documents(),
            };
            return Err(Error::new(past, name, "", None));
        }
        let options = Options::new().limits(limits.json());
        let mut texts = Vec::with_capacity(documents.len());
        for (name, text) in documents {
            let document =
                parse(text, &options).map_err(|error| Error::json(Some(*name), &error))?;
            texts.push(Text {
                name,
                uri: uri_of(name),
                document,
            });
        }
        let Some(first) = documents.iter().position(|(name, _)| *name == entry) else {
            return Err(Error::new(Kind::Remote, entry, "", None));
        };
        let index = Index::new(&texts, limits, secret)?;
        let mut compiled = Vec::with_capacity(index.places.len());
        for place in &index.places {
            compiled.push(read_schema(&index, place)?);
        }
        let places: Vec<(usize, Pointer)> = index
            .places
            .iter()
            .map(|place| (place.document, place.pointer.clone()))
            .collect();
        let schema = Self {
            compiled,
            places,
            documents: documents
                .iter()
                .map(|(name, _)| (*name).to_owned())
                .collect(),
            entry: index.roots.get(first).copied().unwrap_or(0),
            roots: index.roots.clone(),
            limits,
            formats: false,
        };
        schema.acyclic()?;
        Ok(schema)
    }

    /// The limits it was read within, which a check is held to too.
    #[must_use]
    pub const fn limits(&self) -> Limits {
        self.limits
    }

    /// The same schema, with `format` read as an assertion: a string of one
    /// of the [`FORMATS`](crate::FORMATS) that is not of it is off, by the
    /// keyword `format`, as the format-assertion vocabulary of 2020-12 has
    /// it. A format of any other name still asserts nothing.
    ///
    /// ```
    /// use lunarlight_schema::Schema;
    ///
    /// let schema = Schema::read(r#"{"format": "date-time"}"#)?;
    /// assert!(schema.check(r#""yesterday""#)?.is_none());
    ///
    /// let asserting = schema.asserting_formats();
    /// let failure = asserting.check(r#""yesterday""#)?.expect("not a date-time");
    /// assert_eq!(failure.keyword(), "format");
    /// assert!(asserting.check(r#""2026-12-15T09:30:00Z""#)?.is_none());
    /// # Ok::<(), lunarlight_schema::Error>(())
    /// ```
    #[must_use]
    pub const fn asserting_formats(mut self) -> Self {
        self.formats = true;
        self
    }

    /// Whether `format` asserts, as [`Schema::asserting_formats`] has it.
    #[must_use]
    pub const fn asserts_formats(&self) -> bool {
        self.formats
    }

    /// An error of `kind` at the schema `id`, about `keyword`, at the
    /// keyword's place where it names one.
    pub(crate) fn error(&self, kind: Kind, id: usize, keyword: Option<&str>) -> Error {
        let (document, at) = self
            .places
            .get(id)
            .map_or((0, Pointer::root()), |(document, at)| {
                (*document, at.clone())
            });
        let name = self.documents.get(document).map_or("", String::as_str);
        let at = match keyword {
            Some(keyword) => at.child(keyword),
            None => at,
        };
        Error::new(kind, name, &at.to_string(), keyword)
    }

    /// The keywords of the schema `id`, where it is an object.
    pub(crate) fn keywords(&self, id: usize) -> Option<&Keywords> {
        match self.compiled.get(id) {
            Some(Compiled::Keywords(keywords)) => Some(keywords),
            _ => None,
        }
    }

    /// Refuses a schema that reaches itself through the schemas each
    /// applies to the same value, at the first that is reached again, in
    /// the order a walk from each schema in turn reaches them.
    fn acyclic(&self) -> Result<(), Error> {
        const UNSEEN: u8 = 0;
        const OPEN: u8 = 1;
        const DONE: u8 = 2;
        let mut state = vec![UNSEEN; self.compiled.len()];
        for start in 0..self.compiled.len() {
            if state.get(start) != Some(&UNSEEN) {
                continue;
            }
            let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
            if let Some(mark) = state.get_mut(start) {
                *mark = OPEN;
            }
            while let Some((id, next)) = stack.last_mut() {
                let edges = self
                    .keywords(*id)
                    .map_or(&[][..], |keywords| &keywords.in_place);
                let Some(&to) = edges.get(*next) else {
                    if let Some(mark) = state.get_mut(*id) {
                        *mark = DONE;
                    }
                    stack.pop();
                    continue;
                };
                *next = next.saturating_add(1);
                match state.get(to) {
                    Some(&OPEN) => return Err(self.error(Kind::Cycle, to, None)),
                    Some(&UNSEEN) => {
                        if let Some(mark) = state.get_mut(to) {
                            *mark = OPEN;
                        }
                        stack.push((to, 0));
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
}

/// How many schemas it holds and how many documents they were read from,
/// and not what they say.
impl fmt::Debug for Schema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Schema")
            .field("documents", &self.documents.len())
            .field("schemas", &self.compiled.len())
            .finish_non_exhaustive()
    }
}

/// The schema at `place` of `index`, read.
fn read_schema(index: &Index<'_, '_>, place: &Place<'_>) -> Result<Compiled, Error> {
    let object = match place.node.value() {
        Value::Object(object) => object,
        // The index places an object or a boolean alone.
        value => return Ok(Compiled::Bool(!matches!(value, Value::Bool(false)))),
    };
    let mut reader = Reader {
        index,
        document: place.document,
        base: &place.base,
        pointer: &place.pointer,
        keywords: Keywords::default(),
    };
    for member in object.members() {
        reader.member(member)?;
    }
    Ok(Compiled::Keywords(Box::new(reader.keywords)))
}

/// What the `default` `node` says, as far as a type holds one.
fn preset(node: Node<'_>) -> Preset {
    match node.value() {
        Value::Null => Preset::Constant(Constant::Null),
        Value::Bool(one) => Preset::Constant(Constant::Bool(one)),
        Value::Number(written) => Preset::Constant(Constant::Number(written.to_owned())),
        Value::String(text) => Preset::Constant(Constant::String(text.to_owned())),
        Value::Array(array) if array.is_empty() => Preset::EmptyList,
        Value::Object(_) if node.children().next().is_none() => Preset::EmptyMap,
        Value::Array(_) | Value::Object(_) => Preset::Other,
    }
}

/// What reads the keywords of one schema.
struct Reader<'i, 'd, 't> {
    index: &'i Index<'d, 't>,
    document: usize,
    base: &'i str,
    pointer: &'i Pointer,
    keywords: Keywords,
}

impl Reader<'_, '_, '_> {
    /// An error of `kind` at the keyword `key`, or at what is named `name`
    /// within it.
    fn error(&self, kind: Kind, key: &str, name: Option<&str>) -> Error {
        let mut at = self.pointer.clone().child(key);
        if let Some(name) = name {
            at = at.child(name);
        }
        self.index.error(kind, self.document, &at, Some(key))
    }

    /// The schema `node` is, which the index found.
    fn schema(&self, key: &str, node: Node<'_>) -> Result<usize, Error> {
        self.index
            .schema_at(self.document, node)
            .ok_or_else(|| self.error(Kind::Invalid, key, None))
    }

    /// Each schema of the list or object `node`, with its name or index.
    fn schemas(&self, key: &str, node: Node<'_>) -> Result<Vec<(String, usize)>, Error> {
        node.children()
            .enumerate()
            .map(|(at, child)| {
                let name = child
                    .key()
                    .map_or_else(|| at.to_string(), |key| key.name().to_owned());
                Ok((name, self.schema(key, child)?))
            })
            .collect()
    }

    /// The number `node` is.
    fn number(&self, key: &str, node: Node<'_>) -> Result<Decimal, Error> {
        match node.value() {
            Value::Number(written) => Decimal::read(written),
            _ => None,
        }
        .ok_or_else(|| self.error(Kind::Invalid, key, None))
    }

    /// The whole number not below zero `node` is.
    fn count(&self, key: &str, node: Node<'_>) -> Result<u64, Error> {
        self.number(key, node)?
            .count()
            .ok_or_else(|| self.error(Kind::Invalid, key, None))
    }

    /// The strings the array `node` holds.
    fn strings(&self, key: &str, node: Node<'_>) -> Result<Vec<String>, Error> {
        let Value::Array(array) = node.value() else {
            return Err(self.error(Kind::Invalid, key, None));
        };
        array
            .items()
            .map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| self.error(Kind::Invalid, key, None))
            })
            .collect()
    }

    /// `pattern`, compiled.
    fn regex(&self, key: &str, name: Option<&str>, pattern: &str) -> Result<Regex, Error> {
        Regex::new(pattern, self.index.limits().most_pattern()).map_err(|refused| {
            let kind = match refused {
                Refused::Pattern => Kind::Pattern,
                Refused::TooLarge => Kind::TooLarge {
                    what: Bound::Pattern,
                    limit: self.index.limits().most_pattern(),
                },
            };
            self.error(kind, key, name)
        })
    }

    /// The member `member` read into what it asks: a keyword that asserts
    /// something of a value, one that applies subschemas, or an annotation.
    fn member(&mut self, member: Node<'_>) -> Result<(), Error> {
        let key = member.name();
        if self.index.secret() == Some(key) {
            let Value::Bool(secret) = member.value() else {
                return Err(self.error(Kind::Invalid, key, None));
            };
            self.keywords.secret = secret;
        }
        if let Some(known) = KEYWORDS.iter().find(|known| **known == key) {
            self.keywords.present.push(*known);
        }
        let words = || member.as_str().map(str::to_owned);
        match key {
            "title" => self.keywords.title = words(),
            "description" => self.keywords.description = words(),
            "format" => self.keywords.format = words(),
            "default" => self.keywords.preset = Some(preset(member)),
            _ => {
                self.assertion(key, member)?;
                self.applicator(key, member)?;
            }
        }
        Ok(())
    }

    /// The member `member` read where `key` is a keyword that asserts
    /// something of a value; nothing where it is another.
    fn assertion(&mut self, key: &str, member: Node<'_>) -> Result<(), Error> {
        let invalid = || self.error(Kind::Invalid, key, None);
        match key {
            "type" => self.keywords.types = Some(self.types(member)?),
            "const" => self.keywords.constant = Some(Json::of(member)),
            "enum" => {
                let Value::Array(array) = member.value() else {
                    return Err(invalid());
                };
                self.keywords.strings = array
                    .items()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect();
                self.keywords.enumeration = Some(array.items().map(Json::of).collect());
            }
            "multipleOf" => {
                let divisor = self.number(key, member)?;
                if divisor.is_zero() || divisor.is_negative() {
                    return Err(invalid());
                }
                if divisor.precision() > MOST_DIVISOR_DIGITS {
                    let past = Kind::TooLarge {
                        what: Bound::Digits,
                        limit: MOST_DIVISOR_DIGITS,
                    };
                    return Err(self.error(past, key, None));
                }
                self.keywords.multiple_of = Some(divisor);
            }
            "maximum" => self.keywords.maximum = Some(self.number(key, member)?),
            "exclusiveMaximum" => self.keywords.exclusive_maximum = Some(self.number(key, member)?),
            "minimum" => self.keywords.minimum = Some(self.number(key, member)?),
            "exclusiveMinimum" => self.keywords.exclusive_minimum = Some(self.number(key, member)?),
            "maxLength" => self.keywords.max_length = Some(self.count(key, member)?),
            "minLength" => self.keywords.min_length = Some(self.count(key, member)?),
            "maxItems" => self.keywords.max_items = Some(self.count(key, member)?),
            "minItems" => self.keywords.min_items = Some(self.count(key, member)?),
            "maxContains" => self.keywords.max_contains = Some(self.count(key, member)?),
            "minContains" => self.keywords.min_contains = Some(self.count(key, member)?),
            "maxProperties" => self.keywords.max_properties = Some(self.count(key, member)?),
            "minProperties" => self.keywords.min_properties = Some(self.count(key, member)?),
            "pattern" => {
                let pattern = member.as_str().ok_or_else(invalid)?;
                self.keywords.pattern = Some(self.regex(key, None, pattern)?);
            }
            "uniqueItems" => {
                let Value::Bool(unique) = member.value() else {
                    return Err(invalid());
                };
                self.keywords.unique_items = unique;
            }
            "required" => self.keywords.required = self.strings(key, member)?,
            "dependentRequired" => {
                let Value::Object(object) = member.value() else {
                    return Err(invalid());
                };
                for named in object.members() {
                    let needs = self.strings(key, named)?;
                    self.keywords
                        .dependent_required
                        .push((named.name().to_owned(), needs));
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// The member `member` read where `key` is a keyword that applies
    /// subschemas, or refers to one; nothing where it is another.
    fn applicator(&mut self, key: &str, member: Node<'_>) -> Result<(), Error> {
        let invalid = || self.error(Kind::Invalid, key, None);
        match key {
            "$ref" => {
                let reference = member.as_str().ok_or_else(invalid)?;
                let id = self
                    .index
                    .reference(self.base, reference)
                    .map_err(|kind| self.error(kind, key, None))?;
                self.keywords.reference = Some(id);
                self.keywords.in_place.push(id);
            }
            "prefixItems" => {
                self.keywords.prefix_items = self
                    .schemas(key, member)?
                    .into_iter()
                    .map(|(_, id)| id)
                    .collect();
            }
            "items" => self.keywords.items = Some(self.schema(key, member)?),
            "contains" => self.keywords.contains = Some(self.schema(key, member)?),
            "properties" => {
                self.keywords.properties = self.schemas(key, member)?;
                self.keywords.named = self
                    .keywords
                    .properties
                    .iter()
                    .map(|(name, _)| name.clone())
                    .collect();
            }
            "patternProperties" => {
                for (name, id) in self.schemas(key, member)? {
                    let regex = self.regex(key, Some(&name), &name)?;
                    self.keywords.pattern_properties.push((regex, id));
                }
            }
            "additionalProperties" => {
                self.keywords.additional_properties = Some(self.schema(key, member)?);
            }
            "propertyNames" => self.keywords.property_names = Some(self.schema(key, member)?),
            "dependentSchemas" => {
                self.keywords.dependent_schemas = self.schemas(key, member)?;
                let ids: Vec<usize> = self
                    .keywords
                    .dependent_schemas
                    .iter()
                    .map(|(_, id)| *id)
                    .collect();
                self.keywords.in_place.extend(ids);
            }
            "allOf" | "anyOf" | "oneOf" => {
                let ids: Vec<usize> = self
                    .schemas(key, member)?
                    .into_iter()
                    .map(|(_, id)| id)
                    .collect();
                self.keywords.in_place.extend(&ids);
                match key {
                    "allOf" => self.keywords.all_of = ids,
                    "anyOf" => self.keywords.any_of = ids,
                    _ => self.keywords.one_of = ids,
                }
            }
            "not" | "if" | "then" | "else" => {
                let id = self.schema(key, member)?;
                self.keywords.in_place.push(id);
                match key {
                    "not" => self.keywords.not = Some(id),
                    "if" => self.keywords.when = Some(id),
                    "then" => self.keywords.then = Some(id),
                    _ => self.keywords.otherwise = Some(id),
                }
            }
            "$defs" => self.keywords.definitions = self.schemas(key, member)?,
            "contentSchema" => self.keywords.content = Some(self.schema(key, member)?),
            _ => {}
        }
        Ok(())
    }

    /// The set of types `type` names, as one name or a list of them.
    fn types(&self, member: Node<'_>) -> Result<u8, Error> {
        let bit = |name: &str| {
            TYPES
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, bit)| *bit)
        };
        let invalid = || self.error(Kind::Invalid, "type", None);
        match member.value() {
            Value::String(name) => bit(name).ok_or_else(invalid),
            Value::Array(array) if !array.is_empty() => {
                array.items().try_fold(0_u8, |set, item| {
                    let one = item.as_str().and_then(bit).ok_or_else(invalid)?;
                    Ok(set | one)
                })
            }
            _ => Err(invalid()),
        }
    }
}

#[cfg(test)]
mod tests;
