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
//! An answer is checked against the schema as JSON Schema reads it, so a
//! model that a provider holds less strictly, as a chat-completions server
//! may, is still held to it: an `enum` and a `type` both hold, so a value
//! of `null` meets an `enum` only where the `enum` lists it.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_json::Pointer;
use serde_json::{Map, Value};

use crate::error::{Error, Kind};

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

/// The most steps a check takes by default, a step for each value of the
/// answer each time it is checked against a schema: an answer as long as
/// is read, against a schema of a few unions, takes fewer.
pub const MOST_STEPS: usize = 1 << 22;

/// Where a reference may point: a schema the root names under `$defs`.
const DEFS: &str = "#/$defs/";

/// A JSON Schema within the subset every provider takes, and the name it is
/// sent under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Schema {
    value: Value,
    canonical: String,
    name: String,
}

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
    /// # Ok::<(), lunarlight_llm::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadSchema`] where it is outside the subset, naming the place
    /// of the schema that is and the keyword there.
    pub fn new(value: Value) -> Result<Self, Error> {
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
        Ok(Self {
            value,
            canonical,
            name: DEFAULT_NAME.to_owned(),
        })
    }

    /// The same schema, sent under `name`, which a provider shows the model
    /// and an error of the provider names.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where it is not 1 to [`MOST_NAME`] ASCII letters,
    /// digits, `_` and `-`.
    pub fn named(self, name: &str) -> Result<Self, Error> {
        let fits = (1..=MOST_NAME).contains(&name.len())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-');
        if !fits {
            return Err(Error::new(Kind::BadName));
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
    /// where the check takes more than [`MOST_STEPS`].
    pub fn check(&self, answer: &Value) -> Result<(), Error> {
        self.check_within(answer, MOST_STEPS)
    }

    /// Whether `answer` meets the schema, checked in at most `steps`.
    pub(crate) fn check_within(&self, answer: &Value, steps: usize) -> Result<(), Error> {
        let mut check = Check {
            root: &self.value,
            steps,
            enums: BTreeMap::new(),
        };
        check
            .meets(&self.value, answer, Pointer::root())
            .map_err(|miss| match miss {
                Miss::Off(at, keyword) => {
                    Error::new(Kind::OffSchema).placed(at.to_string(), keyword)
                }
                Miss::Costly => Error::new(Kind::TooCostly),
            })
    }
}

/// A schema refused at `at` for its `keyword`.
fn refused(at: &Pointer, keyword: &str) -> Error {
    Error::new(Kind::BadSchema).placed(at.to_string(), keyword)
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
    fn over(schema: &'s Value) -> Result<(), Error> {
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
    fn def(&mut self, name: &'s str, def: &'s Value, outer: Height) -> Result<Height, Error> {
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
    fn node(&mut self, schema: &'s Value, at: &Pointer, outer: Height) -> Result<Height, Error> {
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
    fn only(map: &Map<String, Value>, at: &Pointer, allowed: &[&str]) -> Result<(), Error> {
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
    ) -> Result<Height, Error> {
        Self::only(map, at, &[])?;
        let named = map
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|target| target.strip_prefix(DEFS));
        let found = named.and_then(|name| Some((name, self.defs?.get_key_value(name)?)));
        let Some((_, (name, def))) = found else {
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
    ) -> Result<Height, Error> {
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
    fn count_union(&mut self, at: &Pointer, keyword: &str) -> Result<(), Error> {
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
    ) -> Result<Height, Error> {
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
    fn listed(&mut self, listed: &Value, nullable: bool, at: &Pointer) -> Result<(), Error> {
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
    ) -> Result<Height, Error> {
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

/// Why an answer does not pass a check: a place that does not meet the
/// schema and the keyword it does not meet, or a check that took every
/// step it had.
enum Miss {
    Off(Pointer, &'static str),
    Costly,
}

/// A check of an answer against the valid schema `root`, with the steps it
/// has left.
struct Check<'r> {
    root: &'r Value,
    steps: usize,
    /// Each `enum` of the schema met so far, as a set, by where its list
    /// is in `root`.
    enums: BTreeMap<*const Vec<Value>, Listed<'r>>,
}

/// The values of an `enum`, which are strings and perhaps `null`, as a set.
///
/// An answer holds as many strings as its bytes allow, each looked up in
/// its `enum`, so a string is looked up in time that grows with the log of
/// how many values are listed, and not with how many: a list read value by
/// value made a 2 MiB answer against a thousand values take seconds.
struct Listed<'r> {
    texts: BTreeSet<&'r str>,
    null: bool,
}

impl<'r> Listed<'r> {
    fn of(values: &'r [Value]) -> Self {
        Self {
            texts: values.iter().filter_map(Value::as_str).collect(),
            null: values.iter().any(Value::is_null),
        }
    }

    /// Whether `value` is one of the values.
    fn holds(&self, value: &Value) -> bool {
        match value {
            Value::String(text) => self.texts.contains(text.as_str()),
            Value::Null => self.null,
            _ => false,
        }
    }
}

impl<'r> Check<'r> {
    /// Whether `value`, at `at` in an answer, meets `schema`, a part of the
    /// root; the first place that does not, and the keyword it does not
    /// meet.
    ///
    /// It recurses once for each schema within another, which the schema's
    /// walk bounds by [`MOST_SCHEMA_DEPTH`], and takes a step each time,
    /// which the steps it has bound however the unions multiply.
    fn meets(&mut self, schema: &'r Value, value: &Value, at: Pointer) -> Result<(), Miss> {
        self.steps = self.steps.checked_sub(1).ok_or(Miss::Costly)?;
        let root = self.root;
        // The walk took every reference only where `$defs` holds what it
        // names, so a reference is always followed.
        if let Some(def) = schema
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|target| target.strip_prefix(DEFS))
            .and_then(|name| root.get("$defs")?.get(name))
        {
            return self.meets(def, value, at);
        }
        if let Some(Value::Array(members)) = schema.get("anyOf") {
            for member in members {
                match self.meets(member, value, at.clone()) {
                    Ok(()) => return Ok(()),
                    Err(Miss::Costly) => return Err(Miss::Costly),
                    Err(Miss::Off(..)) => {}
                }
            }
            return Err(Miss::Off(at, "anyOf"));
        }
        // The walk took every schema that is neither a reference nor a
        // union only with a type it knows; one without would be met by no
        // value, as a type of no name is.
        let typed = schema.get("type").and_then(typed).unwrap_or(Typed {
            base: "",
            nullable: false,
        });
        if let Some(Value::Array(listed)) = schema.get("enum")
            && !self
                .enums
                .entry(std::ptr::from_ref(listed))
                .or_insert_with(|| Listed::of(listed))
                .holds(value)
        {
            return Err(Miss::Off(at, "enum"));
        }
        if value.is_null() && typed.nullable {
            return Ok(());
        }
        match (typed.base, value) {
            ("object", Value::Object(members)) => self.object(schema, members, at),
            ("array", Value::Array(items)) => {
                let items_schema = schema.get("items").unwrap_or(&Value::Null);
                for (index, item) in items.iter().enumerate() {
                    self.meets(items_schema, item, at.clone().child(index.to_string()))?;
                }
                Ok(())
            }
            ("string", Value::String(_))
            | ("boolean", Value::Bool(_))
            | ("number", Value::Number(_)) => Ok(()),
            ("integer", Value::Number(number)) if whole(number) => Ok(()),
            _ => Err(Miss::Off(at, "type")),
        }
    }

    /// Whether `members`, an object at `at`, meets the object `schema`:
    /// every property there, no other, and each meeting its own schema.
    ///
    /// A property the schema does not name is refused at the object, never
    /// by its key: the key is what the model wrote, and may be anything, as
    /// long as anything, so it is never part of a place an error names.
    fn object(
        &mut self,
        schema: &'r Value,
        members: &Map<String, Value>,
        at: Pointer,
    ) -> Result<(), Miss> {
        let properties = schema.get("properties").and_then(Value::as_object);
        let names = || properties.into_iter().flat_map(Map::keys);
        if let Some(missing) = names().find(|name| !members.contains_key(*name)) {
            return Err(Miss::Off(at.child(missing.as_str()), "required"));
        }
        if members
            .keys()
            .any(|name| !properties.is_some_and(|named| named.contains_key(name)))
        {
            return Err(Miss::Off(at, "additionalProperties"));
        }
        for (name, property) in properties.into_iter().flatten() {
            let member = members.get(name).unwrap_or(&Value::Null);
            self.meets(property, member, at.clone().child(name.as_str()))?;
        }
        Ok(())
    }
}

/// Whether `number` is an integer as JSON Schema reads one: a number with
/// no fraction, written `3` or `3.0`. Every integer JSON is read as is a
/// whole `f64` too, so each number is judged as an `f64`.
fn whole(number: &serde_json::Number) -> bool {
    number
        .as_f64()
        .is_some_and(|float| float.is_finite() && float.fract() == 0.0)
}

#[cfg(test)]
mod tests;
