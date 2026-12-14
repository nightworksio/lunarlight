//! A type of the application's that a route reads or answers with, and the
//! JSON Schema that says what its values are.

/// A type a route reads from a request's body or answers with, as the
/// contract names it and each client writes it.
///
/// Moth has no procedural macro, so a type's schema is written beside it,
/// by hand: JSON Schema 2020-12 in the part `lunarlight-schema` reads into
/// types, an object's `properties` and `required`, a closed set of values,
/// a union told apart by a tag. A schema names another type of the
/// contract as `{"$ref": "#/$defs/Owner"}`, and [`Typed::uses`] adds that
/// type, so that the compiler checks the contract holds every type a
/// schema names.
///
/// ```
/// use lunarlight_moth_contract::{Typed, Types};
///
/// struct Owner;
///
/// impl Typed for Owner {
///     const NAME: &'static str = "Owner";
///     const SCHEMA: &'static str = r#"{"type": "object", "properties": {"id": {"type": "string"}}, "required": ["id"]}"#;
/// }
///
/// struct Note;
///
/// impl Typed for Note {
///     const NAME: &'static str = "Note";
///     const SCHEMA: &'static str = r##"{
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
    /// Its name in the contract: the type's name in every client, written
    /// as each language writes a type's name, `Note` or `NewNote`.
    const NAME: &'static str;

    /// What its values are, as a JSON Schema.
    const SCHEMA: &'static str;

    /// Adds each type its schema names, with [`Types::add`]. A type that
    /// names none adds nothing.
    fn uses(types: &mut Types) {
        let _ = types;
    }
}

/// The types an operation names, each once with the types it names in
/// turn, by its name and its schema.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Types {
    /// Each type, by its name, in the order they were added.
    pub(crate) held: Vec<(String, String)>,
    /// The name of each type added twice with two schemas.
    pub(crate) doubled: Vec<String>,
}

impl Types {
    /// Adds `T`, and the types it uses. A type added already is passed
    /// over, so that two types that name each other are added once.
    pub fn add<T: Typed + ?Sized>(&mut self) {
        if let Some((_, schema)) = self.held.iter().find(|(name, _)| name == T::NAME) {
            if schema != T::SCHEMA && !self.doubled.iter().any(|name| name == T::NAME) {
                self.doubled.push(T::NAME.to_owned());
            }
        } else {
            self.held.push((T::NAME.to_owned(), T::SCHEMA.to_owned()));
            T::uses(self);
        }
    }

    /// Adds the type `name` of `schema`, as a contract read back holds it.
    pub(crate) fn put(&mut self, name: &str, schema: String) {
        self.held.push((name.to_owned(), schema));
    }
}

#[cfg(test)]
mod tests;
