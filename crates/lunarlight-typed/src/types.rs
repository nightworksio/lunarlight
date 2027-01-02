//! A type and the JSON Schema that says what its values are, written beside
//! it or made when the program runs.

use lunarlight_encoding::percent::{self, Kept};
use lunarlight_json::{New, Options, parse};
use lunarlight_schema::Schema;

use crate::error::Error;
use crate::format::Unknown;
use crate::moved::{moved, tree};

/// Where a schema names a type of the ones it is read with: `#/$defs/`, and
/// the type's name after it, as [`Types::reference`] writes it.
pub const DEFS: &str = "#/$defs/";

/// What a URI's fragment holds as it is (RFC 3986, section 3.5): the
/// unreserved characters, the sub-delimiters, `:`, `@`, `/` and `?`. Every
/// other byte of a name is percent-encoded, a `%` among them, since a
/// schema's reader decodes the fragment before it reads the pointer.
const FRAGMENT: Kept = Kept::UNRESERVED.with(b"!$&'()*+,;=:@/?");

/// A type a program reads from another or gives it, by its name and what its
/// values are.
///
/// A type's schema is written beside it, by hand: JSON Schema 2020-12 in
/// the part `lunarlight-schema` reads into types, an object's
/// `properties` and `required`, a closed set of values, a union told
/// apart by a tag. A schema names another type as
/// `{"$ref": "#/$defs/Owner"}`, and [`Typed::uses`] adds that type, so that
/// the compiler checks that every type a schema names is there. The name
/// after `#/$defs/` is the one `Owner::NAME` says, which a schema written
/// with [`Types::join`] takes from it.
///
/// The `Typed` derive of `lunarlight-moth-derive`, a crate this one does
/// not name, writes the `impl` of a struct of plain fields from them.
///
/// ```
/// use lunarlight_typed::{Typed, Types};
///
/// struct Owner;
///
/// impl Typed for Owner {
///     const NAME: &str = "Owner";
///     const SCHEMA: &str = r#"{"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}"#;
/// }
///
/// struct Note;
///
/// impl Typed for Note {
///     const NAME: &str = "Note";
///     const SCHEMA: &str = r##"{
///         "type": "object",
///         "properties": {"text": {"type": "string"}, "owner": {"$ref": "#/$defs/Owner"}},
///         "required": ["text"]
///     }"##;
///
///     fn uses(types: &mut Types) {
///         types.add::<Owner>();
///     }
/// }
/// ```
pub trait Typed {
    /// Its name: the one other schemas name it by, and the type's name in
    /// whatever is generated from it, written as each language writes a
    /// type's name, `Note` or `NewNote`.
    const NAME: &str;

    /// What its values are, as a JSON Schema.
    const SCHEMA: &str;

    /// Adds each type its schema names, with [`Types::add`]. A type that
    /// names none adds nothing.
    fn uses(_types: &mut Types) {}
}

/// Types, each once with the types it names in turn, by its name and its
/// schema.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Types {
    /// Each type, by its name, in the order they were added.
    held: Vec<(String, String)>,
    /// The name of each type added twice with two schemas.
    doubled: Vec<String>,
}

impl Types {
    /// Where a schema names the type `name`, as a `$ref` writes it: [`DEFS`]
    /// and the name as a token of a JSON Pointer, a `~` written `~0` and a
    /// `/` written `~1` (RFC 6901), with each byte a URI's fragment cannot
    /// hold percent-encoded. `a/b` is named `#/$defs/a~1b`, not a type `b`
    /// within a type `a`.
    #[must_use]
    pub fn reference(name: &str) -> String {
        let token = name.replace('~', "~0").replace('/', "~1");
        format!("{DEFS}{}", percent::encode(token.as_bytes(), FRAGMENT))
    }

    /// Adds `T`, and the types it uses. A type added already is passed
    /// over, so that two types that name each other are added once.
    pub fn add<T: Typed + ?Sized>(&mut self) {
        if self.hold(T::NAME, T::SCHEMA) {
            T::uses(self);
        }
    }

    /// Adds the type `name` of `schema`, a JSON Schema made when the program
    /// runs, as a crate that derives one from a type makes it.
    ///
    /// The types it holds in `$defs` are each a type beside it, under its
    /// name there, and a `$ref` of `#`, the whole document, names the type
    /// itself.
    pub fn insert(&mut self, name: &str, schema: &str) {
        for (name, schema) in parts(name, schema) {
            self.hold(&name, &schema);
        }
    }

    /// Holds the type `name` of `schema`, and answers whether it is new.
    fn hold(&mut self, name: &str, schema: &str) -> bool {
        let held = self.held.iter().find(|(held, _)| held == name);
        let Some((_, held)) = held else {
            self.held.push((name.to_owned(), schema.to_owned()));
            return true;
        };
        if held != schema && !self.doubled.iter().any(|doubled| doubled == name) {
            self.doubled.push(name.to_owned());
        }
        false
    }

    /// Each type, by its name and its schema, in the order they were added.
    pub fn each(&self) -> impl Iterator<Item = (&str, &str)> {
        self.held
            .iter()
            .map(|(name, schema)| (name.as_str(), schema.as_str()))
    }

    /// The name of the first type that was added twice with two schemas, of
    /// which the first alone is held.
    #[must_use]
    pub fn doubled(&self) -> Option<&str> {
        self.doubled.first().map(String::as_str)
    }

    /// Adds each type of `other`.
    pub fn extend(&mut self, other: &Self) {
        for (name, schema) in &other.held {
            self.hold(name, schema);
        }
        self.doubled.extend(other.doubled.iter().cloned());
    }
}

