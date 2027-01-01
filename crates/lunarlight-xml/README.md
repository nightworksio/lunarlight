# lunarlight-xml

Layer 1, values: XML that a stranger wrote, and HTML, read with where in
the text each part of it is.

A file kept by hand, or by another tool, is changed by replacing the
bytes of one part and leaving every other byte as it was. So every
element, attribute, text, comment and instruction here knows the bytes
it is written in, as well as what it says, and `Escape` writes what
goes in its place.

- `parse` reads a whole `Document` into a tree of `Element`s.
- `Reader` reads it an `Event` at a time, and reads into a tree only
  the elements a caller asks for, so a large file is never held whole.
  `Reader::pass_over` goes on past one that nests too deep.
- `Escape` writes text and attribute values, with the file's line ends,
  and refuses a character no spelling makes XML, which `is_char` names,
  rather than write what no reader accepts.
- `HtmlEscape` writes text and values for HTML in one pass, both
  quotes escaped and `'` as `&#39;`, or element text alone with only its
  `&` and `<` escaped, and keeps or drops a control character, which
  HTML takes in no spelling, as `Controls` says.
- `decoding` reads a document's bytes as its text, as XML tells its
  encoding: UTF-8 or UTF-16, with or without a byte order mark, within
  a bound of bytes counted before they are decoded.

XML can make a small file large, or make a reader fetch something,
through a document type that declares entities.

No document type is read: one is refused, or, where `Doctype::Named`
says so, one that only names its definition is passed over.

A reference reads as one of the five entities XML defines or as a
character by its number, and nothing a document declares is ever
expanded: where `Entities` lets another name through, it says what it
is written in, or what HTML's name of it says, which is at most two
characters.

A character XML does not allow is refused however it is written.

The depth of the elements is the caller's to set in `Options`, and
nothing else grows faster than the text: what is read is a bounded
multiple of the text, in time linear in it.

That multiple is large for a tree. An empty element, `<a/>`, is four
bytes of text and a node of up to 128 bytes on a 64-bit target, so a
tree is up to 32 times its text, and twice that while a vector of nodes
grows. `Options::nodes` bounds how many nodes a document holds, for a
caller that holds the tree of a stranger's document.

The tokens are found by `quick-xml`. Names, attributes, references and
where text begins and ends are read here, byte by byte.

With the `html` feature, which is off by default, `Options::html` has
the text read as HTML instead, by a tokenizer of this crate that follows
WHATWG's, into the same events, elements and ranges.

An HTML template, with the template language's own syntax in it as text,
is edited the way an XML file is.

HTML adds void elements, end tags left out, attributes without quotes or
values, raw text in `script` and `style`, and HTML's named references.

A reader gives the tokens and the ends HTML implies, not the tree a
browser builds: `Reader` says what that leaves out.

`Options::flat` has an element that would nest past the depth read
beside the deepest, as a browser puts it, rather than refused, so a
reader that wants every word of a page reads it however deep it nests,
in time linear in the text.

The tokenizer and the table of HTML's names are most of what the crate
weighs, so a reader of XML alone carries neither.

`Entities::Html` comes with the same feature, and so does
`html::is_reference_name`, which says whether a name is one of them, for
a writer that has to know which `&name;` a reader decodes, and
`html::unescape`, which reads a text's references as HTML reads them
between tags, for raw text whose writer escaped it all the same.

With the `problem` feature, which is off by default, an `Error`
explains itself as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
