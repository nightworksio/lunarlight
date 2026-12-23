//! The shared vectors of `vectors/codegen/`, run through this crate.
//!
//! # The shapes
//!
//! A language is `rust`, `typescript`, `php` or `python`; a place `type`,
//! `function`, `variable` or `member`; a casing `camel`, `kebab`,
//! `pascal`, `screaming_snake` or `snake`. Every answer is `ok` but a
//! generator's, which alone refuses an input.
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
//! - `scope/<language>/…`: `input` is `{ "language", "place", "steps" }`,
//!   with `folded` (`false` where it is left out), `keeping` (a list of
//!   names, none where it is left out), and `names` and `length`, the
//!   scope's bounds, its own where they are left out. Each step is an
//!   object of one key, the scope's call: `numbered`, with `{ "name",
//!   "casing", "source" }`, a name that is cased, or `reported`, with
//!   `{ "text", "casing", "source" }`, a text the scope cases.
//!   `expect` is `{ "ok": { "answers": [...] } }`, an answer for each step:
//!   `{ "named": { "name", "wanted", "first" } }` for a name that is taken,
//!   `wanted` and `first` null where it yielded to none, or `{ "unnamed":
//!   { "kind", "name", "source", "first", "most", "held" } }` for one that
//!   is not: `source` is the one given no name, `first` the one that has
//!   it, `held` the character a name would lose, and each but `source` is
//!   null where the kind has none.
//!   `unicode-17` holds texts with a letter, a number or a mark that
//!   Unicode 17.0 or 16.0 added, which a name would lose, and a sign of
//!   each that it would not, beside characters every version has, so a
//!   scope that asks an older Unicode answers otherwise.
//! - `property/…`: `input` is `{ "name" }`, with `quote` and `ascii` as a
//!   literal's, and `expect` is `{ "ok": { "property" } }`, the name as
//!   TypeScript writes a property's: bare, quoted or computed.
//! - `doc/<language>/…`: `input` is `{ "language" }` and one of `inert`
//!   and `span`, a text, and `expect` is `{ "ok": { "text", "doc" } }`:
//!   the text as that call writes it, and the doc comment the language's
//!   writer makes of that. Here each is read back as Markdown with
//!   GitHub's extensions too: an inert text is paragraphs of its own
//!   characters and nothing else, and a span is its text as code.
//! - `writer/…`: `input` is `{ "language", "steps" }`, with `indent`
//!   (`{ "spaces": <n> }` or `"tab"`, the language's own where it is left
//!   out). Each step is an object of one key, the writer's call: `line`,
//!   `open`, `close`, `doc`, `module_doc` or `comment`, with a text, or
//!   `blank`, `indent` or `dedent`, with `null`. `expect` is
//!   `{ "ok": { "text" } }`, what was written.
//! - `generate/<language>/…`: `input` is `{ "language", "documents" }`,
//!   with `entry`, `root`, `namespace`, `numbered`, `open`, `shapes` and
//!   `live_markdown`. `documents`
//!   is a list of `[name, text]` pairs, the schema's documents as
//!   `lunarlight-schema`'s vectors give them, read from `entry`, or from the
//!   first where it is left out; `root` and `namespace` are the generator's,
//!   its own where they are left out. `numbered` has it number a name taken
//!   twice, `open` write open types, and `shapes` write PHP as phpstan's types
//!   of arrays, and `live_markdown` write each description as the Markdown
//!   it is, each `false` where it is left out. `expect`
//!   is `{ "ok": { "files": [...] } }`, each file `{ "path", "text" }`, in
//!   the order of their paths, each read back by its language's grammar, and
//!   each doc comment of Rust read as Markdown, which finds no block of code
//!   in one, or
//!   `{ "error": "collided" }` where two names are written alike.
//!   `collisions` (`false` where it is left out) asks for each of those in
//!   its place, as `{ "ok": { "collisions": [...] } }`: `{ "name",
//!   "within", "first", "second" }`, `within` and `first` null where there
//!   is none.

