//! The names the types of a language are written by, and the objects a
//! value of a named type is one of, for what writes a client beside them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use lunarlight_schema::{Model, Shape, Type};

use super::plan::{Asked, Plan, keyed};
use crate::language::Language;

/// The objects a value of each of a model's types is one of, by the names
/// one language writes them by.
///
/// A client's function takes and answers such a value, and in a language
/// that checks a value's class when it runs, as PHP does, it names each.
/// How each type is written is read once, as this is made, so a client of
/// many functions makes one and asks it of each.
///
/// ```
/// use lunarlight_codegen::{Language, Objects};
/// use lunarlight_schema::Schema;
///
/// let schema = Schema::read(r##"{"$defs": {
///     "Answer": {"oneOf": [
///         {"$ref": "#/$defs/Skipped"},
///         {"type": "object", "properties": {"indexer-protocol": {"type": "string"}}, "required": ["indexer-protocol"]}
///     ]},
///     "Skipped": {"type": "object", "properties": {"at": {"type": "integer"}}}
/// }}"##)?;
/// let model = schema.model()?;
/// let names = Objects::new(&model, Language::Php).named("Answer");
/// assert_eq!(names, Some(vec!["Skipped".to_owned(), "AnswerIndexerProtocol".to_owned()]));
/// # Ok::<(), lunarlight_schema::Error>(())
/// ```
pub struct Objects<'m> {
    model: &'m Model,
    plan: Plan,
}

impl<'m> Objects<'m> {
    /// Those of the types of `model`, as `language` writes them.
    #[must_use]
    pub fn new(model: &'m Model, language: Language) -> Self {
        let plan = Plan::new(model, language, "", Asked::default());
        Self { model, plan }
    }

    /// The name of each object a value of the type `name` is one of, each
    /// once: a struct or a tagged union, and of a union, each of its options,
    /// which are each a type named so or an object written in place that its
    /// one member names. None where a value of it may be something else, or
    /// the model has no type of that name.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<Vec<String>> {
        let mut found = Vec::new();
        let mut seen = Vec::new();
        reach(self.model, &self.plan, name, &mut seen, &mut found)?;
        Some(found)
    }
}

/// How many types there are, and nothing of them: a schema's examples and
/// defaults may hold anything.
impl fmt::Debug for Objects<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Objects")
            .field("types", &self.plan.named.len())
            .finish_non_exhaustive()
    }
}

/// The names [`Objects::named`] answers for the type `name` of `model`, for
/// what asks of one type alone.
#[must_use]
pub fn objects(model: &Model, language: Language, name: &str) -> Option<Vec<String>> {
    Objects::new(model, language).named(name)
}

/// The name of each of the model's types a value of which is an object or
/// one of a few: each that [`Objects::named`] names the objects of, whatever
/// the language.
///
/// They are found in one pass over the model, and none of them is written,
/// so a contract of many operations over many long types is held to them at
/// the cost of reading the types once.
///
/// ```
/// use lunarlight_codegen::named_objects;
/// use lunarlight_schema::Schema;
///
/// let schema = Schema::read(r##"{"$defs": {
///     "Note": {"type": "object", "properties": {"text": {"type": "string"}}},
///     "One": {"oneOf": [{"$ref": "#/$defs/Note"}]},
///     "Text": {"type": "string"}
/// }}"##)?;
/// let model = schema.model()?;
/// assert!(named_objects(&model).into_iter().eq(["Note", "One"]));
/// # Ok::<(), lunarlight_schema::Error>(())
/// ```
#[must_use]
pub fn named_objects(model: &Model) -> BTreeSet<&str> {
    // Each type that is one only where another is, by that other.
    let mut users: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut gone = Vec::new();
    let mut left = BTreeSet::new();
    for definition in model.definitions() {
        let name = definition.name.as_str();
        left.insert(name);
        match leads(&definition.shape) {
            Some(others) => {
                for other in others {
                    users.entry(other).or_default().push(name);
                }
            }
            None => gone.push(name),
        }
    }
    // A type that is none takes each that is one only where it is, once.
    while let Some(name) = gone.pop() {
        left.remove(name);
        gone.extend(users.remove(name).into_iter().flatten());
    }
    left
}

