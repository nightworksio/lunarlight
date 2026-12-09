//! The shared vectors of `vectors/codegen/`, run through this crate.
//!
//! # The shapes
//!
//! A language is `rust`, `typescript`, `php` or `python`; a place `type`,
//! `function`, `variable` or `member`; a casing `camel`, `kebab`,
//! `pascal`, `screaming_snake` or `snake`. Every answer is `ok`: nothing
//! here refuses an input.
//!
//! - `words/…`: `input` is `{ "text" }`, and `expect` is
//!   `{ "ok": { "words": [...] } }`, the words as the text writes them.
//! - `casing/…`: `input` is `{ "text" }`, and `expect` is
//!   `{ "ok": { "camel", "kebab", "pascal", "screaming_snake", "snake" } }`,
//!   the text in each casing.
//! - `reserved/<language>/<place>`: `input` is `{ "language", "place" }`,
//!   and `expect` is `{ "ok": { "words": [...] } }`, every word a name in
//!   that place cannot be, in the order of their bytes.
//! - `unreserved/…`: `input` is `{ "language", "place", "word" }`, and
//!   `expect` is `{ "ok": { "reserved", "name" } }`: whether the word is
//!   reserved there, and the name it is written as.
//! - `identifier/…`: `input` is `{ "language", "place", "casing", "text" }`,
//!   and `expect` is `{ "ok": { "name" } }`, the name the text gives, or
//!   `null` where it gives none.
//! - `literal/…`: `input` is `{ "language", "text" }`, with `quote`
//!   (`single` or `double`, `double` where it is left out) and `ascii`
//!   (`false` where it is left out). `expect` is `{ "ok": { "literal" } }`.
//! - `writer/…`: `input` is `{ "language", "steps" }`, with `indent`
//!   (`{ "spaces": <n> }` or `"tab"`, the language's own where it is left
//!   out). Each step is an object of one key, the writer's call: `line`,
//!   `open`, `close`, `doc`, `module_doc` or `comment`, with a text, or
//!   `blank`, `indent` or `dedent`, with `null`. `expect` is
//!   `{ "ok": { "text" } }`, what was written.

#[cfg(test)]
mod directory {
    //! `vectors/codegen/`, read when the test runs.

    /// Every vector of `vectors/codegen/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/codegen");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use lunarlight_codegen::{Casing, Indent, Language, Place, Quote, Style, Writer, words};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

    use super::directory;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Text {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reserved {
        language: String,
        place: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Unreserved {
        language: String,
        place: String,
        word: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Identifier {
        language: String,
        place: String,
        casing: String,
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Literal {
        language: String,
        text: String,
        #[serde(default)]
        quote: Option<String>,
        #[serde(default)]
        ascii: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        language: String,
        #[serde(default)]
        indent: Option<Json>,
        steps: Vec<Map<String, Json>>,
    }

    fn language(name: &str) -> Language {
        Language::named(name).unwrap_or_else(|| panic!("no language `{name}`"))
    }

    fn place(name: &str) -> Place {
        Place::ALL
            .into_iter()
            .find(|place| place.name() == name)
            .unwrap_or_else(|| panic!("no place `{name}`"))
    }

    fn casing(name: &str) -> Casing {
        Casing::named(name).unwrap_or_else(|| panic!("no casing `{name}`"))
    }

    fn cased(input: Json) -> Json {
        let Text { text } = serde_json::from_value(input).unwrap();
        let mut answer = Map::new();
        for casing in Casing::ALL {
            answer.insert(casing.name().to_owned(), json!(casing.of(&text)));
        }
        Json::Object(answer)
    }

    fn literal(input: Json) -> Json {
        let input: Literal = serde_json::from_value(input).unwrap();
        let quote = match input.quote.as_deref() {
            None | Some("double") => Quote::Double,
            Some("single") => Quote::Single,
            Some(other) => panic!("no quote `{other}`"),
        };
        let style = Style::default().prefer(quote).ascii(input.ascii);
        json!({ "literal": language(&input.language).literal(&input.text, style) })
    }

    fn written(input: Json) -> Json {
        let input: Written = serde_json::from_value(input).unwrap();
        let language = language(&input.language);
        let mut writer = match input.indent {
            None => Writer::new(language),
            Some(Json::String(tab)) if tab == "tab" => Writer::indented(language, Indent::Tab),
            Some(spaces) => {
                let spaces = spaces.get("spaces").and_then(Json::as_u64).unwrap();
                Writer::indented(language, Indent::Spaces(u8::try_from(spaces).unwrap()))
            }
        };
        for step in input.steps {
            assert_eq!(step.len(), 1, "a step is one call: {step:?}");
            let (call, value) = step.into_iter().next().unwrap();
            let text = value.as_str().unwrap_or_default();
            match call.as_str() {
                "line" => writer.line(text),
                "open" => writer.open(text),
                "close" => writer.close(text),
                "doc" => writer.doc(text),
                "module_doc" => writer.module_doc(text),
                "comment" => writer.comment(text),
                "blank" => writer.blank(),
                "indent" => writer.indent(),
                "dedent" => writer.dedent(),
                other => panic!("no step `{other}`"),
            };
        }
        json!({ "text": writer.finish() })
    }

    fn answer(case: &str, input: Json) -> Json {
        let answer = match case.split('/').next() {
            Some("words") => {
                let Text { text } = serde_json::from_value(input).unwrap();
                json!({ "words": words(&text) })
            }
            Some("casing") => cased(input),
            Some("reserved") => {
                let input: Reserved = serde_json::from_value(input).unwrap();
                json!({ "words": language(&input.language).reserved(place(&input.place)) })
            }
            Some("unreserved") => {
                let input: Unreserved = serde_json::from_value(input).unwrap();
                let (language, place) = (language(&input.language), place(&input.place));
                json!({
                    "reserved": language.is_reserved(&input.word, place),
                    "name": language.unreserved(&input.word, place),
                })
            }
            Some("identifier") => {
                let input: Identifier = serde_json::from_value(input).unwrap();
                let name = language(&input.language).identifier(
                    &input.text,
                    casing(&input.casing),
                    place(&input.place),
                );
                json!({ "name": name })
            }
            Some("literal") => literal(input),
            Some("writer") => written(input),
            _ => panic!("{case}: no such kind of case"),
        };
        json!({ "ok": answer })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "codegen");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
