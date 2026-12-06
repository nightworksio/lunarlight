//! The shared vectors of `vectors/markdown/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A vector's case says what it reads.
//!
//! - `parse/…`: `input` is `{ "text", "syntax", "front_matter", "limits" }`,
//!   where `syntax` lists `"gfm"` and `"mdx"`, or neither, for `CommonMark`
//!   alone, and `front_matter` and `limits` may be left out. `expect` is
//!   `{ "ok": { "front_matter", "tree" } }`: where the front matter is, as
//!   `front/read` writes it without its fields, or `null`, and every node
//!   in the order it is written, as `"<type> <start>..<end>"`, indented two
//!   spaces for each node it is in. A type is mdast's name for it.
//! - `front/read/…`: `input` is `{ "text", "limits" }`. `expect` is
//!   `{ "ok": null }` when the text has no front matter, and otherwise
//!   `{ "ok": { "language", "whole", "inner", "fields" } }`, with each field
//!   as `{ "path", "value", "at", "style" }`.
//! - `front/write/…`: `input` is `{ "text", "path", "value", "limits" }`,
//!   and `expect` is `{ "ok": "<the text with the value written>" }`.
//!
//! A range is `[start, end]`, in bytes from 0. `limits` is
//! `{ "bytes", "depth" }`; without it, the default limits hold. An error
//! is its kind.

#[cfg(test)]
mod embedded {
    //! `vectors/markdown/`, as it was when the test was built.

    use include_dir::{Dir, DirEntry, include_dir};

    static DIRECTORY: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/markdown");

    /// Every `.json` file under `directory`, as its case and its text.
    fn files(directory: &'static Dir) -> Vec<(String, &'static str)> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file) => vec![(
                    file.path().with_extension("").display().to_string(),
                    file.contents_utf8().unwrap(),
                )],
            })
            .collect()
    }

    /// Every vector of `vectors/markdown/`.
    pub(crate) fn vectors() -> Vec<(String, &'static str)> {
        files(&DIRECTORY)
    }
}

