//! What a field that is left out is, where its schema's `default` says so
//! and its type can hold it.

use lunarlight_schema::{Constant, Preset};

use super::plan::{Body, Member, Plan, Planned, Word, whole};

/// What a field is where it is left out, as each language writes it.
#[derive(Clone, Copy)]
pub(super) enum Given<'a> {
    Null,
    Boolean(bool),
    /// A whole number.
    Integer(i64),
    /// Any number, as the schema writes it.
    Number(&'a str),
    String(&'a str),
    /// The string `word` of the closed set that is the type `set`.
    Word {
        set: &'a str,
        word: &'a Word,
    },
    /// A list of nothing.
    List,
    /// A map of nothing.
    Map,
}

/// What `field` is where it is left out: what its schema's `default` says,
/// where the field may be left out, its type holds that, and each language
/// can write it as a constant.
///
/// A list or an object that holds something is none of those, nor is a value
/// of a union or of any type. A secret has none, as what it is would stand
/// in the code.
pub(super) fn given<'a>(plan: &'a Plan, field: &'a Member) -> Option<Given<'a>> {
    let preset = field.preset.as_ref().filter(|_| !field.required)?;
    held(plan, &field.ty, preset)
}

/// What `preset` is as a `planned`, where it is one.
fn held<'a>(plan: &'a Plan, planned: &'a Planned, preset: &'a Preset) -> Option<Given<'a>> {
    match (planned, preset) {
        (Planned::Nullable(_), Preset::Constant(Constant::Null)) => Some(Given::Null),
        (Planned::Nullable(inner), _) => held(plan, inner, preset),
        (Planned::Item(named), _) => match (&plan.item(named.id)?.body, preset) {
            // One that names itself is no alias in every language, and so
            // takes no constant.
            (Body::Alias(inner), _) if !plan.names_itself(named.id) => held(plan, inner, preset),
            (Body::Words(words), Preset::Constant(Constant::String(text))) => words
                .iter()
                .find(|word| word.value == *text)
                .map(|word| Given::Word {
                    set: &named.name,
                    word,
                }),
            _ => None,
        },
        (Planned::List(_), Preset::EmptyList) => Some(Given::List),
        (Planned::Map(_), Preset::EmptyMap) => Some(Given::Map),
        (Planned::Boolean, Preset::Constant(Constant::Bool(value))) => Some(Given::Boolean(*value)),
        (Planned::String, Preset::Constant(Constant::String(text))) => Some(Given::String(text)),
        (Planned::Integer(width), Preset::Constant(Constant::Number(written))) => {
            let value = written.parse::<i64>().ok().filter(|_| whole(written))?;
            width.holds(value).then_some(Given::Integer(value))
        }
        // One past what a double holds is none a language writes as it is.
        (Planned::Number, Preset::Constant(Constant::Number(written))) => written
            .parse::<f64>()
            .is_ok_and(f64::is_finite)
            .then_some(Given::Number(written)),
        _ => None,
    }
}
