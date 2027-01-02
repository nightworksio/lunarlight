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
//! - `links/…`: `input` is that of `parse/…`. `expect` is
//!   `{ "ok": { "links", "definitions" } }`, each in the order they are
//!   written. A link is `{ "kind", "image", "destination", "title",
//!   "label", "span", "text" }`: `kind` one of `"inline"`, `"full"`,
//!   `"collapsed"`, `"shortcut"`, `"autolink"` and `"literal"`, `image`
//!   whether it is an image, `title` and `label` `null` where it has none,
//!   `span` and `text` each a range, and `text` `null` where an image's
//!   description may end at more than one place. A definition is
//!   `{ "label", "destination", "title", "span" }`.
//! - `front/read/…`: `input` is `{ "text", "limits", "yaml_tags" }`, the
//!   last `true` where YAML's tags are taken and left out where they are
//!   not. `expect` is `{ "ok": null }` when the text has no front matter,
//!   and otherwise `{ "ok": { "language", "whole", "inner", "fields" } }`,
//!   with each field as `{ "path", "value", "at", "style" }`, `at` the byte
//!   its value starts at.
//! - `front/write/…`: `input` is `{ "text", "path", "value", "limits",
//!   "yaml_tags", "yaml_quoting" }`, the last the name of the readers
//!   YAML quotes a text for, `"core"` or `"yaml_1_1"`, and the first where
//!   it is left out. `expect` is `{ "ok": "<the text with the value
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
//! - `chat/held/…`: `input` is `{ "profile", "own", "bullets" }`, a profile
//!   and the one it is held to. `expect` is `{ "ok": null }` where it is
//!   held, and the fault's kind as the error where it is not. Where `input`
//!   has `bullets`, each is the profile's bullet in turn, and `ok` is a list
//!   of `null` for each that is held and the fault's kind for each other.
//! - `escape/…`: `input` is `{ "text" }`, and `expect` is
//!   `{ "ok": "<the text written as Markdown that shows it as it is>" }`.
//! - `unescape/…`: `input` is `{ "text", "repeat" }`, and `expect` is
//!   `{ "ok": "<the text with its backslash escapes read>" }`.
//! - `html/markdown/…`, `html/text/…` and `html/line/…`: `input` is
//!   `{ "text", "limits" }`, the HTML, and `expect` is `{ "ok": "<what it
//!   is read into>" }`.
//! - `html/flattened/…`: `input` is `{ "text", "repeat", "depth" }`, the
//!   HTML and the depth past which an element is read beside the deepest,
//!   128 where it is left out, and `expect` is `{ "ok": "<the plain text
//!   it is read into>" }`. Nothing is refused.
//! - `html/render/…`: `input` is `{ "text", "syntax", "front_matter",
//!   "limits", "raw", "schemes", "links" }`, the Markdown and what it is
//!   read as, as for `parse/`, with `raw` `"shown"` or `"kept"` and
//!   `schemes` `"safe"` or `"any"`, the first of each where it is left out.
//!   `links`, where it is given, names the function each link's target is
//!   passed through, which every implementation writes alike: `"pages"`,
//!   which writes a target with no `:` whose part before any `?` or `#`
//!   ends in `.md` as ending in `.html` instead, and leaves every other as
//!   it is; and `"script"`, which writes every target as
//!   `javascript:alert(1)`. `expect` is `{ "ok": "<the HTML it is written
//!   as>" }`.
//! - `html/render/spec/…`: the examples of one section of the `CommonMark`
//!   spec, at the version `html/render/spec/convert.py` names and under
//!   the licence in `html/render/spec/LICENSE.txt`. `input` is `{ "raw",
//!   "schemes", "examples" }`, each example `{ "example", "text" }`, its
//!   number in the spec and its Markdown, and `expect` is `{ "ok": [ … ] }`,
//!   the HTML the spec shows for each. An answer meets it where it and the
//!   spec's HTML read as the same HTML, as WHATWG's tokenizer reads them:
//!   the same tags, each with the same attributes in any order and
//!   their values as they read, each element ended by a tag where the
//!   other's is and implied where the other's is, and the same text,
//!   comments and document types as they read, every character of the
//!   text, white space and line ends included. So `&quot;` and `"` in text
//!   are one answer, and so are `<input a="" b="">` and `<input b="" a="">`,
//!   but `<p>a</p>` and `<p>a` are not.
//! - `html/render/gfm-spec/…`: the examples of GFM's extensions in one
//!   section of the GFM spec, at the version
//!   `html/render/gfm-spec/convert.py` names and under the licence in
//!   `html/render/gfm-spec/LICENSE.txt`. `input` is that of
//!   `html/render/spec/` with `"syntax": ["gfm"]`, and an answer meets
//!   `expect` as it does there.
//!
//! In `unescape/` and `html/flattened/`, `repeat`, where it is given, is
//! `{ "text", "times" }`, which stands for that text written `times`
//! times before `text`, so a long or a deep case is a short file.
//!
//! A range is `[start, end]`, in bytes from 0. `limits` is
//! `{ "bytes", "depth" }`; without it, the default limits hold. An error
//! is its kind, and in `front/read/` its place beside it: `at`, in bytes
//! from 0, and `line`, from 1.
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
//! - `targets_as_written`: whether a link shown under its own target with
//!   backslash escapes shows the target as it is written, a backslash
//!   before each mark alone; `false` where it is left out.

