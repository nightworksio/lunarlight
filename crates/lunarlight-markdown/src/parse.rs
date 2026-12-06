//! A document read into its tree, after every guard has let it through.

use std::borrow::Cow;

use markdown::mdast::Node;
use markdown::to_mdast;

use crate::front::{self, FrontMatter};
use crate::{Error, Kind, Options, guard, tree};

/// A document's tree, and where its front matter is.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    tree: Node,
    front_matter: Option<FrontMatter>,
}

impl Document {
    /// The tree: a [`Node::Root`] with every block and inline node in it.
    ///
    /// Every node's position is where it is written in the text that was
    /// read, in bytes from its start, on a character's boundary. The front
    /// matter is no node: the tree starts after it.
    #[must_use]
    pub const fn tree(&self) -> &Node {
        &self.tree
    }

    /// The tree, for a caller that keeps it.
    #[must_use]
    pub fn into_tree(self) -> Node {
        self.tree
    }

    /// Where the front matter is, if it was asked for and is there.
    #[must_use]
    pub const fn front_matter(&self) -> Option<&FrontMatter> {
        self.front_matter.as_ref()
    }
}

/// Reads `text` as `options` say, into its tree, or says why not.
///
/// The parser stops the process on some documents rather than refuse them,
/// and on wasm that cannot be caught. Each is refused here before the
/// parser sees it. Front matter is found here and read as blank lines, so
/// the parser's own, which stops the process on a list after a `---` that
/// is never closed, is never used. An MDX document in which a JSX element
/// and a link's bracket cross is refused as [`Kind::Crossing`], and one
/// with a JSX element still open where a heading ends as [`Kind::Syntax`].
///
/// # Errors
///
/// [`Kind::TooLarge`] for a text longer than the limits allow, before
/// anything else is read. [`Kind::TooDeep`] for a line that opens more
/// containers than the depth, or a tree deeper than it. [`Kind::Crossing`]
/// as above, and [`Kind::Syntax`] for MDX the parser refuses. Markdown
/// without MDX is never refused for its syntax: every text is Markdown.
pub fn parse(text: &str, options: &Options) -> Result<Document, Error> {
    parse_as(text, options, &options.parser())
}

/// Reads `text` as [`parse`] does, with every guard of `options`, by the
/// parser's options `parser` rather than those `options` name: for a reader
/// of this crate that takes fewer of the parser's constructs than an
/// [`Options`] offers, and none that the guards do not hold for.
pub(crate) fn parse_as(
    text: &str,
    options: &Options,
    parser: &markdown::ParseOptions,
) -> Result<Document, Error> {
    let limits = options.limits;
    if text.len() > limits.bytes() {
        let kind = Kind::TooLarge {
            limit: limits.bytes(),
        };
        return Err(Error::new(kind, text, limits.bytes()));
    }
    let front_matter = if options.front_matter {
        FrontMatter::find(text)
    } else {
        None
    };
    // Each byte of the front matter is a space but for its line ends, so
    // every node after it is where it is in `text`.
    let read = match &front_matter {
        Some(front) => Cow::Owned(front::blanked(text, front.whole())),
        None => Cow::Borrowed(text),
    };
    guard::markers(&read, options)?;
    guard::jsx(&read, options)?;
    let root =
        to_mdast(&read, parser).map_err(|message| Error::parser(text, &message))?;
    let tree = tree::bounded(root, text, limits.depth())?;
    Ok(Document { tree, front_matter })
}

#[cfg(test)]
mod tests;