/// The name of each type that has to be an object, or one of a few, for the
/// type of the shape `shape` to be: none where it is one by itself. Nothing
/// where it is none whatever they are. What [`reach`] finds is told apart
/// so as well.
fn leads(shape: &Shape) -> Option<Vec<&str>> {
    match shape {
        Shape::Struct(_) | Shape::Tagged(_) => Some(Vec::new()),
        Shape::Untagged(options) => {
            let keys = keyed(options)?;
            let mut names = Vec::new();
            for (option, key) in options.iter().zip(keys) {
                match option.plain() {
                    Type::Named(other) => names.push(other.as_str()),
                    _ if key.is_none() => return None,
                    _ => {}
                }
            }
            Some(names)
        }
        Shape::Alias(ty) => match ty.plain() {
            Type::Named(other) => Some(vec![other.as_str()]),
            Type::Inline(shape) if matches!(**shape, Shape::Struct(_) | Shape::Tagged(_)) => {
                Some(Vec::new())
            }
            _ => None,
        },
        _ => None,
    }
}

/// The name `language` writes each of the model's types by, by its name in
/// the model: as it is where every language writes a type by it, and
/// otherwise made of its words, with a number after it where another type
/// has it, as the generator writes them.
///
/// A client's function takes and answers a value of a type by the name
/// its language writes, and the contract by the name it was given.
///
/// ```
/// use lunarlight_codegen::{Language, names};
/// use lunarlight_schema::Schema;
///
/// let schema = Schema::read(r##"{"$defs": {
///     "body-setup-answer": {"type": "object"},
///     "PanelArray_of_Downloader": {"type": "object"}
/// }}"##)?;
/// let names = names(&schema.model()?, Language::Rust);
/// assert_eq!(names["body-setup-answer"], "BodySetupAnswer");
/// assert_eq!(names["PanelArray_of_Downloader"], "PanelArray_of_Downloader");
/// # Ok::<(), lunarlight_schema::Error>(())
/// ```
#[must_use]
pub fn names(model: &Model, language: Language) -> BTreeMap<String, String> {
    let plan = Plan::new(model, language, "", Asked::default());
    plan.named
        .into_iter()
        .map(|(name, item)| (name, item.name))
        .collect()
}

/// Adds to `found` each object a value of the type `name` is one of, but
/// where `seen` holds it already: a type that is one of its own options
/// adds nothing it did not. The calls are as deep as the model has types.
fn reach<'m>(
    model: &'m Model,
    plan: &Plan,
    name: &'m str,
    seen: &mut Vec<&'m str>,
    found: &mut Vec<String>,
) -> Option<()> {
    if seen.contains(&name) {
        return Some(());
    }
    seen.push(name);
    let definition = model.definition(name)?;
    let item = plan.named.get(name)?;
    match &definition.shape {
        Shape::Struct(_) | Shape::Tagged(_) => found.push(item.name.clone()),
        Shape::Untagged(options) => {
            let keys = keyed(options)?;
            let named = |option: &Type| matches!(option.plain(), Type::Named(_));
            if (options.iter().zip(&keys)).any(|(option, key)| key.is_none() && !named(option)) {
                return None;
            }
            // Each option is then one item, in its order.
            let mut items = Vec::new();
            plan.item(item.id)?.body.refers(&mut items);
            for (option, each) in options.iter().zip(items) {
                if let Type::Named(other) = option.plain() {
                    reach(model, plan, other, seen, found)?;
                } else {
                    found.push(each.name.clone());
                }
            }
        }
        Shape::Alias(ty) => match ty.plain() {
            Type::Named(other) => reach(model, plan, other, seen, found)?,
            // A named object marked a secret is written in place, under a
            // name of its own.
            Type::Inline(shape) if matches!(**shape, Shape::Struct(_) | Shape::Tagged(_)) => {
                let mut items = Vec::new();
                plan.item(item.id)?.body.refers(&mut items);
                found.extend(items.into_iter().map(|each| each.name.clone()));
            }
            // An alias of anything else is no object.
            _ => return None,
        },
        // Nor is a shape this generator does not know.
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests;
