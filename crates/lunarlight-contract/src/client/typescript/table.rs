//! The table of a contract's types that a client in TypeScript carries, to
//! hold an answer to its type by.

use lunarlight_codegen::Opened;
use lunarlight_json::{Indent, LineEnd, New};
use lunarlight_schema::{Constant, Model, Rest, Shape, Struct, Type};

/// The table of a model's types, which says of each that is open what it
/// holds beside what the model says.
pub(super) struct Table<'a> {
    pub(super) opened: Option<&'a Opened<'a>>,
}

impl Table<'_> {
    /// The table of `model`'s types, each by its name, as `_holds` and
    /// `_fits` read it: TypeScript keeps no type when it runs, so the client
    /// carries what each is made of.
    pub(super) fn of(&self, model: &Model) -> String {
        let types = model
            .definitions()
            .iter()
            .map(|definition| (definition.name.as_str(), self.shape(&definition.shape)))
            .collect();
        New::Object(types).indented(Indent::default(), LineEnd::Lf)
    }

    /// `made` as the table writes it.
    ///
    /// The model was read within the limits of a document's depth, so the
    /// calls are as deep as the limits let a schema be.
    fn shape<'s>(&'s self, made: &'s Shape) -> New<'s> {
        let known = self.opened.and_then(|opened| opened.known(made));
        match made {
            Shape::Struct(fields) => self.object(fields),
            Shape::Tagged(tagged) => {
                let variants = tagged
                    .variants
                    .iter()
                    .map(|variant| (variant.value.as_str(), self.object(&variant.fields)))
                    .collect();
                let mut members = vec![
                    ("tag", New::String(&tagged.tag)),
                    ("variants", New::Object(variants)),
                ];
                members.extend(known.map(|_| ("open", New::Bool(true))));
                New::Object(members)
            }
            Shape::Untagged(types) => {
                let options = types.iter().map(|ty| self.ty(ty)).collect();
                let mut members = vec![("anyOf", New::Array(options))];
                members.extend(known.map(|keys| {
                    let keys = keys.iter().map(|key| New::String(key)).collect();
                    ("known", New::Array(keys))
                }));
                New::Object(members)
            }
            Shape::Alias(aliased) => one("alias", self.ty(aliased)),
            // A shape the model reads and the client does not know holds
            // any value.
            _ => one("alias", New::String("any")),
        }
    }

    /// The fields of `fields`, each its name in the JSON, its type and
    /// whether it is required, and the type of every other member where its
    /// rest gives one.
    fn object<'s>(&'s self, fields: &'s Struct) -> New<'s> {
        let written = fields
            .fields
            .iter()
            .map(|field| {
                New::Array(vec![
                    New::String(&field.name),
                    self.ty(&field.ty),
                    New::Bool(field.required),
                ])
            })
            .collect();
        let mut members = vec![("fields", New::Array(written))];
        if let Rest::Typed(rest) = &fields.rest {
            members.push(("rest", self.ty(rest)));
        }
        New::Object(members)
    }

    /// `written` as the table writes it, a closed set of strings that is
    /// opened as any string.
    fn ty<'s>(&'s self, written: &'s Type) -> New<'s> {
        match written {
            Type::Any => New::String("any"),
            Type::Null => New::String("null"),
            Type::Boolean => New::String("boolean"),
            Type::Integer(_) => New::String("integer"),
            Type::Number(_) => New::String("number"),
            Type::String(_) => New::String("string"),
            Type::Enum(values) if self.opened.is_some_and(|opened| opened.holds_any(written)) => {
                let string = New::String("string");
                if values.contains(&Constant::Null) {
                    one("nullable", string)
                } else {
                    string
                }
            }
            Type::Enum(values) => one("enum", New::Array(values.iter().map(constant).collect())),
            Type::List(item) => one("list", self.ty(item)),
            Type::Tuple(items) => one(
                "tuple",
                New::Array(items.iter().map(|item| self.ty(item)).collect()),
            ),
            Type::Map(member) => one("map", self.ty(member)),
            Type::Nullable(inner) => one("nullable", self.ty(inner)),
            Type::Named(name) => one("ref", New::String(name)),
            Type::Inline(inline) => one("shape", self.shape(inline)),
            // A type the model reads and the client does not know holds any
            // value.
            _ => New::String("any"),
        }
    }
}

/// `value` as JSON writes it.
fn constant(value: &Constant) -> New<'_> {
    match value {
        Constant::Null => New::Null,
        Constant::Bool(value) => New::Bool(*value),
        // Read from the schema's JSON, so written as JSON already.
        Constant::Number(written) => New::Raw(written),
        Constant::String(text) => New::String(text),
        // A constant of a kind the client does not know is written as
        // nothing.
        _ => New::Null,
    }
}

/// An object of the one member `name`, of `value`.
fn one<'a>(name: &'a str, value: New<'a>) -> New<'a> {
    New::Object(vec![(name, value)])
}