/// The type `name` of `schema`, and each type `schema` holds in `$defs`, by
/// its name and its schema. A schema that holds none is as it is written, as
/// is one that is no JSON, which is refused where the schema is read.
fn parts(name: &str, schema: &str) -> Vec<(String, String)> {
    let whole = || vec![(name.to_owned(), schema.to_owned())];
    let Ok(document) = parse(schema, &Options::new()) else {
        return whole();
    };
    let root = document.root();
    let itself = moved(root, |place| (place == "#").then(|| Types::reference(name)));
    let defined = root.get("$defs".into());
    if defined.is_none() && itself.is_empty() {
        return whole();
    }
    let members = root.children().filter(|member| member.name() != "$defs");
    let members = members.map(|member| (member.name(), tree(member, &itself)));
    let mut parts = vec![(name.to_owned(), New::Object(members.collect()).compact())];
    if let Some(defined) = defined {
        parts.extend(
            defined
                .children()
                .map(|part| (part.name().to_owned(), tree(part, &itself).compact())),
        );
    }
    parts
}

/// A type whose schema is made when the program runs: its name, its schema and
/// each type that names.
///
/// [`Typed`] says a type's schema as a constant. A program whose schemas are
/// derived from its types has each as a value instead.
///
/// ```
/// use lunarlight_typed::Described;
///
/// // As a schema derived from a type is written, the types it names in it.
/// let schema = r##"{
///     "$schema": "https://json-schema.org/draft/2020-12/schema",
///     "title": "Note",
///     "type": "object",
///     "properties": {"owner": {"$ref": "#/$defs/Owner"}},
///     "$defs": {"Owner": {"type": "object", "properties": {"id": {"type": "string"}}}}
/// }"##;
/// let note = Described::new("Note", schema);
/// let gone = Described::new("Gone", r#"{"type": "object", "properties": {"at": {"type": "integer"}}, "required": ["at"]}"#);
/// let either = Described::new("Either", r##"{"oneOf": [{"$ref": "#/$defs/Note"}, {"$ref": "#/$defs/Gone"}]}"##)
///     .using(&note)
///     .using(&gone);
///
/// let names: Vec<&str> = either.types().each().map(|(name, _)| name).collect();
/// assert_eq!(names, ["Either", "Note", "Owner", "Gone"]);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Described {
    name: String,
    types: Types,
}

impl Described {
    /// The type `name` of `schema`, and each type the schema holds in its
    /// `$defs`, as [`Types::insert`] adds them. A schema that is none is
    /// refused where it is read, as [`document`](Self::document) reads it.
    #[must_use]
    pub fn new(name: &str, schema: &str) -> Self {
        let mut types = Types::default();
        types.insert(name, schema);
        Self {
            name: name.to_owned(),
            types,
        }
    }

    /// `T`, with each type it uses.
    #[must_use]
    pub fn of<T: Typed + ?Sized>() -> Self {
        let mut types = Types::default();
        types.add::<T>();
        Self {
            name: T::NAME.to_owned(),
            types,
        }
    }

    /// This type, whose schema names `other`, or a type `other` names.
    #[must_use]
    pub fn using(mut self, other: &Self) -> Self {
        self.types.extend(&other.types);
        self
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// It, and each type it names in turn.
    #[must_use]
    pub const fn types(&self) -> &Types {
        &self.types
    }

    /// Its schema as one document that stands by itself, each type it names
    /// held in `$defs`: what a protocol that lists a JSON Schema of an object
    /// is handed, as a list of an assistant's tools is.
    ///
    /// # Errors
    ///
    /// An [`Error`] of the kind [`Kind::Conflict`](crate::Kind::Conflict) where two of its types
    /// have one name, [`Kind::Format`](crate::Kind::Format) where one names a format that is
    /// not known, [`Kind::Shape`](crate::Kind::Shape) where its own schema is not of the
    /// type `object`, and [`Kind::Schema`](crate::Kind::Schema) where the document is no schema.
    pub fn document(&self) -> Result<String, Error> {
        let held = &self.types.held;
        if let Some(name) = self.types.doubled() {
            return Err(Error::conflict(name));
        }
        let mut each = self.types.each();
        let misnamed = each.find_map(|(name, schema)| Unknown::find(name, schema));
        if let Some(misnamed) = misnamed {
            return Err(Error::unknown(misnamed));
        }
        let own = held.iter().find(|(name, _)| *name == self.name);
        let own = own.and_then(|(_, schema)| parse(schema, &Options::new()).ok());
        let own = own.ok_or_else(|| Error::unread(&self.name))?;
        let root = own.root();
        let kind = root.get("type".into()).and_then(|kind| kind.as_str());
        if kind != Some("object") {
            return Err(Error::shape(&self.name));
        }
        let mut members: Vec<(&str, New<'_>)> = root
            .children()
            .map(|member| (member.name(), New::Raw(member.raw())))
            .collect();
        // Its own schema is among them only where one of them names it.
        let itself = format!("\"{}\"", Types::reference(&self.name));
        let named = held.iter().any(|(_, schema)| schema.contains(&itself));
        let defined: Vec<(&str, New<'_>)> = held
            .iter()
            .filter(|(name, _)| named || *name != self.name)
            .map(|(name, schema)| (name.as_str(), New::Raw(schema)))
            .collect();
        if !defined.is_empty() {
            members.push(("$defs", New::Object(defined)));
        }
        let document = New::Object(members).compact();
        Schema::read(&document).map_err(|error| Error::refused(&self.name, error))?;
        Ok(document)
    }
}

#[cfg(test)]
mod tests;
