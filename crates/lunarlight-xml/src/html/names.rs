//! The elements HTML treats apart, by name.
//!
//! HTML compares names without regard to ASCII case, and every name it
//! treats apart is short and ASCII. A name is folded once, into a few bytes
//! that hold no allocation, and each set below is a match on the folded
//! name.

use std::fmt;

/// The longest name HTML treats apart, `annotation-xml`, with room to
/// spare. A longer name is no name of these sets.
const LONGEST: usize = 16;

/// A name folded to ASCII lower case, or the empty name, which no set holds,
/// for one too long to be any of them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Name {
    folded: [u8; LONGEST],
    length: usize,
}

impl Name {
    /// The name `written` stands for, whatever its case.
    pub(super) fn of(written: &str) -> Self {
        let mut folded = [0; LONGEST];
        let Some(room) = folded.get_mut(..written.len()) else {
            return Self { folded, length: 0 };
        };
        room.copy_from_slice(written.as_bytes());
        room.make_ascii_lowercase();
        Self {
            folded,
            length: written.len(),
        }
    }

    /// The folded name. Folding changes ASCII letters only, so the bytes
    /// are as much UTF-8 as the name was.
    pub(super) fn as_str(&self) -> &str {
        let bytes = self.folded.get(..self.length).unwrap_or_default();
        std::str::from_utf8(bytes).unwrap_or_default()
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

/// The namespace an element is in. HTML's parser puts the elements of an
/// `<svg>` or a `<math>` in a namespace of their own, where a tag can close
/// itself and none holds raw text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Space {
    Html,
    Svg,
    Math,
}

/// What the text of an element is, when it is not markup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Raw {
    /// Text up to its end tag, references not read: `style`, `xmp`,
    /// `iframe`, `noembed`, `noframes` and `noscript`.
    Text,
    /// Text up to its end tag, its references read: `title` and `textarea`.
    Escapable,
    /// A script, whose end tag does not count inside a `<!--` that holds a
    /// `<script>`.
    Script,
    /// Everything to the end of the document: `plaintext`.
    Plain,
}

/// An element with no content and no end tag. Its end is where its start
/// tag ends, whether it is written `<br>` or `<br/>`.
pub(super) fn is_void(name: Name) -> bool {
    matches!(
        name.as_str(),
        "area"
            | "base"
            | "basefont"
            | "bgsound"
            | "br"
            | "col"
            | "embed"
            | "frame"
            | "hr"
            | "image"
            | "img"
            | "input"
            | "keygen"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
    )
}

/// What the content of an HTML element is read as, when it is not markup.
/// `noscript` is read as a browser with scripts on reads it.
pub(super) fn raw(name: Name) -> Option<Raw> {
    match name.as_str() {
        "style" | "xmp" | "iframe" | "noembed" | "noframes" | "noscript" => Some(Raw::Text),
        "title" | "textarea" => Some(Raw::Escapable),
        "script" => Some(Raw::Script),
        "plaintext" => Some(Raw::Plain),
        _ => None,
    }
}

/// The elements WHATWG calls special: an end tag for another element does
/// not reach past one, and a list item looks no further than one.
pub(super) fn is_special(name: Name, space: Space) -> bool {
    match space {
        Space::Html => matches!(
            name.as_str(),
            "address"
                | "applet"
                | "area"
                | "article"
                | "aside"
                | "base"
                | "basefont"
                | "bgsound"
                | "blockquote"
                | "body"
                | "br"
                | "button"
                | "caption"
                | "center"
                | "col"
                | "colgroup"
                | "dd"
                | "details"
                | "dir"
                | "div"
                | "dl"
                | "dt"
                | "embed"
                | "fieldset"
                | "figcaption"
                | "figure"
                | "footer"
                | "form"
                | "frame"
                | "frameset"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "head"
                | "header"
                | "hgroup"
                | "hr"
                | "html"
                | "iframe"
                | "img"
                | "input"
                | "keygen"
                | "li"
                | "link"
                | "listing"
                | "main"
                | "marquee"
                | "menu"
                | "meta"
                | "nav"
                | "noembed"
                | "noframes"
                | "noscript"
                | "object"
                | "ol"
                | "p"
                | "param"
                | "plaintext"
                | "pre"
                | "script"
                | "search"
                | "section"
                | "select"
                | "source"
                | "style"
                | "summary"
                | "table"
                | "tbody"
                | "td"
                | "template"
                | "textarea"
                | "tfoot"
                | "th"
                | "thead"
                | "title"
                | "tr"
                | "track"
                | "ul"
                | "wbr"
                | "xmp"
        ),
        Space::Svg | Space::Math => is_boundary(name, space),
    }
}

