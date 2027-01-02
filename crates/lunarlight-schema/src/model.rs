//! A schema's types, as a generator of code or a comparison of two
//! contracts reads them.
//!
//! JSON Schema says what a value may be, and a type says what a value is:
//! the two meet in a part of the language, which every generator of a
//! client reads the same way. An object with `properties` is a struct, and
//! a property not in `required` a field that may be left out, which is not
//! the same as one that may be null: a client that writes `null` where a
//! server reads a missing field, or the other way round, is told so. A
//! `oneOf` or `anyOf` whose options are objects, or `$ref`s to objects,
//! that each hold a string constant of their own under one required name
//! is a tagged union, its variants holding the fields of what they
//! reach; any other is an untagged one, whose `$ref` options are the types
//! they name. A `null` among its options, or beside another type in
//! `type`, makes the rest nullable. Fields written beside
//! a `oneOf` are fields of each of its options. An object with only
//! `additionalProperties` is a map, and an array with `prefixItems` a
//! tuple. An `enum`, a `const`, and a `oneOf` or `anyOf` of them, is a
//! closed set of values, however it is spelled.
//!
//! What has no type, `not`, a condition, `contains`, `patternProperties`,
//! `propertyNames` and the dependent keywords, is refused by its name and
//! its place, as is a schema that holds itself without a name, at the
//! schema reached again. The keywords that only narrow a value, a bound or
//! a pattern, are read past: the type is the same.
//!
//! Each `$defs` member is a named type, by its name, and so is the value of
//! each document that has a name, by the last segment of the name without
//! its extension, where it says more than its `$defs`: a contract
//! kept as a file for each type reads as the types it holds. A reference
//! to a named type is [`Type::Named`], and the comparison of two models
//! compares each named type once.
//!
//! A schema [read with a keyword](crate::Schema::read_marking) of its
//! caller's that marks a secret has the value of each schema so marked as a
//! [`Type::Secret`], where the mark is and wherever the schema is reached. A
//! mark on a schema that may be `null` is on what it is where it is not, and
//! one on a variant of a tagged union on each of its fields but the tag, and
//! on any other member it may have.
//!
//! A mark is never lost where one type is made of several schemas. Where two
//! of them say what one value is and either marks it, or anything it reaches,
//! the value is a secret: a field joined to a union's options that an option
//! says anew, and what other members an object may have. A mark the type has
//! no place for is on the whole value: on the tag of a union, on its `null`,
//! or on what a text holds. What a secret is where it is left out is as much
//! of one, so a field that reaches a mark has no [`Field::preset`].

mod read;

/// The types of a schema: every named one, and the type of the document
/// checked against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub(crate) definitions: Vec<Definition>,
    pub(crate) entry: Type,
}

impl Model {
    /// Every named type, in the order of their names' bytes.
    #[must_use]
    pub fn definitions(&self) -> &[Definition] {
        &self.definitions
    }

    /// The type named `name`.
    #[must_use]
    pub fn definition(&self, name: &str) -> Option<&Definition> {
        self.definitions
            .iter()
            .find(|definition| definition.name == name)
    }

    /// The type of the document the schema checks: a [`Type::Named`] where
    /// that document's value is a named type.
    #[must_use]
    pub const fn entry(&self) -> &Type {
        &self.entry
    }
}

/// A named type.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Definition {
    /// Its name: its key in `$defs`, or its document's.
    pub name: String,
    /// Its `description`, or its `title` where it has none.
    pub doc: Option<String>,
    /// What it is.
    pub shape: Shape,
}

/// What a type is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Shape {
    /// Fields by name.
    Struct(Struct),
    /// One of several sets of fields, told apart by the constant under one
    /// name.
    Tagged(Tagged),
    /// One of several types, told apart by which one a value is.
    Untagged(Vec<Type>),
    /// Another type under this name. A named type alone is one.
    Alias(Type),
}

/// Fields by name, and what other members an object may have.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Struct {
    /// The fields, in the order they are written.
    pub fields: Vec<Field>,
    /// What other members it may have.
    pub rest: Rest,
}

/// What members an object may have beside its fields.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Rest {
    /// None: `additionalProperties` is `false`.
    Closed,
    /// Any: `additionalProperties` is left out or `true`.
    Open,
    /// Any, each of this type.
    Typed(Box<Type>),
}

/// A field of a struct.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Field {
    /// Its name, as the JSON writes it.
    pub name: String,
    /// Its type. A field that may be null is [`Type::Nullable`].
    pub ty: Type,
    /// Whether it is always there: a field that is not may be left out.
    pub required: bool,
    /// Its `description`, or its `title` where it has none.
    pub doc: Option<String>,
    /// What its schema's `default` says it is where it is left out, where it
    /// says so.
    pub preset: Option<Preset>,
}

