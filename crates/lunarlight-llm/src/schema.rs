//! The JSON Schema an answer is held to: a subset every provider takes in
//! its strict mode, checked before it is sent, and an answer checked
//! against it after.
//!
//! Each provider holds a model to a schema in a dialect of its own. `OpenAI`'s
//! strict mode wants every property required and `additionalProperties`
//! set to `false` on every object, an object at the root and no more than
//! ten levels of objects; Anthropic's and Bedrock's refuse a recursive
//! schema, `oneOf`, numeric and length bounds, and more than 16 unions;
//! Gemini reads `responseJsonSchema` and leaves out what it cannot enforce.
//! A schema written for one is refused by the next, at the cost of a
//! request. So a [`Schema`] is held to the part they share before anything
//! is sent, and a schema that leaves it is refused by its place and its
//! keyword.
//!
//! The subset:
//!
//! - A schema is an object with exactly one of `type`, `anyOf` or `$ref`,
//!   and may have `description` and `title`.
//! - `type` is one of `object`, `array`, `string`, `number`, `integer`,
//!   `boolean` and `null`, or a pair of one of them and `null`, as
//!   `["string", "null"]` makes a value that may be left empty.
//! - An object has `properties`, `required`, which lists every property
//!   once, and `additionalProperties`, which is `false`. An array has
//!   `items`, one schema. A string may have `enum`, a list of different
//!   strings, and of `null` where its type allows it.
//! - `anyOf` is a list of schemas, one of which an answer meets. `$ref` is
//!   `#/$defs/<name>`, a schema the root's `$defs` names, and a schema that
//!   is reached from itself is refused.
//! - The root is an object. At most [`MOST_NESTING`] objects are within
//!   each other, [`MOST_SCHEMA_DEPTH`] schemas, a reference followed, at
//!   most [`MOST_PROPERTIES`] properties are written, [`MOST_UNIONS`] types
//!   that are an `anyOf` or a pair with `null`, and [`MOST_ENUM`] values of
//!   an `enum` in all, and a value is checked against at most
//!   [`MOST_TRIALS`] of the schemas its unions offer.
//!
//! Formats, patterns and bounds on numbers, lengths and items are not in
//! it: each provider enforces another part of them, or none, and a schema
//! a model is held to by one provider and not by the next answers
//! differently by where it is sent.
//!
//! An answer is checked against the schema by `lunarlight-schema`, as JSON
//! Schema reads it, so a model that a provider holds less strictly, as a
//! chat-completions server may, is still held to it: a `type` and an
//! `enum` both hold, so a value of `null` meets an `enum` only where the
//! `enum` lists it. A `$ref` names what that reader resolves it to, its
//! percent-escapes read, so the walk bounds the schema the answer is
//! checked against. The place an answer is off is named in the answer,
//! made of the schema's property names and the indexes of arrays alone.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use lunarlight_http::percent::decode_text;
use lunarlight_json::{Pointer, Step};
use lunarlight_schema::Failure;
use serde_json::{Map, Value};

use crate::error::{InferError, Kind};

/// The name a schema is sent under where the caller gives none.
pub const DEFAULT_NAME: &str = "answer";

/// The longest name a schema may have: `OpenAI` takes no longer.
pub const MOST_NAME: usize = 64;

/// The most objects within each other, the root among them: `OpenAI`'s
/// strict mode takes no more.
pub const MOST_NESTING: usize = 10;

/// The most schemas within each other, each reference followed counted
/// with the schema it names. It bounds how deep a walk over a schema, and
/// over an answer checked against it, recurses; how long a check takes is
/// bounded by [`MOST_TRIALS`] and the steps the
/// [`Limits`](crate::Limits) take.
pub const MOST_SCHEMA_DEPTH: usize = 32;

/// The most properties written in a schema, in all its objects: `OpenAI`'s
/// strict mode takes no more.
pub const MOST_PROPERTIES: usize = 5_000;

/// The most unions in a schema, each `anyOf` and each type that is a pair
/// with `null`: Anthropic and Bedrock take no more.
pub const MOST_UNIONS: usize = 16;

/// The most values of every `enum` in a schema together: `OpenAI`'s strict
/// mode takes no more.
pub const MOST_ENUM: usize = 1_000;