#[cfg(test)]
mod runner {
    use lunarlight_codegen::{
        Casing, Collided, File, Generator, Indent, Language, Place, Quote, Scope, Style, Unkept,
        Unnamed, Writer, inert, property, span, words,
    };
    use lunarlight_schema::{Limits, Schema};
    use lunarlight_testkit::vectors::Vector;
    use markdown::mdast::Node;
    use markdown::{ParseOptions, to_mdast};
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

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
    struct Property {
        name: String,
        #[serde(default)]
        quote: Option<String>,
        #[serde(default)]
        ascii: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Documented {
        language: String,
        #[serde(default)]
        inert: Option<String>,
        #[serde(default)]
        span: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        language: String,
        #[serde(default)]
        indent: Option<Json>,
        steps: Vec<Map<String, Json>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Scoped {
        language: String,
        place: String,
        #[serde(default)]
        folded: bool,
        #[serde(default)]
        keeping: Vec<String>,
        #[serde(default)]
        names: Option<usize>,
        #[serde(default)]
        length: Option<usize>,
        steps: Vec<Step>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "snake_case")]
    enum Step {
        Numbered {
            name: String,
            casing: String,
            source: String,
        },
        Reported {
            text: String,
            casing: String,
            source: String,
        },
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Generated {
        language: String,
        documents: Vec<(String, String)>,
        #[serde(default)]
        entry: Option<String>,
        #[serde(default)]
        root: Option<String>,
        #[serde(default)]
        namespace: Option<String>,
        #[serde(default)]
        numbered: Option<bool>,
        #[serde(default)]
        collisions: Option<bool>,
        #[serde(default)]
        open: Option<bool>,
        #[serde(default)]
        shapes: Option<bool>,
        #[serde(default)]
        live_markdown: Option<bool>,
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

    /// The style that prefers `quote`, the double one where there is none,
    /// and writes ASCII alone where `ascii`.
    fn styled(quote: Option<&str>, ascii: bool) -> Style {
        let quote = match quote {
            None | Some("double") => Quote::Double,
            Some("single") => Quote::Single,
            Some(other) => panic!("no quote `{other}`"),
        };
        Style::default().prefer(quote).ascii(ascii)
    }

    fn literal(input: Json) -> Json {
        let input: Literal = serde_json::from_value(input).unwrap();
        let style = styled(input.quote.as_deref(), input.ascii);
        json!({ "literal": language(&input.language).literal(&input.text, style) })
    }

    fn named(input: Json) -> Json {
        let input: Property = serde_json::from_value(input).unwrap();
        let style = styled(input.quote.as_deref(), input.ascii);
        json!({ "property": property(&input.name, style) })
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

    /// What stands in the paragraphs Markdown, with GitHub's extensions,
    /// reads `written` as, which is paragraphs and nothing else.
    fn paragraphs(written: &str) -> Vec<Node> {
        let Node::Root(root) = to_mdast(written, &ParseOptions::gfm()).unwrap() else {
            panic!("{written:?} has no root");
        };
        let within = root.children.into_iter().flat_map(|block| match block {
            Node::Paragraph(paragraph) => paragraph.children,
            other => panic!("{written:?} is read as {other:?}"),
        });
        within.collect()
    }

    /// `text` without its white space, which Markdown keeps as it sees fit
    /// around a line, and with the character Markdown reads a NUL as.
    fn unspaced(text: &str) -> String {
        let read = text.replace('\0', "\u{fffd}");
        read.chars().filter(|one| !one.is_whitespace()).collect()
    }

    fn documented(input: Json) -> Json {
        let input: Documented = serde_json::from_value(input).unwrap();
        let text = match (&input.inert, &input.span) {
            (Some(given), None) => {
                let written = inert(given);
                let read: String = paragraphs(&written)
                    .into_iter()
                    .map(|node| match node {
                        Node::Text(text) => text.value,
                        other => panic!("{written:?} is read as {other:?}"),
                    })
                    .collect();
                assert_eq!(unspaced(&read), unspaced(given), "{written:?}");
                written
            }
            (None, Some(given)) => {
                let written = span(given);
                let line = given.replace("\r\n", "\n").replace('\r', "\n");
                let code = line.strip_suffix('\n').unwrap_or(&line).replace('\n', " ");
                let code = if code.is_empty() {
                    " ".to_owned()
                } else {
                    code
                };
                match paragraphs(&written).as_slice() {
                    [Node::InlineCode(read)] => assert_eq!(read.value, code, "{written:?}"),
                    other => panic!("{written:?} is read as {other:?}"),
                }
                written
            }
            other => panic!("a doc is of `inert` or of `span`: {other:?}"),
        };
        let mut writer = Writer::new(language(&input.language));
        writer.doc(&text);
        json!({ "text": text, "doc": writer.finish() })
    }

    fn scoped(input: Json) -> Json {
        let input: Scoped = serde_json::from_value(input).unwrap();
        let (language, place) = (language(&input.language), place(&input.place));
        let mut scope = if input.folded {
            Scope::folded(language, place)
        } else {
            Scope::new(language, place)
        };
        let keeping: Vec<&str> = input.keeping.iter().map(String::as_str).collect();
        scope = scope.keeping(&keeping).bounded(
            input.names.unwrap_or(Scope::NAMES),
            input.length.unwrap_or(Scope::LENGTH),
        );
        let answers: Vec<Json> = input
            .steps
            .iter()
            .map(|step| {
                let taken = match step {
                    Step::Numbered {
                        name,
                        casing: joined,
                        source,
                    } => scope.numbered(name, casing(joined), source),
                    Step::Reported {
                        text,
                        casing: cased,
                        source,
                    } => scope.reported(text, casing(cased), source),
                };
                match taken {
                    Ok(named) => json!({ "named": {
                        "name": named.name(),
                        "wanted": named.wanted(),
                        "first": named.first(),
                    } }),
                    Err(unnamed) => refused(&unnamed),
                }
            })
            .collect();
        json!({ "answers": answers })
    }

    fn refused(unnamed: &Unnamed) -> Json {
        json!({ "unnamed": {
            "kind": unnamed.kind(),
            "name": unnamed.name(),
            "source": unnamed.refused(),
            "first": unnamed.first(),
            "most": unnamed.most(),
            "held": unnamed.held().map(String::from),
        } })
    }

    fn generated(input: Json) -> Json {
        let input: Generated = serde_json::from_value(input).unwrap();
        let documents: Vec<(&str, &str)> = input
            .documents
            .iter()
            .map(|(name, text)| (name.as_str(), text.as_str()))
            .collect();
        let entry = input
            .entry
            .as_deref()
            .unwrap_or_else(|| documents.first().map_or("", |(name, _)| *name));
        let model = Schema::read_all(entry, &documents, &Limits::new())
            .and_then(|schema| schema.model())
            .unwrap();
        let mut generator = Generator::new(language(&input.language));
        if let Some(root) = &input.root {
            generator = generator.root(root);
        }
        if let Some(namespace) = &input.namespace {
            generator = generator.namespace(namespace);
        }
        if input.numbered == Some(true) {
            generator = generator.numbered();
        }
        if input.open == Some(true) {
            generator = generator.open();
        }
        if input.shapes == Some(true) {
            generator = generator.shapes();
        }
        if input.live_markdown == Some(true) {
            generator = generator.live_markdown();
        }
        let kept = match generator.kept(&model, grammar(generator.language())) {
            Ok(kept) => kept,
            Err(Unkept::Collided(collided)) if input.collisions == Some(true) => {
                return told(&collided);
            }
            Err(Unkept::Collided(collided)) => return json!({ "error": collided.kind() }),
            Err(unread) => panic!("{unread}"),
        };
        if generator.language() == Language::Rust {
            kept.iter().for_each(unblocked);
        }
        let files: Vec<Json> = kept
            .iter()
            .map(|file| json!({ "path": file.path(), "text": file.text() }))
            .collect();
        json!({ "ok": { "files": files } })
    }

    fn told(collided: &Collided) -> Json {
        let collisions: Vec<Json> = collided
            .collisions()
            .iter()
            .map(|collision| {
                json!({
                    "name": collision.name(),
                    "within": collision.within(),
                    "first": collision.first(),
                    "second": collision.second(),
                })
            })
            .collect();
        json!({ "ok": { "collisions": collisions } })
    }

    /// The grammar of `language`, which reads back every file written in it. Python's is its own
    /// `ast`, in the TypeScript package's tests, which read the same vectors.
    /// Whether Markdown reads a block of code in `node` or anywhere in it.
    fn coded(node: &Node) -> bool {
        matches!(node, Node::Code(_))
            || node
                .children()
                .is_some_and(|within| within.iter().any(coded))
    }

    /// Whether Markdown reads a block of code in `text`.
    fn blocked(text: &str) -> bool {
        coded(&to_mdast(text, &ParseOptions::gfm()).unwrap())
    }

    /// Holds `file`, one of Rust, to what keeps a description from being
    /// run: Markdown reads no block of code in any of its doc comments, each
    /// as rustdoc is handed it, and rustdoc compiles and runs every block it
    /// reads as Rust, as a test of the crate the file is in.
    fn unblocked(file: &File) {
        let mut comment: Vec<&str> = Vec::new();
        let lines = file.text().lines().map(str::trim_start);
        // A line of no doc comment ends the one before it, and so does the
        // end of the file.
        for line in lines.chain(std::iter::once("")) {
            if let Some(said) = line.strip_prefix("///") {
                comment.push(said.strip_prefix(' ').unwrap_or(said));
                continue;
            }
            assert!(
                !blocked(&comment.join("\n")),
                "{} holds a block of code: {comment:?}",
                file.path()
            );
            comment.clear();
        }
    }

    #[test]
    fn markdown_reads_a_block_of_code_wherever_one_stands() {
        for text in [
            "```\nx\n```",
            "~~~~ rust\nx",
            "a\n\n    x",
            "\tx",
            "> ```\n> x",
            ">     x",
            "- ```\n  x",
            "- a\n\n      x",
            "-\t\tx",
            "1.     x",
        ] {
            assert!(blocked(text), "{text:?}");
        }
        for text in ["a `b` ``c``", "a\n    b", "   x", "\\`\\`\\`\nx", ">   x"] {
            assert!(!blocked(text), "{text:?}");
        }
    }

    fn grammar(language: Language) -> fn(&File) -> Result<(), String> {
        match language {
            Language::Rust => |file| {
                syn::parse_file(file.text())
                    .map(drop)
                    .map_err(|error| error.to_string())
            },
            Language::TypeScript => |file| {
                let allocator = oxc_allocator::Allocator::default();
                let source = oxc_span::SourceType::ts();
                let read = oxc_parser::Parser::new(&allocator, file.text(), source).parse();
                let wrong = read.diagnostics.iter().count();
                if read.fatal_error || wrong > 0 {
                    return Err(format!("{wrong} diagnostics"));
                }
                Ok(())
            },
            Language::Php => |file| {
                let read = php_rs_parser::parse(file.text());
                if read.errors.is_empty() {
                    Ok(())
                } else {
                    Err(format!("{} errors", read.errors.len()))
                }
            },
            _ => |_| Ok(()),
        }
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
            Some("property") => named(input),
            Some("doc") => documented(input),
            Some("scope") => scoped(input),
            Some("writer") => written(input),
            Some("generate") => return generated(input),
            _ => panic!("{case}: no such kind of case"),
        };
        json!({ "ok": answer })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/codegen"),
            "codegen",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