#[cfg(test)]
mod runner {
    use lunarlight_markdown::mdast::Node;
    use lunarlight_markdown::{Error, Field, FrontMatter, Language, Limits, Options, Style, parse};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::embedded;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Input,
        expect: Json,
    }

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: String,
        #[serde(default)]
        syntax: Vec<Syntax>,
        #[serde(default)]
        front_matter: bool,
        limits: Option<Bounds>,
        path: Option<Vec<String>>,
        value: Option<String>,
    }

    /// A syntax beside `CommonMark`.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Syntax {
        Gfm,
        Mdx,
    }

    /// The limits a vector reads within.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: usize,
        depth: usize,
    }

    impl Input {
        fn limits(&self) -> Limits {
            self.limits.map_or_else(Limits::default, |bounds| {
                Limits::new(bounds.bytes, bounds.depth)
            })
        }
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let answered = if case.starts_with("parse/") {
            parsed(input)
        } else if case.starts_with("front/read/") {
            read(input)
        } else if case.starts_with("front/write/") {
            written(input)
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind().name() }),
        }
    }

    fn parsed(input: &Input) -> Result<Json, Error> {
        let mut options = Options::new().limits(input.limits());
        for syntax in &input.syntax {
            options = match syntax {
                Syntax::Gfm => options.gfm(),
                Syntax::Mdx => options.mdx(),
            };
        }
        if input.front_matter {
            options = options.front_matter();
        }
        let document = parse(&input.text, &options)?;
        let mut tree = Vec::new();
        nodes(document.tree(), 0, &mut tree);
        Ok(json!({
            "front_matter": document.front_matter().map(place),
            "tree": tree,
        }))
    }

    fn read(input: &Input) -> Result<Json, Error> {
        let Some(front) = FrontMatter::find(&input.text) else {
            return Ok(Json::Null);
        };
        let fields = front.fields(&input.text, input.limits())?;
        let mut answer = place(&front);
        answer["fields"] = fields.iter().map(field).collect();
        Ok(answer)
    }

    fn written(input: &Input) -> Result<Json, Error> {
        let front = FrontMatter::find(&input.text).expect("a vector that writes has front matter");
        let path: Vec<&str> = input
            .path
            .as_deref()
            .expect("a vector that writes names a path")
            .iter()
            .map(String::as_str)
            .collect();
        let value = input
            .value
            .as_deref()
            .expect("a vector that writes has a value");
        front
            .set(&input.text, &path, value, input.limits())
            .map(Json::from)
    }

    /// Where front matter is, and what it is written in.
    fn place(front: &FrontMatter) -> Json {
        let language = match front.language() {
            Language::Yaml => "yaml",
            Language::Toml => "toml",
        };
        json!({
            "language": language,
            "whole": [front.whole().start, front.whole().end],
            "inner": [front.inner().start, front.inner().end],
        })
    }

    fn field(field: &Field) -> Json {
        let style = match field.style() {
            Style::Plain => "plain",
            Style::Single => "single",
            Style::Double => "double",
            Style::Literal => "literal",
            Style::Folded => "folded",
            Style::Basic => "basic",
            Style::LiteralString => "literal_string",
            Style::MultilineBasic => "multiline_basic",
            Style::MultilineLiteral => "multiline_literal",
        };
        json!({
            "path": field.path(),
            "value": field.value(),
            "at": [field.at().start, field.at().end],
            "style": style,
        })
    }

    /// Every node of `node`, `depth` deep, as a vector lists it.
    fn nodes(node: &Node, depth: usize, into: &mut Vec<String>) {
        let at = node.position().expect("every node has a place");
        into.push(format!(
            "{}{} {}..{}",
            "  ".repeat(depth),
            name(node),
            at.start.offset,
            at.end.offset
        ));
        for child in node.children().into_iter().flatten() {
            nodes(child, depth + 1, into);
        }
    }

    /// mdast's name for the type of `node`.
    fn name(node: &Node) -> &'static str {
        match node {
            Node::Root(_) => "root",
            Node::Blockquote(_) => "blockquote",
            Node::FootnoteDefinition(_) => "footnoteDefinition",
            Node::MdxJsxFlowElement(_) => "mdxJsxFlowElement",
            Node::List(_) => "list",
            Node::MdxjsEsm(_) => "mdxjsEsm",
            Node::Toml(_) => "toml",
            Node::Yaml(_) => "yaml",
            Node::Break(_) => "break",
            Node::InlineCode(_) => "inlineCode",
            Node::InlineMath(_) => "inlineMath",
            Node::Delete(_) => "delete",
            Node::Emphasis(_) => "emphasis",
            Node::MdxTextExpression(_) => "mdxTextExpression",
            Node::FootnoteReference(_) => "footnoteReference",
            Node::Html(_) => "html",
            Node::Image(_) => "image",
            Node::ImageReference(_) => "imageReference",
            Node::MdxJsxTextElement(_) => "mdxJsxTextElement",
            Node::Link(_) => "link",
            Node::LinkReference(_) => "linkReference",
            Node::Strong(_) => "strong",
            Node::Text(_) => "text",
            Node::Code(_) => "code",
            Node::Math(_) => "math",
            Node::MdxFlowExpression(_) => "mdxFlowExpression",
            Node::Heading(_) => "heading",
            Node::Table(_) => "table",
            Node::ThematicBreak(_) => "thematicBreak",
            Node::TableRow(_) => "tableRow",
            Node::TableCell(_) => "tableCell",
            Node::ListItem(_) => "listItem",
            Node::Definition(_) => "definition",
            Node::Paragraph(_) => "paragraph",
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let vectors = embedded::vectors();
        assert!(!vectors.is_empty(), "vectors/markdown/ holds no vector");
        let mut wrong = Vec::new();
        for (path, text) in vectors {
            let vector: Vector =
                serde_json::from_str(text).unwrap_or_else(|error| panic!("{path}: {error}"));
            assert_eq!(vector.component, "markdown", "{path}");
            assert_eq!(vector.case, path, "{path}");
            let answer = answer(&vector.case, &vector.input);
            if answer != vector.expect {
                wrong.push(format!(
                    "{path}:\n  expected {}\n  answered {}",
                    vector.expect, answer
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