/// The most schemas one value of an answer may be checked against, each
/// member of each union tried, through every reference. [`MOST_UNIONS`]
/// counts a union once wherever it is used, so unions that name each
/// other through `$defs` would try a value against the product of their
/// widths, and a check would take longer than any answer is worth.
pub const MOST_TRIALS: usize = 256;

/// The most steps a check takes by default. A check takes a step for each
/// schema applied to a value of the answer; for each name of the schema
/// looked up in an object of the answer, and each name of the answer
/// looked up among the schema's, a step for each character of the name;
/// for a string looked up in an `enum`, a step for each of its characters;
/// and for any other value held to an `enum`, a step for each value it is
/// compared with; each lookup at least one step. An answer as long as is
/// read, against a schema of a few unions, takes fewer.
pub const STEPS: usize = 1 << 22;

/// Where a reference may point: a schema the root names under `$defs`.
const DEFS: &str = "#/$defs/";

/// A JSON Schema within the subset every provider takes, and the name it is
/// sent under.
///
/// It is read for checking once, when it is made, and every answer is
/// checked against what was read.
#[derive(Clone)]
pub struct Schema {
    value: Value,
    canonical: String,
    name: String,
    /// The schema as the checker read it, for checks of at most
    /// [`STEPS`]: shared by every clone, since it never changes.
    checker: Arc<lunarlight_schema::Schema>,
}

impl fmt::Debug for Schema {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Schema")
            .field("value", &self.value)
            .field("canonical", &self.canonical)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// Two schemas are one where they are written alike and named alike: what
/// the checker read follows from what is written.
impl PartialEq for Schema {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value && self.name == other.name
    }
}

impl Eq for Schema {}

impl Schema {
    /// `value` as a schema, named [`DEFAULT_NAME`].
    ///
    /// ```
    /// use lunarlight_llm::Schema;
    /// use serde_json::json;
    ///
    /// let schema = Schema::new(json!({
    ///     "type": "object",
    ///     "properties": { "priority": { "type": "string", "enum": ["high", "low"] } },
    ///     "required": ["priority"],
    ///     "additionalProperties": false
    /// }))?;
    /// assert!(schema.check(&json!({ "priority": "low" })).is_ok());
    /// assert_eq!(schema.check(&json!({ "priority": "soon" })).unwrap_err().at(), Some("/priority"));
    /// # Ok::<(), lunarlight_llm::InferError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadSchema`] where it is outside the subset, naming the place
    /// of the schema that is and the keyword there.
    pub fn new(value: Value) -> Result<Self, InferError> {
        Walk::over(&value)?;
        let written = value.to_string();
        // The subset holds no number and no key twice, and a schema within
        // its depth nests no deeper than the reader goes, so every schema
        // it takes has a canonical form.
        let limits = lunarlight_json::Limits::default()
            .bytes(written.len())
            .depth(crate::api::MOST_DEPTH_SET);
        let canonical =
            lunarlight_json::parse(&written, &lunarlight_json::Options::new().limits(limits))
                .and_then(|document| document.canonical(lunarlight_json::Integers::Rounded))
                .map_err(|_| refused(&Pointer::root(), "type"))?;
        // What the walk took, the reader an answer is checked by takes; one
        // it refused would be refused at the root, by the references the
        // walk follows its own way.
        let checker = checker(&written, STEPS).map_err(|_| refused(&Pointer::root(), "$ref"))?;
        Ok(Self {
            value,
            canonical,
            name: DEFAULT_NAME.to_owned(),
            checker: Arc::new(checker),
        })
    }

    /// The same schema, sent under `name`, which a provider shows the model
    /// and an error of the provider names.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where it is not 1 to [`MOST_NAME`] ASCII letters,
    /// digits, `_` and `-`.
    pub fn named(self, name: &str) -> Result<Self, InferError> {
        let fits = (1..=MOST_NAME).contains(&name.len())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
        if !fits {
            return Err(InferError::new(Kind::BadName));
        }
        Ok(Self {
            name: name.to_owned(),
            ..self
        })
    }

    /// The schema, as it was handed over.
    #[must_use]
    pub const fn value(&self) -> &Value {
        &self.value
    }

    /// The schema as RFC 8785 writes it, its keys in order: the text a
    /// model is told and Bedrock is sent, the same bytes in every build and
    /// every language.
    #[must_use]
    pub fn canonical(&self) -> &str {
        &self.canonical
    }

