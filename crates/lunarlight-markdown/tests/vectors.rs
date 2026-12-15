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
//! - `front/read/…`: `input` is `{ "text", "limits", "yaml_tags" }`, the
//!   last `true` where YAML's tags are taken and left out where they are
//!   not. `expect` is `{ "ok": null }` when the text has no front matter,
//!   and otherwise `{ "ok": { "language", "whole", "inner", "fields" } }`,
//!   with each field as `{ "path", "value", "at", "style" }`, `at` the byte
//!   its value starts at.
//! - `front/write/…`: `input` is `{ "text", "path", "value", "limits",
//!   "yaml_tags" }`, and `expect` is `{ "ok": "<the text with the value
//!   written>" }`.
//! - `chat/convert/…` and `chat/literal/…`: `input` is
//!   `{ "text", "profile", "limits" }`, the Markdown, or the text shown as
//!   it is, and the profile it is written for. `expect` is
//!   `{ "ok": { "body", "html" } }`, the message, its HTML `null` where the
//!   profile writes none.
//! - `chat/chunk/…`: the same `input`, and `expect` is `{ "ok": [ … ] }`,
//!   each part a message. Where `input` has `fits`,
//!   `{ "measure", "first", "rest" }`, it is the caller's own test in place
//!   of the profile's length: a part fits where its body, and its HTML
//!   where it has one, each written as a JSON string, quotes included,
//!   measure together at most `first` for the first part and `rest` for any
//!   later one. A JSON string escapes `"` and `\` with a backslash, a line
//!   end as `\n`, a tab as `\t`, and nothing else the cases hold.
//! - `chat/lenient/convert/…` and `chat/lenient/chunk/…`: the `input` of
//!   `chat/convert/` and `chat/chunk/`, written whatever it holds. `expect`
//!   is `{ "ok": { "written", "refused" } }`: what was written, one message
//!   or a list of them, and the kind of error the Markdown was refused for
//!   and the text written as itself, or `null` where it was written as
//!   Markdown.
//! - `escape/…`: `input` is `{ "text" }`, and `expect` is
//!   `{ "ok": "<the text written as Markdown that shows it as it is>" }`.
//! - `html/markdown/…`, `html/text/…` and `html/line/…`: `input` is
//!   `{ "text", "limits" }`, the HTML, and `expect` is `{ "ok": "<what it
//!   is read into>" }`.
//!
//! A range is `[start, end]`, in bytes from 0. `limits` is
//! `{ "bytes", "depth" }`; without it, the default limits hold. An error
//! is its kind.
//!
//! # The shape of a profile
//!
//! Every field may be left out, and is then what `Profile::new` sets:
//!
//! - `escape`: `"backslash"`, `"entities"` or `"neutral"`, the last where
//!   it is left out.
//! - `links`: `"bracketed"`, `"piped"`, `"spelled"` or `"shown"`, the
//!   third where it is left out.
//! - `heading`: `"bare"`, `{ "hashes": 3 }` or `{ "wrapped": "*" }`.
//! - `emphasis`, `strong`, `strike`: the mark around each.
//! - `fences`: `"none"`, `"bare"` or `"labelled"`.
//! - `bullet`, `rule`: what is written before a list item, and for a
//!   thematic break. `tasks`: `{ "done", "todo" }`.
//! - `html`: whether HTML is written beside the body.
//! - `sigils`: the characters broken from what follows, each a string of
//!   one. `mentions`: the prefixes of targets kept as their text alone.
//! - `length`: `{ "measure", "most" }`, the measure one of `"chars"`,
//!   `"bytes"`, `"utf16"` and `"graphemes"`. `first`: the most the first
//!   part may be.
//! - `last_resort`: `"refuse"` or `"cut"`, what is done with a piece that
//!   is never cut and fits no part, the first where it is left out.

