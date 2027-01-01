//! The names the types of a language are written by, and the objects a
//! value of a named type is one of, for what writes a client beside them.

use std::collections::BTreeMap;

use lunarlight_schema::{Model, Shape, Type};

use super::plan::{Asked, Plan, keyed};
use crate::language::Language;

/// The name `language` writes each object a value of the model's type `name`
/// is one of by, each once: a struct or a tagged union, and of a union, each
/// of its options, which are each a type named so or an object written in
/// place that its one member names. None where a value of it may be
/// something else, or the model has no type of that name.
///
/// A client's function takes and answers such a value, and in a language
/// that checks a value's class when it runs, as PHP does, it names each.
///
/// ```
/// use lunarlight_codegen::{Language, objects};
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
/// let names = objects(&model, Language::Php, "Answer");
/// assert_eq!(names, Some(vec!["Skipped".to_owned(), "AnswerIndexerProtocol".to_owned()]));
/// # Ok::<(), lunarlight_schema::Error>(())
/// ```
#[must_use]
pub fn objects(model: &Model, language: Language, name: &str) -> Option<Vec<String>> {
    let plan = Plan::new(model, language, "", Asked::default());
    let mut found = Vec::new();
    let mut seen = Vec::new();
    reach(model, &plan, name, &mut seen, &mut found)?;
    Some(found)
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