    /// The name it is sent under.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether `answer` meets the schema.
    ///
    /// # Errors
    ///
    /// [`Kind::OffSchema`] where it does not, naming the first place in the
    /// answer that does not, as a JSON Pointer, and the keyword it does not
    /// meet: `type`, `enum`, `required`, `additionalProperties` or `anyOf`.
    /// The place is made of the schema's property names and the indexes of
    /// arrays, never of a key the answer wrote: a property the schema does
    /// not name is refused at the object that holds it. [`Kind::TooCostly`]
    /// where the check takes more than [`STEPS`].
    pub fn check(&self, answer: &Value) -> Result<(), InferError> {
        self.check_within(answer, STEPS)
    }

    /// Whether `answer` meets the schema, checked in at most `steps`: by
    /// what was read when the schema was made, or, for a check held to
    /// other work, by the schema read again within it.
    pub(crate) fn check_within(&self, answer: &Value, steps: usize) -> Result<(), InferError> {
        let text = answer.to_string();
        let other;
        let checker = if steps == STEPS {
            &*self.checker
        } else {
            other = checker(&self.value.to_string(), steps)
                .map_err(|_| refused(&Pointer::root(), "$ref"))?;
            &other
        };
        match checker.check(&text) {
            Ok(None) => Ok(()),
            Ok(Some(failure)) => Err(self.missed(&text, &failure)),
            // The answer is JSON, and the schema is within the subset, so a
            // check stops short only for the work it was given.
            Err(_) => Err(InferError::new(Kind::TooCostly)),
        }
    }

    /// Where `text`, an answer written out, is off the schema as `failure`
    /// says: the place in the answer, made of the schema's property names
    /// and the indexes of arrays, and the keyword it does not meet.
    fn missed(&self, text: &str, failure: &Failure) -> InferError {
        let off = |at: Pointer, keyword: &str| {
            InferError::new(Kind::OffSchema).placed(at.to_string(), keyword)
        };
        let limits = lunarlight_json::Limits::default()
            .bytes(text.len())
            .depth(lunarlight_schema::Limits::MOST_DEPTH);
        // The checker read the same text within the same bounds, so the
        // value it names by its bytes is there.
        let document =
            lunarlight_json::parse(text, &lunarlight_json::Options::new().limits(limits));
        let found = document
            .as_ref()
            .ok()
            .and_then(|document| document.nodes().find(|node| node.span() == failure.span()));
        found.map_or(off(Pointer::root(), failure.keyword()), |node| {
            self.missed_at(&node, failure, off)
        })
    }

    /// Where `node`, the value of an answer `failure` names, is off the
    /// schema, told as `off` tells it.
    fn missed_at(
        &self,
        node: &lunarlight_json::Node<'_>,
        failure: &Failure,
        off: impl Fn(Pointer, &str) -> InferError,
    ) -> InferError {
        match failure.keyword() {
            // `additionalProperties: false` is the schema no value meets,
            // applied to each member the schema does not name. That member
            // is refused at the object that holds it, never by its key: the
            // key is what the model wrote, and may be anything, as long as
            // anything, so it is never part of a place an error names.
            "false" => off(
                node.parent()
                    .map_or_else(Pointer::root, |object| object.pointer()),
                "additionalProperties",
            ),
            // A property that is missing is named where it would be: the
            // first its object's `required` lists, in the order the schema
            // writes it, that the answer does not hold. The list keeps that
            // order, where the properties are held sorted by their names.
            "required" => {
                let object = failure
                    .at()
                    .strip_suffix("/required")
                    .and_then(|at| self.value.pointer(at));
                let missing = object
                    .and_then(|object| object.get("required"))
                    .and_then(Value::as_array)
                    .and_then(|required| {
                        required
                            .iter()
                            .filter_map(Value::as_str)
                            .find(|name| node.get(Step::Key(name)).is_none())
                    });
                let at = missing.map_or_else(|| node.pointer(), |name| node.pointer().child(name));
                off(at, "required")
            }
            keyword => off(node.pointer(), keyword),
        }
    }
}

