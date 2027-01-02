//! The blocks of a component of Vue, for what the facts leave out.
//!
//! The facts of a component are those of its scripts and its template. A
//! block of the component's own, such as the messages of an `<i18n>` block,
//! is in a language that is not read here, and a caller reads it from where
//! this says it is.

use super::element::quoted;
use super::parts::{Component, Part, Top};
use crate::markup::Attribute;
use crate::{Lines, Location, Text};

/// One block at the top of a component of Vue: `<template>`, `<script>`,
/// `<style>`, or one of the component's own, such as `<i18n>`.
///
/// What HTML escapes in a value of an attribute is left as it is written.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Block {
    /// The name of its tag.
    pub name: String,
    /// The attributes of its opening tag, in their order, each with its value
    /// where it has one.
    pub attributes: Vec<(String, Option<Text>)>,
    /// The whole block, from its opening tag to the end of its closing tag.
    pub at: Location,
    /// What is between its tags. A block that closes itself, `<i18n />`, has
    /// nothing there.
    pub inside: Location,
}

impl Block {
    /// The value of the attribute `name`, where the block has it with one.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<&Text> {
        let found = self.attributes.iter().find(|(named, _)| named == name);
        found.and_then(|(_, value)| value.as_ref())
    }
}

/// The blocks at the top of a component of Vue, in their order.
///
/// They are where the [`read`](super::read) of a component finds them: a
/// template ends at the `</template>` that matches it, every other block at
/// the first tag that closes it. One that is never closed runs to the end.
///
/// ```
/// use lunarlight_facts::script;
///
/// let source = "<script setup>\nconst { t } = useI18n()\n</script>\n<i18n locale=\"en\">{ \"pay\": \"Pay\" }</i18n>";
/// let blocks = script::blocks(source);
///
/// let messages = &blocks[1];
/// assert_eq!(messages.name, "i18n");
/// assert_eq!(messages.attribute("locale").and_then(|locale| locale.value()), Some("en"));
/// assert_eq!(messages.inside.text(source), Some("{ \"pay\": \"Pay\" }"));
/// ```
#[must_use]
pub fn blocks(source: &str) -> Vec<Block> {
    let lines = Lines::new(source);
    let block = |part: Part<Top<'_>>| {
        let Top::Block { tag, inside, .. } = part.what else {
            return None;
        };
        let attribute = |held: &Attribute| {
            let value = held.value.clone();
            let value = value.map(|value| quoted(source.get(value).unwrap_or_default()));
            (held.name(source).to_owned(), value)
        };
        Some(Block {
            name: tag.name.to_owned(),
            attributes: tag.attributes.iter().map(attribute).collect(),
            at: lines.locate(part.bytes),
            inside: lines.locate(inside),
        })
    };
    Component { source, at: 0 }.filter_map(block).collect()
}

#[cfg(test)]
mod tests;
