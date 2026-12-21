//! The shared vectors of `vectors/xml/`, run through this crate.
//!
//! They hold what `HtmlEscape` writes: text and a value for HTML, and
//! element text alone, which needs less escaped than a value does.
//!
//! # The shapes
//!
//! - `html/escape/…`: `input` is `{ "text", "quotes", "controls" }`, the
//!   text, and, where they are given, whether `"` and `'` are escaped
//!   (`true` left out) and what a control character is written as, `kept`
//!   (left out) or `dropped`. `expect` is `{ "ok": <text written> }`: `&`
//!   as `&amp;`, `<` as `&lt;`, `>` as `&gt;`, and with the quotes `"` as
//!   `&quot;` and `'` as `&#39;`.
//! - `html/text/…`: `input` is `{ "text", "controls" }`, as above.
//!   `expect` is `{ "ok": <text written> }`: `&` as `&amp;` and `<` as
//!   `&lt;`, every other character as it is.
//! - `html/tree/…`: `input` is `{ "text" }`, a document read as HTML, as
//!   deep as 128 elements. `expect` is `{ "ok": [<part>, …] }`, what the
//!   document says in order, without where: each element as `<` and its
//!   name, then each attribute as `@`, its name, `=` and its value, and its
//!   end as `>`; text and CDATA side by side as one `t` and what they say;
//!   a comment as `!`, an instruction as `?` and a document type as `d`,
//!   each with what it holds. These cases need the crate's `html` feature.
//!
//! A control character is a C0 control other than the tab, the line feed,
//! the form feed and the carriage return, or one of `U+007F` to `U+009F`.
//! Nothing is refused, so no case expects an error.
//!
//! # Where the cases come from
//!
//! Each was written by hand from WHATWG's HTML Living Standard: which
//! characters begin a reference, a tag or the end of a value, and which are
//! control characters it takes in no spelling. Python's `html.unescape`
//! reads each text written with no control character left in it back as
//! the text given, less the controls dropped.
//! Each tree was worked out by hand from the same standard's tokenizer and
//! tree construction: a character reference gives the tree the characters
//! it says, and space in `head` or `colgroup` stays in it.

#[cfg(test)]
mod runner {
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_xml::{Controls, HtmlEscape};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize, Clone, Copy, Default)]
    #[serde(rename_all = "snake_case")]
    enum Kept {
        #[default]
        Kept,
        Dropped,
    }

    impl From<Kept> for Controls {
        fn from(kept: Kept) -> Self {
            match kept {
                Kept::Kept => Self::Kept,
                Kept::Dropped => Self::Dropped,
            }
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Escaped {
        text: String,
        quotes: Option<bool>,
        #[serde(default)]
        controls: Kept,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
        #[serde(default)]
        controls: Kept,
    }

    fn escaped(input: Json, case: &str) -> Json {
        let input: Escaped =
            serde_json::from_value(input).unwrap_or_else(|error| panic!("{case}: {error}"));
        let escape = HtmlEscape::new()
            .quotes(input.quotes.unwrap_or(true))
            .controls(input.controls.into());
        json!({ "ok": escape.escape(&input.text) })
    }

    fn text(input: Json, case: &str) -> Json {
        let input: Text =
            serde_json::from_value(input).unwrap_or_else(|error| panic!("{case}: {error}"));
        let escape = HtmlEscape::new().controls(input.controls.into());
        json!({ "ok": escape.text(&input.text) })
    }

    fn answer(case: &str, input: Json) -> Json {
        #[cfg(feature = "html")]
        if case.starts_with("html/tree/") {
            return tree::read(input, case);
        }
        if case.starts_with("html/escape/") {
            escaped(input, case)
        } else if case.starts_with("html/text/") {
            text(input, case)
        } else {
            panic!("{case}: no such kind of case")
        }
    }

    /// The cases of `html/tree/`: a document read as HTML, as it says.
    #[cfg(feature = "html")]
    mod tree {
        use lunarlight_xml::{Element, Node, Options, parse};
        use serde::Deserialize;
        use serde_json::{Value as Json, json};

        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Tree {
            text: String,
        }

        pub(super) fn read(input: Json, case: &str) -> Json {
            let input: Tree =
                serde_json::from_value(input).unwrap_or_else(|error| panic!("{case}: {error}"));
            let document = parse(&input.text, Options::new(128).html())
                .unwrap_or_else(|error| panic!("{case}: {error}"));
            let mut said = Said::default();
            said.nodes(document.before());
            said.element(document.root());
            said.nodes(document.after());
            json!({ "ok": said.done() })
        }

        /// The parts said so far, and the run of text not yet ended.
        #[derive(Default)]
        struct Said {
            parts: Vec<String>,
            run: String,
        }

        impl Said {
            fn nodes(&mut self, nodes: &[Node<'_>]) {
                for node in nodes {
                    match node {
                        Node::Text(text) | Node::CData(text) => self.run.push_str(text.as_str()),
                        Node::Element(element) => self.element(element),
                        Node::Comment(markup) => self.part(format!("!{}", markup.as_str())),
                        Node::Instruction(markup) => self.part(format!("?{}", markup.as_str())),
                        Node::Doctype(markup) => self.part(format!("d{}", markup.as_str())),
                    }
                }
            }

            fn element(&mut self, element: &Element<'_>) {
                self.part(format!("<{}", element.name()));
                for attribute in element.attributes() {
                    self.parts
                        .push(format!("@{}={}", attribute.name(), attribute.value()));
                }
                self.nodes(element.content());
                self.part(">".to_owned());
            }

            /// Ends the run of text before `part`, which follows it.
            fn part(&mut self, part: String) {
                self.end_run();
                self.parts.push(part);
            }

            fn end_run(&mut self) {
                if !self.run.is_empty() {
                    self.parts
                        .push(format!("t{}", std::mem::take(&mut self.run)));
                }
            }

            fn done(mut self) -> Vec<String> {
                self.end_run();
                self.parts
            }
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/xml"),
            "xml",
            |case, text| {
                (cfg!(feature = "html") || !case.starts_with("html/tree/")).then_some(text)
            },
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