/// The schema `written`, read by `lunarlight-schema` to check answers
/// against, each check doing at most `steps` of work. The walk has bounded
/// how many schemas it holds and how deep they nest, so the reader is held
/// to no fewer. An answer is checked whatever its length: it is a value
/// held already, and one a provider wrote was read within the caller's
/// bounds before it is checked.
fn checker(
    written: &str,
    steps: usize,
) -> Result<lunarlight_schema::Schema, lunarlight_schema::Error> {
    let limits = lunarlight_schema::Limits::new()
        .bytes(usize::MAX)
        .depth(lunarlight_schema::Limits::MOST_DEPTH)
        .schemas(usize::MAX)
        .work(u64::try_from(steps).unwrap_or(u64::MAX));
    lunarlight_schema::Schema::read_all("", &[("", written)], limits)
}

/// A schema refused at `at` for its `keyword`.
fn refused(at: &Pointer, keyword: &str) -> InferError {
    InferError::new(Kind::BadSchema).placed(at.to_string(), keyword)
}

/// What a schema's `type` says: the type, and whether `null` is allowed
/// beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Typed<'s> {
    base: &'s str,
    nullable: bool,
}

/// The types a schema may name.
const TYPES: [&str; 7] = [
    "object", "array", "string", "number", "integer", "boolean", "null",
];

/// `name`, where it is one of the types a schema may name.
fn known(name: &Value) -> Option<&str> {
    name.as_str().filter(|name| TYPES.contains(name))
}

/// What `value`, a schema's `type`, says, where it is in the subset: one of
/// the types, or a pair of one of them and `null`.
fn typed(value: &Value) -> Option<Typed<'_>> {
    match value {
        Value::Array(pair) => match pair.as_slice() {
            [one, two] => {
                let (one, two) = (known(one)?, known(two)?);
                let base = match (one, two) {
                    ("null", "null") => return None,
                    ("null", base) | (base, "null") => base,
                    _ => return None,
                };
                Some(Typed {
                    base,
                    nullable: true,
                })
            }
            _ => None,
        },
        single => known(single).map(|base| Typed {
            base,
            nullable: base == "null",
        }),
    }
}

/// How tall a schema is, its references followed: in schemas, and in
/// objects; and the most schemas a value below it is checked against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Height {
    schemas: usize,
    objects: usize,
    trials: usize,
}

impl Height {
    /// The height of a schema that holds schemas of `below`, against which
    /// a value is tried once.
    fn above(below: Self, object: bool) -> Self {
        Self {
            schemas: below.schemas.saturating_add(1),
            objects: below.objects.saturating_add(usize::from(object)),
            trials: below.trials.max(1),
        }
    }

    /// The taller of the two, in each measure.
    fn max(self, other: Self) -> Self {
        Self {
            schemas: self.schemas.max(other.schemas),
            objects: self.objects.max(other.objects),
            trials: self.trials.max(other.trials),
        }
    }
}

/// One walk over a schema, as it is written, each schema `$defs` names
/// walked once.
struct Walk<'s> {
    defs: Option<&'s Map<String, Value>>,
    /// The height of each schema of `$defs` that has been walked.
    heights: BTreeMap<&'s str, Height>,
    /// The references being followed, outermost first.
    following: Vec<&'s str>,
    properties: usize,
    unions: usize,
    enums: usize,
}

impl<'s> Walk<'s> {
    /// Walks `schema` whole, the root's rules first.
    fn over(schema: &'s Value) -> Result<(), InferError> {
        let root = Pointer::root();
        let Value::Object(map) = schema else {
            return Err(refused(&root, "type"));
        };
        if map.get("type").and_then(Value::as_str) != Some("object") {
            return Err(refused(&root, "type"));
        }
        let defs = match map.get("$defs") {
            None => None,
            Some(Value::Object(defs)) => Some(defs),
            Some(_) => return Err(refused(&root, "$defs")),
        };
        let mut walk = Walk {
            defs,
            heights: BTreeMap::new(),
            following: Vec::new(),
            properties: 0,
            unions: 0,
            enums: 0,
        };
        walk.node(schema, &root, Height::default())?;
        for (name, def) in defs.into_iter().flatten() {
            if !walk.heights.contains_key(name.as_str()) {
                walk.def(name, def, Height::default())?;
            }
        }
        Ok(())
    }