/// The elements past which nothing is in scope, in every kind of scope but
/// a table's.
pub(super) fn is_boundary(name: Name, space: Space) -> bool {
    match space {
        Space::Html => matches!(
            name.as_str(),
            "applet"
                | "caption"
                | "html"
                | "table"
                | "td"
                | "th"
                | "marquee"
                | "object"
                | "template"
        ),
        Space::Math => is_math_text(name) || name.as_str() == "annotation-xml",
        Space::Svg => matches!(name.as_str(), "foreignobject" | "desc" | "title"),
    }
}

/// A `MathML` element whose content is read as HTML, but for `mglyph` and
/// `malignmark`.
pub(super) fn is_math_text(name: Name) -> bool {
    matches!(name.as_str(), "mi" | "mo" | "mn" | "ms" | "mtext")
}

/// A start tag that closes an open `p` first.
pub(super) fn closes_p(name: Name) -> bool {
    is_heading(name)
        || matches!(
            name.as_str(),
            "address"
                | "article"
                | "aside"
                | "blockquote"
                | "center"
                | "details"
                | "dialog"
                | "dir"
                | "div"
                | "dl"
                | "fieldset"
                | "figcaption"
                | "figure"
                | "footer"
                | "header"
                | "hgroup"
                | "listing"
                | "main"
                | "menu"
                | "nav"
                | "ol"
                | "p"
                | "pre"
                | "search"
                | "section"
                | "summary"
                | "ul"
        )
}

/// An end tag that closes its element only when one is in scope, and is
/// passed over otherwise.
pub(super) fn ends_in_scope(name: Name) -> bool {
    matches!(
        name.as_str(),
        "applet"
            | "body"
            | "button"
            | "dd"
            | "dialog"
            | "dt"
            | "form"
            | "html"
            | "marquee"
            | "object"
            | "select"
    ) || (closes_p(name) && !is_heading(name) && name.as_str() != "p")
}

/// `h1` to `h6`. An end tag of one closes any of them.
pub(super) fn is_heading(name: Name) -> bool {
    matches!(name.as_str(), "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// An element whose end tag may be left out wherever the next tag cannot be
/// in it: what WHATWG generates implied end tags for.
pub(super) fn is_implied(name: Name) -> bool {
    matches!(
        name.as_str(),
        "dd" | "dt" | "li" | "optgroup" | "option" | "p" | "rb" | "rp" | "rt" | "rtc"
    )
}

/// What may stand in `head`. Anything else ends it.
pub(super) fn is_head_content(name: Name) -> bool {
    matches!(
        name.as_str(),
        "base"
            | "basefont"
            | "bgsound"
            | "link"
            | "meta"
            | "noframes"
            | "noscript"
            | "script"
            | "style"
            | "template"
            | "title"
            | "html"
            | "head"
    )
}

/// The parts of a table that a table's own rules place.
pub(super) fn is_table_part(name: Name) -> bool {
    matches!(
        name.as_str(),
        "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr"
    )
}

/// `tbody`, `thead` and `tfoot`.
pub(super) fn is_section(name: Name) -> bool {
    matches!(name.as_str(), "tbody" | "thead" | "tfoot")
}

/// An HTML element that ends the SVG or `MathML` it is written in, and
/// everything open in it, as a browser reads it.
pub(super) fn breaks_out(name: Name, font_styled: bool) -> bool {
    is_heading(name)
        || matches!(
            name.as_str(),
            "b" | "big"
                | "blockquote"
                | "body"
                | "br"
                | "center"
                | "code"
                | "dd"
                | "div"
                | "dl"
                | "dt"
                | "em"
                | "embed"
                | "head"
                | "hr"
                | "i"
                | "img"
                | "li"
                | "listing"
                | "menu"
                | "meta"
                | "nobr"
                | "ol"
                | "p"
                | "pre"
                | "ruby"
                | "s"
                | "small"
                | "span"
                | "strong"
                | "strike"
                | "sub"
                | "sup"
                | "table"
                | "tt"
                | "u"
                | "ul"
                | "var"
        )
        || (name.as_str() == "font" && font_styled)
}

#[cfg(test)]
mod tests;
