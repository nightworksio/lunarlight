//! The blocks of a component of Vue, for what the facts leave out.
//!
//! The facts of a component are those of its scripts and its template. A
//! block of the component's own, such as the messages of an `<i18n>` block,
//! is in a language that is not read here, and a caller reads it from where
//! this says it is.

use super::element::quoted;
use super::vue::opening;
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
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = next(source, at, "<") {
        at = if follows(source, open, "<!--") {
            after(source, open, "-->")
        } else if let Some(tag) = opening(source, open) {
            let start = tag.end;
            let language = tag.attributes.iter().find(|held| held.name == "lang");
            let language = language.and_then(|held| held.value.clone());
            let language = language.map(|value| quoted(source.get(value).unwrap_or_default()));
            let html = language
                .as_ref()
                .is_none_or(|language| language.value() == Some("html"));
            let stop = if tag.empty {
                start
            } else if tag.name == "template" && html {
                template_end(source, start)
            } else {
                next(source, start, &format!("</{}", tag.name)).unwrap_or(source.len())
            };
            let end = if tag.empty {
                start
            } else {
                after(source, stop, ">")
            };
            let attribute = |held: &super::vue::Attribute<'_>| {
                let value = held.value.clone();
                let value = value.map(|value| quoted(source.get(value).unwrap_or_default()));
                (held.name.to_owned(), value)
            };
            found.push(Block {
                name: tag.name.to_owned(),
                attributes: tag.attributes.iter().map(attribute).collect(),
                at: lines.locate(open..end),
                inside: lines.locate(start..stop),
            });
            end
        } else {
            open.saturating_add(1)
        };
    }
    found
}

/// Where the `</template>` is that closes the template whose inside starts
/// at `start`, or the end. Its text and expressions are passed over as the
/// reader passes over them, so that a tag in a text is none.
fn template_end(source: &str, start: usize) -> usize {
    let mut at = start;
    let mut inner = 0_usize;
    while let Some(mark) = source.get(at..).and_then(|rest| rest.find(['<', '{'])) {
        let mark = at.saturating_add(mark);
        at = if follows(source, mark, "{{") {
            after(source, mark.saturating_add(2), "}}")
        } else if follows(source, mark, "<!--") {
            after(source, mark, "-->")
        } else if follows(source, mark, "</") {
            if follows(source, mark, "</template") {
                if inner == 0 {
                    return mark;
                }
                inner = inner.saturating_sub(1);
            }
            after(source, mark, ">")
        } else if let Some(tag) = opening(source, mark) {
            if tag.name == "template" && !tag.empty {
                inner = inner.saturating_add(1);
            }
            tag.end
        } else {
            mark.saturating_add(1)
        };
    }
    source.len()
}

/// Where `text` is next, from `at`.
fn next(source: &str, at: usize, text: &str) -> Option<usize> {
    Some(at.saturating_add(source.get(at..)?.find(text)?))
}

/// Whether `text` is at `at`.
fn follows(source: &str, at: usize, text: &str) -> bool {
    source.get(at..).is_some_and(|rest| rest.starts_with(text))
}

/// The byte after the next `text` from `at`, or the end.
fn after(source: &str, at: usize, text: &str) -> usize {
    next(source, at, text).map_or(source.len(), |found| found.saturating_add(text.len()))
}

#[cfg(test)]
mod tests;