    /// Walks the schema `$defs` names `name`, once, first reached below
    /// `outer`, and gives its height. Its height is its own, wherever it is
    /// reached; the walk below `outer` bounds how deep the walk itself goes.
    fn def(&mut self, name: &'s str, def: &'s Value, outer: Height) -> Result<Height, InferError> {
        let at = Pointer::root().child("$defs").child(name);
        if name.contains(['/', '~']) {
            return Err(refused(&at, "$defs"));
        }
        self.following.push(name);
        let height = self.node(def, &at, outer)?;
        self.following.pop();
        self.heights.insert(name, height);
        Ok(height)
    }

    /// Walks `schema`, written at `at` below `outer`, the schemas and the
    /// objects it is within, and gives its height.
    fn node(
        &mut self,
        schema: &'s Value,
        at: &Pointer,
        outer: Height,
    ) -> Result<Height, InferError> {
        let Value::Object(map) = schema else {
            return Err(refused(at, "type"));
        };
        let root = at.is_root();
        let mut forms = Vec::new();
        for (keyword, value) in map {
            match keyword.as_str() {
                "description" | "title" if value.is_string() => {}
                "$defs" if root => {}
                "$ref" | "anyOf" | "type" => forms.push(keyword.as_str()),
                "properties" | "required" | "additionalProperties" | "items" | "enum" => {}
                other => return Err(refused(at, other)),
            }
        }
        let form = match forms.as_slice() {
            [form] => *form,
            [] => return Err(refused(at, "type")),
            [_, second, ..] => return Err(refused(at, second)),
        };
        // Refused on the way down, so the walk never goes deeper than the
        // bound, however the schema is written.
        if outer.schemas >= MOST_SCHEMA_DEPTH {
            return Err(refused(at, form));
        }
        match form {
            "$ref" => self.reference(map, at, outer),
            "anyOf" => self.union(map, at, outer),
            _ => self.typed(map, at, outer),
        }
    }

    /// The keywords of `map` beside its form that no schema of that form
    /// may have.
    fn only(map: &Map<String, Value>, at: &Pointer, allowed: &[&str]) -> Result<(), InferError> {
        let structural = [
            "properties",
            "required",
            "additionalProperties",
            "items",
            "enum",
        ];
        match map
            .keys()
            .find(|key| structural.contains(&key.as_str()) && !allowed.contains(&key.as_str()))
        {
            Some(key) => Err(refused(at, key)),
            None => Ok(()),
        }
    }

