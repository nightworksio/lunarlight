//! What a document is read as, and how far a reader goes for it.

use markdown::{Constructs, ParseOptions};

use crate::esm;

/// The most a reader takes on: how many bytes, and how deep.
///
/// The parser's time grows faster than the text for some shapes: a long
/// table, a long loose list, or elements nested deep take time that grows
/// with the square of their length. The size is what bounds that time, so a
/// caller that reads documents from strangers sets it to what it can
/// afford. A tree is let go of one call deeper for each node within
/// another, so the depth is what keeps a tree from overflowing the stack.
///
/// For a document, the bytes are the whole text, and the depth is that of
/// its tree, the root counting as one. For front matter, the bytes are
/// those between its fences, and the depth is that of its mappings,
/// tables, lists and arrays, the outermost counting as one.
///
/// By default 256 KiB, nested 128 deep. A page written by hand is a few
/// tens of kilobytes, and nests a dozen deep. 256 KiB takes the parser well
/// under a second for prose, and some tens of seconds for the slowest
/// shape, a table of thousands of rows. 128 holds every document written by
/// hand or by a tool, and takes little of a thread's stack.
pub type Limits = lunarlight_lines::Limits<{ 256 * 1024 }, 128>;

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

    /// With `limits` in place of the default ones.
    #[must_use]
    pub const fn limits(self, limits: Limits) -> Self {
        Self { limits, ..self }
    }

    /// What YAML front matter is read within: these limits, the values
    /// `lunarlight-yaml` allows by default, and tags where they are taken.
    pub(crate) fn yaml(&self) -> lunarlight_yaml::Options {
        let limits = lunarlight_yaml::Limits::default()
            .bytes(self.limits.most_bytes())
            .depth(self.limits.most_depth());
        lunarlight_yaml::Options::new()
            .limits(limits)
            .tags(matches!(self.tags, Tags::Taken))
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
            mdx_esm_parse: self.mdx.then(|| Box::new(esm::whole) as Box<_>),
            ..ParseOptions::default()
        }
    }
}

#[cfg(test)]
mod tests;