/// What a `default` says.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Preset {
    /// One value: `null`, a boolean, a number or a string.
    Constant(Constant),
    /// A list of nothing.
    EmptyList,
    /// An object of nothing.
    EmptyMap,
    /// A list or an object that holds something, which is not kept.
    Other,
}

/// A union told apart by the constant under one name.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Tagged {
    /// The name the constant is under.
    pub tag: String,
    /// The variants, in the order they are written.
    pub variants: Vec<Variant>,
}

/// One variant of a tagged union.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Variant {
    /// The constant its tag holds.
    pub value: String,
    /// Its `description`, or its `title` where it has none.
    pub doc: Option<String>,
    /// Its fields, but the tag.
    pub fields: Struct,
}

/// A type.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Type {
    /// Any value: a schema that says nothing of it.
    Any,
    /// `null` alone.
    Null,
    /// `true` or `false`.
    Boolean,
    /// A whole number, with its `format`.
    Integer(Option<String>),
    /// A number, with its `format`.
    Number(Option<String>),
    /// A string, with its `format`.
    String(Option<String>),
    /// One of these values, as `enum` or `const` writes them.
    Enum(Vec<Constant>),
    /// Items of one type.
    List(Box<Type>),
    /// Items each of its own type, by their place.
    Tuple(Vec<Type>),
    /// Members of one type, by any name.
    Map(Box<Type>),
    /// This type, or `null`.
    Nullable(Box<Type>),
    /// This type, whose value its schema marks as a secret, where the schema
    /// was [read marking](crate::Schema::read_marking) secrets.
    Secret(Box<Type>),
    /// The named type of this name.
    Named(String),
    /// A struct or a union written in place, with no name of its own.
    Inline(Box<Shape>),
}

/// A value of a closed set: one of the four kinds of value JSON has that hold
/// no other, so there is no fifth, and whoever writes one answers each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Constant {
    /// `null`.
    Null,
    /// `true` or `false`.
    Bool(bool),
    /// A number, as the schema writes it.
    Number(String),
    /// A string.
    String(String),
}

impl Shape {
    /// The type it is another name of, where it is one.
    #[must_use]
    pub const fn alias(&self) -> Option<&Type> {
        match self {
            Self::Alias(ty) => Some(ty),
            Self::Struct(_) | Self::Tagged(_) | Self::Untagged(_) => None,
        }
    }
}

impl Struct {
    /// The fields `fields`, in their order, with the other members `rest`
    /// says, as a caller builds one to compare or write.
    #[must_use]
    pub const fn new(fields: Vec<Field>, rest: Rest) -> Self {
        Self { fields, rest }
    }
}

impl Field {
    /// The field `name` of the type `ty`, `required` or not, with no doc.
    #[must_use]
    pub const fn new(name: String, ty: Type, required: bool) -> Self {
        Self {
            name,
            ty,
            required,
            doc: None,
            preset: None,
        }
    }
}

impl Constant {
    /// Whether it is a string.
    #[must_use]
    pub const fn is_string(&self) -> bool {
        self.as_string().is_some()
    }

    /// The string it is, where it is one.
    pub(crate) const fn as_string(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text.as_str()),
            Self::Null | Self::Bool(_) | Self::Number(_) => None,
        }
    }
}

impl Type {
    /// The type, or what it marks as a secret: what a value of it is,
    /// whoever may see it.
    #[must_use]
    pub fn plain(&self) -> &Self {
        match self {
            Self::Secret(inner) => inner.plain(),
            other => other,
        }
    }

    /// Whether it is a closed set of strings and nothing else.
    #[must_use]
    pub fn is_strings(&self) -> bool {
        matches!(self, Self::Enum(values) if !values.is_empty() && values.iter().all(Constant::is_string))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_is_another_name_where_it_is_an_alias_alone() {
        let named = Type::Named("Note".to_owned());
        assert_eq!(Shape::Alias(named.clone()).alias(), Some(&named));
        let note = Struct::new(Vec::new(), Rest::Closed);
        assert_eq!(Shape::Struct(note).alias(), None);
        assert_eq!(Shape::Untagged(vec![named]).alias(), None);
    }

    #[test]
    fn a_set_is_one_of_strings_where_each_of_it_is_one() {
        let text = Constant::String("a".to_owned());
        assert_eq!(text.as_string(), Some("a"));
        let others = [
            Constant::Null,
            Constant::Bool(true),
            Constant::Number("1".to_owned()),
        ];
        for other in others {
            assert_eq!(other.as_string(), None, "{other:?}");
            assert!(!Type::Enum(vec![text.clone(), other]).is_strings());
        }
        assert!(Type::Enum(vec![text]).is_strings());
        assert!(!Type::Enum(Vec::new()).is_strings());
    }
}