#[cfg(test)]
mod runner {
    use lunarlight_markdown::chat::{
        Escape, Fences, Heading, LastResort, Links, Measure, Message, Part, Profile, Written,
    };
    use lunarlight_markdown::mdast::Node;
    use lunarlight_markdown::{
        Error, Field, FrontMatter, Language, Limits, Options, Style, escaped, html, parse,
    };
    use lunarlight_testkit::vectors::{Bounds, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: String,
        #[serde(default)]
        syntax: Vec<Syntax>,
        #[serde(default)]
        front_matter: bool,
        #[serde(default)]
        yaml_tags: bool,
        limits: Option<Bounds>,
        path: Option<Vec<String>>,
        value: Option<String>,
        profile: Option<Shape>,
        fits: Option<Fitting>,
    }

    /// A caller's own test of what fits, as a vector describes it.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Fitting {
        measure: Measured,
        first: usize,
        rest: usize,
    }

    impl Fitting {
        /// Whether `message`, each of its texts written as a JSON string,
        /// fits as `part`.
        fn holds(self, message: &Message, part: Part) -> bool {
            let measure = self.measure.measure();
            let written = |text: &str| measure.count(&serde_json::to_string(text).unwrap());
            let size = written(message.body()) + message.html().map_or(0, written);
            size <= match part {
                Part::First => self.first,
                Part::Later => self.rest,
            }
        }
    }

    /// A profile, as a vector describes it.
    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields, default)]
    struct Shape {
        escape: Option<Escaping>,
        links: Option<Linking>,
        heading: Option<Headed>,
        emphasis: Option<String>,
        strong: Option<String>,
        strike: Option<String>,
        fences: Option<Fenced>,
        bullet: Option<String>,
        rule: Option<String>,
        tasks: Option<Tasks>,
        html: bool,
        sigils: Option<Vec<char>>,
        mentions: Vec<String>,
        length: Option<Length>,
        first: Option<usize>,
        last_resort: Option<Resort>,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Resort {
        Refuse,
        Cut,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Escaping {
        Backslash,
        Entities,
        Neutral,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Linking {
        Bracketed,
        Piped,
        Spelled,
        Shown,
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "lowercase")]
    enum Headed {
        Bare,
        Hashes(u8),
        Wrapped(String),
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Fenced {
        None,
        Bare,
        Labelled,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Tasks {
        done: String,
        todo: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Length {
        measure: Measured,
        most: usize,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Measured {
        Chars,
        Bytes,
        Utf16,
        Graphemes,
    }

    impl Measured {
        fn measure(self) -> Measure {
            match self {
                Self::Chars => Measure::Chars,
                Self::Bytes => Measure::Bytes,
                Self::Utf16 => Measure::Utf16,
                Self::Graphemes => Measure::Graphemes,
            }
        }
    }

    impl Shape {
        /// The profile it describes, reading Markdown within `limits`.
        fn profile(&self, limits: Limits) -> Profile {
            let escape = match self.escape {
                Some(Escaping::Backslash) => Escape::Backslash,
                Some(Escaping::Entities) => Escape::Entities,
                Some(Escaping::Neutral) | None => Escape::Neutral,
            };
            let links = match self.links {
                Some(Linking::Bracketed) => Links::Bracketed,
                Some(Linking::Piped) => Links::Piped,
                Some(Linking::Shown) => Links::Shown,
                Some(Linking::Spelled) | None => Links::Spelled,
            };
            let mut profile = Profile::new(escape, links).limits(limits);
            profile = match &self.heading {
                Some(Headed::Bare) => profile.heading(Heading::Bare),
                Some(Headed::Hashes(most)) => profile.heading(Heading::Hashes(*most)),
                Some(Headed::Wrapped(mark)) => profile.heading(Heading::Wrapped(mark.clone())),
                None => profile,
            };
            profile = match self.fences {
                Some(Fenced::None) => profile.fences(Fences::None),
                Some(Fenced::Bare) => profile.fences(Fences::Bare),
                Some(Fenced::Labelled) => profile.fences(Fences::Labelled),
                None => profile,
            };
            if let Some(mark) = &self.emphasis {
                profile = profile.emphasis(mark);
            }
            if let Some(mark) = &self.strong {
                profile = profile.strong(mark);
            }
            if let Some(mark) = &self.strike {
                profile = profile.strike(mark);
            }
            if let Some(bullet) = &self.bullet {
                profile = profile.bullet(bullet);
            }
            if let Some(rule) = &self.rule {
                profile = profile.rule(rule);
            }
            if let Some(tasks) = &self.tasks {
                profile = profile.tasks(&tasks.done, &tasks.todo);
            }
            if self.html {
                profile = profile.html();
            }
            if let Some(sigils) = &self.sigils {
                profile = profile.sigils(sigils);
            }
            for prefix in &self.mentions {
                profile = profile.mentions(prefix);
            }
            if let Some(length) = &self.length {
                profile = profile.length(length.measure.measure(), length.most);
            }
            if let Some(most) = self.first {
                profile = profile.first(most);
            }
            match self.last_resort {
                Some(Resort::Cut) => profile.last_resort(LastResort::Cut),
                Some(Resort::Refuse) => profile.last_resort(LastResort::Refuse),
                None => profile,
            }
        }
    }

    /// A syntax beside `CommonMark`.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Syntax {
        Gfm,
        Mdx,
    }

    impl Input {
        fn limits(&self) -> Limits {
            Bounds::set(self.limits, Limits::bytes, Limits::depth)
        }

        /// What a vector of `front/` reads its front matter with.
        fn reading(&self) -> Options {
            let options = Options::new().limits(self.limits());
            if self.yaml_tags {
                options.yaml_tags()
            } else {
                options
            }
        }

        /// The profile a vector of `chat/` writes for.
        fn profile(&self) -> Profile {
            self.profile
                .as_ref()
                .expect("a vector of chat has a profile")
                .profile(self.limits())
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
        } else if case.starts_with("chat/convert/") {
            input
                .profile()
                .convert(&input.text)
                .map(|one| message(&one))
        } else if case.starts_with("chat/literal/") {
            Ok(message(&input.profile().literal(&input.text)))
        } else if case.starts_with("chat/chunk/") {
            let profile = input.profile();
            let parts = match input.fits {
                Some(fits) => {
                    profile.chunk_fitting(&input.text, |message, part| fits.holds(message, part))
                }
                None => profile.chunk(&input.text),
            };
            parts.map(|parts| parts.iter().map(message).collect())
        } else if case.starts_with("chat/lenient/convert/") {
            let written = input.profile().convert_or_literal(&input.text);
            Ok(lenient(&written, message))
        } else if case.starts_with("chat/lenient/chunk/") {
            let profile = input.profile();
            let written = match input.fits {
                Some(fits) => profile.chunk_fitting_or_literal(&input.text, |message, part| {
                    fits.holds(message, part)
                }),
                None => profile.chunk_or_literal(&input.text),
            };
            Ok(lenient(&written, |parts: &Vec<Message>| {
                parts.iter().map(message).collect()
            }))
        } else if case.starts_with("escape/") {
            Ok(Json::from(escaped(&input.text)))
        } else if case.starts_with("html/markdown/") {
            html::markdown(&input.text, input.limits()).map(Json::from)
        } else if case.starts_with("html/text/") {
            html::text(&input.text, input.limits()).map(Json::from)
        } else if case.starts_with("html/line/") {
            html::line(&input.text, input.limits()).map(Json::from)
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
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
        let fields = front.fields(&input.text, &input.reading())?;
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
            .set(&input.text, &path, value, &input.reading())
            .map(Json::from)
    }

    /// What was written whatever the Markdown held, and why it was written
    /// as itself, as a vector holds it.
    fn lenient<T>(written: &Written<T>, write: impl Fn(&T) -> Json) -> Json {
        json!({
            "written": write(written.written()),
            "refused": written.refused().map(Error::kind),
        })
    }

    /// A message, as a vector holds it.
    fn message(message: &Message) -> Json {
        json!({ "body": message.body(), "html": message.html() })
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
            "at": field.at(),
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
            nodes(child, depth.saturating_add(1), into);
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
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/markdown"),
            "markdown",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
