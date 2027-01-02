//! Where each block of a component is.

use super::*;
use crate::Quote;

/// The blocks of `source`, as their name, all of them and what is inside.
fn found(source: &str) -> Vec<(String, &str, &str)> {
    let blocks = blocks(source).into_iter();
    let block = |block: Block| {
        let at = block.at.text(source).unwrap();
        let inside = block.inside.text(source).unwrap();
        (block.name, at, inside)
    };
    blocks.map(block).collect()
}

/// A block as [`found`] writes it.
fn block<'source>(
    name: &str,
    at: &'source str,
    inside: &'source str,
) -> (String, &'source str, &'source str) {
    (name.to_owned(), at, inside)
}

#[test]
fn every_block_at_the_top_is_found_with_what_is_in_it() {
    let source = "<!-- <i18n>no</i18n> -->\n<template>\n  <p>{{ t('a') }}</p>\n</template>\n\n<script setup lang=\"ts\">\nconst a = 1 < 2\n</script>\n<style scoped>p { b: c }</style>\n<i18n locale='en' lang=json global>\n{ \"a\": \"A\" }\n</i18n >";
    assert_eq!(
        found(source),
        [
            block(
                "template",
                "<template>\n  <p>{{ t('a') }}</p>\n</template>",
                "\n  <p>{{ t('a') }}</p>\n"
            ),
            block(
                "script",
                "<script setup lang=\"ts\">\nconst a = 1 < 2\n</script>",
                "\nconst a = 1 < 2\n"
            ),
            block("style", "<style scoped>p { b: c }</style>", "p { b: c }"),
            block(
                "i18n",
                "<i18n locale='en' lang=json global>\n{ \"a\": \"A\" }\n</i18n >",
                "\n{ \"a\": \"A\" }\n"
            ),
        ]
    );
    let blocks = blocks(source);
    let messages = blocks.last().unwrap();
    let attributes: Vec<_> = (messages.attributes.iter())
        .map(|(name, value)| {
            (
                name.as_str(),
                value
                    .as_ref()
                    .map(|value| (value.quote, value.value().unwrap())),
            )
        })
        .collect();
    assert_eq!(
        attributes,
        [
            ("locale", Some((Quote::Single, "en"))),
            ("lang", Some((Quote::Bare, "json"))),
            ("global", None),
        ]
    );
    assert_eq!(
        messages.attribute("locale").and_then(Text::value),
        Some("en")
    );
    assert_eq!(messages.attribute("global"), None);
    assert_eq!(messages.attribute("src"), None);
    assert_eq!(
        (
            messages.inside.position.line,
            messages.inside.position.column
        ),
        (10, 36)
    );
    let script = blocks.get(1).unwrap();
    assert_eq!(
        script.attribute("lang").map(|lang| lang.quote),
        Some(Quote::Double)
    );
}

#[test]
fn a_template_ends_at_the_tag_that_matches_it() {
    let inner = "<template v-if=\"a\"><b/></template><template #c />{{ '</template>' }}<!-- </template> --></p>";
    let source = format!("<template>{inner}</template><i18n>{{}}</i18n>");
    let found = found(&source);
    assert_eq!(found.first().map(|block| block.2), Some(inner));
    assert_eq!(found.get(1), Some(&block("i18n", "<i18n>{}</i18n>", "{}")));
}

#[test]
fn a_template_in_another_language_ends_at_the_first_tag_that_closes_it() {
    let source = "<template lang=\"pug\">p <template></template>x</template>";
    assert_eq!(
        found(source),
        [block(
            "template",
            "<template lang=\"pug\">p <template></template>",
            "p <template>"
        )]
    );
    let html = "<template lang='html'><template></template></template>";
    assert_eq!(
        found(html).first().map(|block| block.2),
        Some("<template></template>")
    );
}

#[test]
fn a_block_that_closes_itself_has_nothing_in_it() {
    let source = "<i18n src=\"./a.json\" /><style>a</style>";
    let blocks = blocks(source);
    let messages = blocks.first().unwrap();
    assert_eq!(messages.at.text(source), Some("<i18n src=\"./a.json\" />"));
    assert_eq!((messages.inside.start, messages.inside.end), (23, 23));
    assert_eq!(blocks.len(), 2);
}

#[test]
fn what_is_never_closed_runs_to_the_end() {
    assert_eq!(
        found("<i18n>{ \"a\": 1 }"),
        [block("i18n", "<i18n>{ \"a\": 1 }", "{ \"a\": 1 }")]
    );
    assert_eq!(
        found("<i18n>a</i18n"),
        [block("i18n", "<i18n>a</i18n", "a")]
    );
    assert_eq!(
        found("<i18n locale=\"en"),
        [block("i18n", "<i18n locale=\"en", "")]
    );
    assert_eq!(
        found("<template>{{ a </template>"),
        [block(
            "template",
            "<template>{{ a </template>",
            "{{ a </template>"
        )]
    );
    assert_eq!(
        found("<template><!-- </template>"),
        [block(
            "template",
            "<template><!-- </template>",
            "<!-- </template>"
        )]
    );
    assert_eq!(found("<!-- <i18n></i18n>"), []);
}

#[test]
fn what_opens_no_tag_is_no_block() {
    assert_eq!(
        found("a < b <1> </i18n> <i18n>c</i18n>"),
        [block("i18n", "<i18n>c</i18n>", "c")]
    );
    assert_eq!(
        found("<template>a < b { c } </i18n></template>")
            .first()
            .map(|block| block.2),
        Some("a < b { c } </i18n>")
    );
    assert_eq!(found(""), []);
}

#[test]
fn a_tag_inside_a_closing_tag_is_no_block() {
    let source = "<script>f()</script <script lang=\"coffee\">g()</script>";
    let first = "<script>f()</script <script lang=\"coffee\">";
    assert_eq!(found(source), [block("script", first, "f()")]);
}

#[test]
fn the_name_of_an_attribute_may_start_with_an_equals_sign() {
    // As in HTML, an `=` where a name starts is part of the name.
    let blocks = blocks("<i18n =a b>x</i18n>");
    let names: Vec<_> = (blocks.first().unwrap().attributes.iter())
        .map(|(name, value)| (name.as_str(), value.is_some()))
        .collect();
    assert_eq!(names, [("=a", false), ("b", false)]);
}