    /// A schema that is a reference to one of `$defs`.
    fn reference(
        &mut self,
        map: &'s Map<String, Value>,
        at: &Pointer,
        outer: Height,
    ) -> Result<Height, InferError> {
        Self::only(map, at, &[])?;
        // The name is read as the checker reads a fragment, its
        // percent-escapes decoded, so both follow a reference to one schema.
        let named = map
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|target| target.strip_prefix(DEFS))
            .and_then(|name| decode_text(name).ok());
        let found = named.and_then(|name| self.defs?.get_key_value(name.as_str()));
        let Some((name, def)) = found else {
            return Err(refused(at, "$ref"));
        };
        if self.following.contains(&name.as_str()) {
            return Err(refused(at, "$ref"));
        }
        let below = match self.heights.get(name.as_str()) {
            Some(height) => *height,
            None => self.def(name, def, Height::above(outer, false))?,
        };
        let height = Height::above(below, false);
        if outer.schemas.saturating_add(height.schemas) > MOST_SCHEMA_DEPTH
            || outer.objects.saturating_add(height.objects) > MOST_NESTING
        {
            return Err(refused(at, "$ref"));
        }
        Ok(height)
    }

    /// A schema that is an `anyOf`.
    fn union(
        &mut self,
        map: &'s Map<String, Value>,
        at: &Pointer,
        outer: Height,
    ) -> Result<Height, InferError> {
        Self::only(map, at, &[])?;
        let members = match map.get("anyOf") {
            Some(Value::Array(members)) if !members.is_empty() => members,
            _ => return Err(refused(at, "anyOf")),
        };
        self.count_union(at, "anyOf")?;
        let inner = Height::above(outer, false);
        let mut below = Height::default();
        // A value is tried against each member in turn, so the trials of
        // the members add up, and a union of unions multiplies them.
        let mut trials: usize = 0;
        for (index, member) in members.iter().enumerate() {
            let place = at.clone().child("anyOf").child(index.to_string());
            let height = self.node(member, &place, inner)?;
            below = below.max(height);
            trials = trials.saturating_add(height.trials);
        }
        if trials > MOST_TRIALS {
            return Err(refused(at, "anyOf"));
        }
        Ok(Height {
            trials,
            ..Height::above(below, false)
        })
    }

    /// Counts one union, refused past [`MOST_UNIONS`].
    fn count_union(&mut self, at: &Pointer, keyword: &str) -> Result<(), InferError> {
        self.unions = self.unions.saturating_add(1);
        if self.unions > MOST_UNIONS {
            return Err(refused(at, keyword));
        }
        Ok(())
    }

    /// A schema that says its type.
    fn typed(
        &mut self,
        map: &'s Map<String, Value>,
        at: &Pointer,
        outer: Height,
    ) -> Result<Height, InferError> {
        let Some(typed) = map.get("type").and_then(typed) else {
            return Err(refused(at, "type"));
        };
        if typed.nullable && typed.base != "null" {
            self.count_union(at, "type")?;
        }
        match typed.base {
            "object" => self.object(map, at, outer),
            "array" => {
                Self::only(map, at, &["items"])?;
                let Some(items @ Value::Object(_)) = map.get("items") else {
                    return Err(refused(at, "items"));
                };
                let place = at.clone().child("items");
                let below = self.node(items, &place, Height::above(outer, false))?;
                Ok(Height::above(below, false))
            }
            "string" => {
                Self::only(map, at, &["enum"])?;
                if let Some(listed) = map.get("enum") {
                    self.listed(listed, typed.nullable, at)?;
                }
                Ok(Height::above(Height::default(), false))
            }
            _ => {
                Self::only(map, at, &[])?;
                Ok(Height::above(Height::default(), false))
            }
        }
    }

    /// An `enum`: different strings, and `null` where the type allows it.
    fn listed(&mut self, listed: &Value, nullable: bool, at: &Pointer) -> Result<(), InferError> {
        let Value::Array(values) = listed else {
            return Err(refused(at, "enum"));
        };
        // Counted before each value is read, so a list past the bound is
        // refused before it is compared.
        self.enums = self.enums.saturating_add(values.len());
        if values.is_empty() || self.enums > MOST_ENUM {
            return Err(refused(at, "enum"));
        }
        let mut seen = BTreeSet::new();
        for value in values {
            let text = match value {
                Value::String(text) => Some(text.as_str()),
                Value::Null if nullable => None,
                _ => return Err(refused(at, "enum")),
            };
            if !seen.insert(text) {
                return Err(refused(at, "enum"));
            }
        }
        Ok(())
    }

    /// An object: its properties, every one of them required, and no other.
    fn object(
        &mut self,
        map: &'s Map<String, Value>,
        at: &Pointer,
        outer: Height,
    ) -> Result<Height, InferError> {
        Self::only(map, at, &["properties", "required", "additionalProperties"])?;
        // The object past the bound is refused itself, on the way down; a
        // reference's height is checked where it is used.
        if outer.objects >= MOST_NESTING {
            return Err(refused(at, "properties"));
        }
        let Some(Value::Object(properties)) = map.get("properties") else {
            return Err(refused(at, "properties"));
        };
        if map.get("additionalProperties") != Some(&Value::Bool(false)) {
            return Err(refused(at, "additionalProperties"));
        }
        let Some(Value::Array(required)) = map.get("required") else {
            return Err(refused(at, "required"));
        };
        let names: Option<Vec<&str>> = required.iter().map(Value::as_str).collect();
        let mut names = names.ok_or_else(|| refused(at, "required"))?;
        names.sort_unstable();
        let listed = names.len();
        names.dedup();
        let every = names.len() == listed
            && names.len() == properties.len()
            && names.iter().all(|name| properties.contains_key(*name));
        if !every {
            return Err(refused(at, "required"));
        }
        self.properties = self.properties.saturating_add(properties.len());
        if self.properties > MOST_PROPERTIES {
            return Err(refused(at, "properties"));
        }
        let inner = Height::above(outer, true);
        let mut below = Height::default();
        for (name, property) in properties {
            let place = at.clone().child("properties").child(name.as_str());
            below = below.max(self.node(property, &place, inner)?);
        }
        Ok(Height::above(below, true))
    }
}

#[cfg(test)]
mod tests;