#[cfg(test)]
mod runner {
    use std::borrow::Cow;

    use lunarlight_lines::Measure;
    use lunarlight_markdown::chat::{
        Escape, Fences, Heading, LastResort, Links, Message, Part, Profile, ProfileError, Written,
    };
    use lunarlight_markdown::mdast::Node;
    use lunarlight_markdown::{
        Definition, Error, Field, FrontMatter, Language, Limits, Link, Options, Style, escaped,
        html, links, parse, unescaped,
    };
    use lunarlight_testkit::vectors::{Bounds, Vector};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        #[serde(default)]
        text: String,
        #[serde(default)]
        syntax: Vec<Syntax>,
        #[serde(default)]
        front_matter: bool,
        #[serde(default)]
        yaml_tags: bool,
        yaml_quoting: Option<String>,
        limits: Option<Bounds>,
        path: Option<Vec<String>>,
        value: Option<String>,
        profile: Option<Shape>,
        own: Option<Shape>,
        bullets: Option<Vec<String>>,
        fits: Option<Fitting>,
        raw: Option<Rawness>,
        schemes: Option<Targets>,
        links: Option<Relinking>,
        examples: Option<Vec<Example>>,
        depth: Option<usize>,
        repeat: Option<Repeat>,
    }

    /// A text written over and over, for a case that is long or deep.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Repeat {
        text: String,
        times: usize,
    }

    /// An example of the `CommonMark` spec: its number, and its Markdown.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Example {
        /// Its number, which names it to a reader of the vector.
        #[serde(rename = "example")]
        _number: u32,
        text: String,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Rawness {
        Shown,
        Kept,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Targets {
        Safe,
        Any,
    }

    /// The function a vector of `html/render/` passes each link's target
    /// through.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Relinking {
        Pages,
        Script,
    }

    impl Relinking {
        fn relink(self) -> html::Relink {
            match self {
                Self::Pages => pages,
                Self::Script => |_| Cow::Borrowed("javascript:alert(1)"),
            }
        }
    }

    /// A page's HTML where a relative link names its Markdown.
    fn pages(target: &str) -> Cow<'_, str> {
        let end = target.find(['?', '#']).unwrap_or(target.len());
        let (path, rest) = target.split_at(end);
        match path.strip_suffix(".md") {
            Some(stem) if !path.contains(':') => Cow::Owned(format!("{stem}.html{rest}")),
            _ => Cow::Borrowed(target),
        }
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
        targets_as_written: bool,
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
        /// The prefixes of the targets it keeps as mentions.
        fn prefixes(&self) -> impl Iterator<Item = &str> {
            self.mentions.iter().map(String::as_str)
        }

        /// The profile it describes, reading Markdown within `limits`, with
        /// `prefixes`, its `mentions`, kept as mentions.
        fn profile<'s>(&'s self, limits: Limits, prefixes: &'s [&'s str]) -> Profile<'s> {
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
                Some(Headed::Wrapped(mark)) => profile.heading(Heading::Wrapped(mark)),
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
            if !prefixes.is_empty() {
                profile = profile.mentions(prefixes);
            }
            if let Some(length) = &self.length {
                profile = profile.length(length.measure.measure(), length.most);
            }
            if let Some(most) = self.first {
                profile = profile.first(most);
            }
            if self.targets_as_written {
                profile = profile.targets_as_written();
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
        /// The text, after what `repeat` stands for.
        fn repeated(&self) -> String {
            let repeated = self
                .repeat
                .as_ref()
                .map_or_else(String::new, |repeat| repeat.text.repeat(repeat.times));
            repeated + &self.text
        }

        fn limits(&self) -> Limits {
            Bounds::set(self.limits, Limits::bytes, Limits::depth)
        }

        /// What a vector of `parse/` or `links/` reads its text as.
        fn read_as(&self) -> Options {
            let mut options = Options::new().limits(self.limits());
            for syntax in &self.syntax {
                options = match syntax {
                    Syntax::Gfm => options.gfm(),
                    Syntax::Mdx => options.mdx(),
                };
            }
            if self.front_matter {
                options.front_matter()
            } else {
                options
            }
        }

        /// What a vector of `front/` reads its front matter with.
        fn reading(&self) -> Options {
            let quoting = self
                .yaml_quoting
                .as_deref()
                .map_or_else(lunarlight_yaml::Quoting::default, |name| {
                    lunarlight_yaml::Quoting::named(name).expect("it names readers")
                });
            let options = Options::new().limits(self.limits()).yaml_quoting(quoting);
            if self.yaml_tags {
                options.yaml_tags()
            } else {
                options
            }
        }

        /// What a vector of `html/render/` writes the Markdown with.
        fn rendering(&self) -> html::Options {
            let mut options = html::Options::new().limits(self.limits());
            for syntax in &self.syntax {
                options = match syntax {
                    Syntax::Gfm => options.gfm(),
                    Syntax::Mdx => panic!("HTML is not written of MDX"),
                };
            }
            if self.front_matter {
                options = options.front_matter();
            }
            options = match self.raw {
                Some(Rawness::Kept) => options.raw(html::Raw::Kept),
                Some(Rawness::Shown) | None => options.raw(html::Raw::Shown),
            };
            if let Some(links) = self.links {
                options = options.links(links.relink());
            }
            match self.schemes {
                Some(Targets::Any) => options.schemes(html::Schemes::Any),
                Some(Targets::Safe) | None => options.schemes(html::Schemes::Safe),
            }
        }

        /// The profile a vector of `chat/` writes for, with `prefixes`, its
        /// `mentions`, kept as mentions.
        fn profile<'s>(&'s self, prefixes: &'s [&'s str]) -> Profile<'s> {
            self.profile
                .as_ref()
                .expect("a vector of chat has a profile")
                .profile(self.limits(), prefixes)
        }

        /// The prefixes of the targets the profile keeps as mentions.
        fn prefixes(&self) -> Vec<&str> {
            self.profile.iter().flat_map(Shape::prefixes).collect()
        }
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        if case.starts_with("chat/held/") {
            return held(input);
        }
        let prefixes = input.prefixes();
        let profile = || input.profile(&prefixes);
        let answered = if case.starts_with("parse/") {
            parsed(input)
        } else if case.starts_with("links/") {
            linked(input)
        } else if case.starts_with("front/read/") {
            read(input)
        } else if case.starts_with("front/write/") {
            written(input)
        } else if case.starts_with("chat/convert/") {
            profile().convert(&input.text).map(|one| message(&one))
        } else if case.starts_with("chat/literal/") {
            Ok(message(&profile().literal(&input.text)))
        } else if case.starts_with("chat/chunk/") {
            let profile = profile();
            let parts = match input.fits {
                Some(fits) => {
                    profile.chunk_fitting(&input.text, |message, part| fits.holds(message, part))
                }
                None => profile.chunk(&input.text),
            };
            parts.map(|parts| parts.iter().map(message).collect())
        } else if case.starts_with("chat/lenient/convert/") {
            let written = profile().convert_or_literal(&input.text);
            Ok(lenient(&written, message))
        } else if case.starts_with("chat/lenient/chunk/") {
            let profile = profile();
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
        } else if case.starts_with("unescape/") {
            Ok(Json::from(unescaped(&input.repeated()).into_owned()))
        } else if case.starts_with("html/flattened/") {
            let depth = input.depth.unwrap_or(Limits::default().most_depth());
            Ok(Json::from(html::text_flattened(&input.repeated(), depth)))
        } else if case.starts_with("html/markdown/") {
            html::markdown(&input.text, input.limits()).map(Json::from)
        } else if case.starts_with("html/text/") {
            html::text(&input.text, input.limits()).map(Json::from)
        } else if case.starts_with("html/line/") {
            html::line(&input.text, input.limits()).map(Json::from)
        } else if spec(case) {
            let examples = input
                .examples
                .as_deref()
                .expect("a spec's vector has examples");
            let written = examples.iter().map(|example| {
                match html::render(&example.text, input.rendering()) {
                    Ok(written) => as_read(&written),
                    Err(error) => json!({ "error": error.kind() }),
                }
            });
            Ok(written.collect())
        } else if case.starts_with("html/render/") {
            html::render(&input.text, input.rendering()).map(Json::from)
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) if case.starts_with("front/read/") => {
                json!({ "error": error.kind(), "at": error.at(), "line": error.line() })
            }
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// Whether the profile a vector of `chat/held/` describes is held to its
    /// `own`, or whether it is with each of its `bullets`.
    fn held(input: &Input) -> Json {
        let own = input.own.as_ref().expect("a vector of held has its own");
        let owned: Vec<&str> = own.prefixes().collect();
        let own = own.profile(input.limits(), &owned);
        let prefixes = input.prefixes();
        let profile = input.profile(&prefixes);
        let fault = |profile: Profile| profile.held_to(&own).err().map(ProfileError::kind);
        match &input.bullets {
            Some(bullets) => {
                let faults = bullets.iter().map(|bullet| fault(profile.bullet(bullet)));
                json!({ "ok": faults.collect::<Vec<_>>() })
            }
            None => match fault(profile) {
                Some(kind) => json!({ "error": kind }),
                None => json!({ "ok": null }),
            },
        }
    }

    fn parsed(input: &Input) -> Result<Json, Error> {
        let document = parse(&input.text, &input.read_as())?;
        let mut tree = Vec::new();
        nodes(document.tree(), 0, &mut tree);
        Ok(json!({
            "front_matter": document.front_matter().map(place),
            "tree": tree,
        }))
    }

    fn linked(input: &Input) -> Result<Json, Error> {
        let linked = links(&input.text, &input.read_as())?;
        Ok(json!({
            "links": linked.links().iter().map(link).collect::<Vec<_>>(),
            "definitions": linked.definitions().iter().map(definition).collect::<Vec<_>>(),
        }))
    }

    /// A link, as a vector holds it.
    fn link(link: &Link) -> Json {
        json!({
            "kind": link.kind().name(),
            "image": link.is_image(),
            "destination": link.destination(),
            "title": link.title(),
            "label": link.label(),
            "span": [link.span().start, link.span().end],
            "text": link.text().map(|text| [text.start, text.end]),
        })
    }

    /// A definition, as a vector holds it.
    fn definition(definition: &Definition) -> Json {
        json!({
            "label": definition.label(),
            "destination": definition.destination(),
            "title": definition.title(),
            "span": [definition.span().start, definition.span().end],
        })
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

    /// `html` as WHATWG's tokenizer reads it, each token a line: what
    /// two spellings of the same HTML read alike.
    fn as_read(html: &str) -> Json {
        use std::fmt::Write as _;

        use lunarlight_xml::{Event, Options, Reader};

        let mut read: Vec<String> = Vec::new();
        let mut reader = Reader::new(html, Options::new(usize::MAX).html());
        loop {
            let token = match reader.read() {
                Ok(Event::Start(element)) => {
                    let mut attributes: Vec<_> = element
                        .attributes()
                        .iter()
                        .map(|attribute| (attribute.name(), attribute.value()))
                        .collect();
                    attributes.sort_unstable();
                    let mut tag = format!("<{}", element.name());
                    for (name, value) in attributes {
                        let _ = write!(tag, " {name}={value:?}");
                    }
                    tag + ">"
                }
                Ok(Event::End(at)) if at.is_empty() => "</> implied".to_owned(),
                Ok(Event::End(_)) => "</>".to_owned(),
                Ok(Event::Text(text) | Event::CData(text)) => {
                    let text = text.as_str();
                    match read.last_mut() {
                        Some(last) if last.starts_with("text ") => {
                            last.push_str(text);
                            continue;
                        }
                        _ => format!("text {text}"),
                    }
                }
                Ok(Event::Comment(comment)) => format!("comment {}", comment.as_str()),
                Ok(Event::Instruction(markup)) => format!("instruction {}", markup.as_str()),
                Ok(Event::Doctype(doctype)) => format!("doctype {}", doctype.as_str()),
                Ok(Event::Stray(at)) => format!("stray {}", &html[at]),
                Ok(Event::Eof) => break,
                Err(error) => {
                    read.push(format!("refused {:?}", error.reason()));
                    break;
                }
            };
            read.push(token);
        }
        Json::from(read)
    }

    /// Whether `case` holds the examples of a spec, whose answers are
    /// compared as they read.
    fn spec(case: &str) -> bool {
        case.starts_with("html/render/spec/") || case.starts_with("html/render/gfm-spec/")
    }

    /// `expect` as it is compared: the HTML of a spec's examples as it
    /// reads, and every other as it is.
    fn compared(case: &str, expect: Json) -> Json {
        if !spec(case) {
            return expect;
        }
        let read = expect["ok"]
            .as_array()
            .expect("a spec's vector expects a list")
            .iter()
            .map(|html| as_read(html.as_str().expect("each answer is HTML")))
            .collect::<Vec<_>>();
        json!({ "ok": read })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/markdown"),
            "markdown",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (compared(&vector.case, vector.expect), answer)
            },
        )
        .unwrap();
    }
}
