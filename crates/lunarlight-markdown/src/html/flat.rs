//! HTML read whole, however long and however deep: the elements past a
//! depth read beside the deepest, so a page is never refused.

use super::{Form, Writer, walk};

/// `html` as plain text, as [`text`](fn@super::text) writes it, all of
/// it however long it is and however deep it nests, so it is never
/// refused: for a page whose every word a caller wants, such as the body
/// of a feed's entry, which [`text`](fn@super::text) refuses when it is
/// long or deep.
///
/// An element that would nest deeper than `depth` is read beside the
/// deepest, as a browser puts what it reads past its own depth: it holds
/// nothing, and what it held follows it in the element it is in. So every
/// word is kept, and a list, a quote or a heading past the depth is
/// flattened into the text around it. A `script`, a `style`, a frame and a
/// `noscript` past the depth are still left out with their text, which is
/// one run that nests nothing; a `template`, an `object` and an SVG
/// drawing past it hold nothing, so their text is shown with the rest.
///
/// `depth` bounds the time, not what is read: time and memory are linear in
/// the text times `depth`, and the reader nests nothing deeper. Nothing is
/// read by calling itself, so no depth, `usize::MAX` among them, can
/// overflow the stack; but at `usize::MAX` HTML nested as deep as its
/// length takes time that grows with the square of that length, so a
/// caller that reads a stranger's HTML keeps the depth of
/// [`Limits`](crate::Limits)' default, 128, which holds every page written by hand or by a
/// tool.
///
/// ```
/// use lunarlight_markdown::{Limits, html};
///
/// let depth = Limits::default().most_depth();
/// let entry = "<p>Caf&eacute; <b>news</b></p><script>steal()</script><ul><li>one</li></ul>";
/// assert_eq!(html::text_flattened(entry, depth), "Café news\n\n- one");
///
/// // Past `depth`, the text is kept beside the deepest element.
/// let deep = "<div>".repeat(10_000) + "deep <i>text</i>";
/// assert_eq!(html::text_flattened(&deep, depth), "deep text");
/// assert!(html::text(&deep, Limits::default()).is_err());
/// ```
#[must_use]
pub fn text_flattened(html: &str, depth: usize) -> String {
    let options = lunarlight_xml::Options::new(depth).html().flat();
    // A flat reader refuses no depth, and the size is not held to a limit,
    // so nothing is refused.
    walk(html, options, Writer::new(Form::Text)).unwrap_or_default()
}

#[cfg(test)]
mod tests;
