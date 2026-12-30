/**
 * HTML read as WHATWG's HTML Living Standard reads it, an event at a time with the bytes of every
 * part, and text and values written for HTML, as the Rust crate `lunarlight-xml` reads and writes
 * them with its `html` feature. The shared vectors in `vectors/xml/html` hold both to that.
 *
 * - {@link HtmlReader} reads a page's UTF-8 within a depth of elements, and gives each start tag,
 *   each end, each text and each other part as the bytes it stands at, with the ends HTML implies:
 *   for void elements, for end tags left out, and for end tags that close more than one element.
 *   What only a tree could do, moving a part or making one up, is left to whoever builds one. What
 *   a tag ends is kept as elements open and close, so the depth adds no time to a tag.
 * - {@link XmlError} is why it reads no further: `syntax` where the page ends inside a tag, which a
 *   browser drops, and `too_deep` where its elements nest past the depth. It holds nothing of the
 *   page.
 * - {@link unescape} reads what a text says between tags, each reference as a browser reads one
 *   there, and {@link isReferenceName} says whether a name is one HTML gives a character.
 * - {@link HtmlEscape} writes text and values for HTML: both quotes escaped and `'` as `&#39;`, or
 *   element text alone with only its `&` and `<` escaped, and keeps or drops a control character,
 *   which HTML takes in no spelling, as {@link Controls} says.
 *
 * Template syntax, such as `{{ $name }}`, is text to the reader, as it is to a browser.
 */

export { unescape } from './decode.ts';
export { isReferenceName } from './entities.ts';
export { KINDS, type Kind, XmlError, kindSays } from './error.ts';
export { CONTROLS, type Controls, HtmlEscape } from './escape.ts';
export type { Attribute, Span, Tag } from './lex.ts';
export { type Event, HtmlReader, type Part } from './tree.ts';
