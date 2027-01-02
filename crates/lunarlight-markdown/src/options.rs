//! What a document is read as, and how far a reader goes for it.

use markdown::{Constructs, ParseOptions};

use crate::{Limits, esm};

/// What a document is read as: `CommonMark`, with GitHub's additions, MDX,
/// or both, whether it starts with front matter, and what its front matter
/// is read within.
///
/// Each syntax is the parser's own. Only these combinations are offered,
/// and none of the parser's options is reachable, because the guards that
/// keep the parser from stopping the process hold for these and are proven
/// for these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub(crate) gfm: bool,
    pub(crate) mdx: bool,
    pub(crate) front_matter: bool,
    pub(crate) tags: Tags,
    pub(crate) quoting: lunarlight_yaml::Quoting,
    pub(crate) limits: Limits,
}

/// Whether a tagged scalar of YAML front matter is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Tags {
    /// It is refused, as every tag is.
    #[default]
    Refused,
    /// It is read as the text it says.
    Taken,
}

impl Options {
    /// `CommonMark` alone, with no front matter and the default [`Limits`].
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With GitHub's additions: tables, task lists, strikethrough,
    /// footnotes and links written as bare addresses.
    #[must_use]
    pub const fn gfm(self) -> Self {
        Self { gfm: true, ..self }
    }

    /// As MDX: with JSX, expressions in braces, and imports and exports.
    /// MDX has no HTML, no autolinks in angle brackets and no code
    /// indented by four spaces, because each of them would read JSX or an
    /// expression as something else.
    ///
    /// Where an import or export ends is found without a JavaScript parser:
    /// by its brackets and where its strings, comments, regular expressions
    /// and JSX start and end, a `/` or `<` after a value being an operator.
    /// A `/` after `++`, `--` or a block's `}` is read as starting a regular
    /// expression.
    #[must_use]
    pub const fn mdx(self) -> Self {
        Self { mdx: true, ..self }
    }

    /// With front matter: YAML between `---` lines, or TOML between `+++`
    /// lines, at the start of the document. The document's tree starts
    /// after it, and [`Document::front_matter`](crate::Document::front_matter)
    /// says where it is.
    #[must_use]
    pub const fn front_matter(self) -> Self {
        Self {
            front_matter: true,
            ..self
        }
    }

    /// With a tagged scalar of YAML front matter read as the text it says,
    /// as `lunarlight_yaml::Options::tags` reads it, where a tag is refused
    /// otherwise.
    ///
    /// A site's settings may name a value kept elsewhere by a tag its own
    /// program reads, as `key: !env API_KEY` does. The tag is not followed:
    /// `!!int 5` is the text `5`. A tag on a list or a mapping is refused
    /// still, and a value set over a tagged one takes the place of its tag.
    #[must_use]
    pub const fn yaml_tags(self) -> Self {
        Self {
            tags: Tags::Taken,
            ..self
        }
    }

    /// With a text that [`FrontMatter::set`](crate::FrontMatter::set)
    /// writes into YAML front matter quoted for the readers `quoting`
    /// names, those of the core schema by default.
    ///
    /// A site whose generator reads YAML 1.1 takes `title: no` for false.
    /// With `lunarlight_yaml::Quoting::Yaml11` a title set to `no` is
    /// written `'no'`, and so is every text that YAML 1.1 reads as a type.
    /// TOML has one reading, so its front matter is written as it is
    /// whichever is set.
    #[must_use]
    pub const fn yaml_quoting(self, quoting: lunarlight_yaml::Quoting) -> Self {
        Self { quoting, ..self }
    }

    /// With `limits` in place of the default ones.
    #[must_use]
    pub const fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// What YAML front matter is read within: these limits, the values
    /// `lunarlight-yaml` allows by default, and tags where they are taken;
    /// and the readers a text is quoted for when it is set.
    pub(crate) fn yaml(&self) -> lunarlight_yaml::Options {
        let limits = lunarlight_yaml::Limits::default()
            .bytes(self.limits.most_bytes())
            .depth(self.limits.most_depth());
        lunarlight_yaml::Options::new()
            .limits(limits)
            .tags(matches!(self.tags, Tags::Taken))
            .quoting(self.quoting)
    }

    /// The parser's options for these.
    ///
    /// The parser's own front matter is turned off whatever the constructs
    /// it starts from say: it stops the process on a list after a `---`
    /// that is never closed. Front matter is found by this crate and read
    /// as blank lines instead.
    pub(crate) fn parser(&self) -> ParseOptions {
        let mut constructs = if self.gfm {
            Constructs::gfm()
        } else {
            Constructs::default()
        };
        if self.mdx {
            constructs = Constructs {
                autolink: false,
                code_indented: false,
                html_flow: false,
                html_text: false,
                mdx_esm: true,
                mdx_expression_flow: true,
                mdx_expression_text: true,
                mdx_jsx_flow: true,
                mdx_jsx_text: true,
                ..constructs
            };
        }
        // A guard: every set of constructs the parser starts from has it
        // off already, until a version of the parser turns it on in one.
        constructs.frontmatter = false;
        ParseOptions {
            constructs,
            // A guard of its own for each parse, as it keeps what it read of
            // the statement asked about last.
            mdx_esm_parse: self.mdx.then(|| {
                let guard = esm::Guard::default();
                Box::new(move |code: &str| guard.whole(code)) as Box<_>
            }),
            ..ParseOptions::default()
        }
    }
}

#[cfg(test)]
mod tests;
