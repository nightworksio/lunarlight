//! How far a reader goes: for a document, its front matter and the HTML read
//! into Markdown alike.

/// The most a reader takes on: how many bytes, and how deep.
///
/// The parser's time grows faster than the text for some shapes: many
/// lines, a long table, or many brackets in one paragraph take time that
/// grows with the square of their number. So a document has a bound on its
/// lines, `Kind::TooManyLines`, and one on the marks in its text,
/// `Kind::TooManyMarks`. Both follow from the size: a caller that allows
/// twice the default has twice as many, and one that allows less has those
/// of the default. A caller that reads documents from strangers sets the
/// size to what it can afford. A tree is let go of one call deeper for each node within
/// another, so the depth is what keeps a tree from overflowing the stack.
///
/// The guards read a document with the parser too, each as cheaply as it
/// can, and most documents need none of that: Markdown is then parsed once,
/// and MDX with tags and links up to three times more. What a hostile text
/// can bring about is bounded as well: its bytes are parsed ten times at the
/// most, and eighteen times as MDX. A caller with a deadline allows that
/// many times what one parse of the size takes, or fewer bytes.
///
/// For a document, the bytes are the whole text, and the depth is that of
/// its tree, the root counting as one. For front matter, the bytes are
/// those between its fences, and the depth is that of its mappings,
/// tables, lists and arrays, the outermost counting as one. For HTML read
/// into Markdown, the bytes are the HTML's, and the depth is that of its
/// elements.
///
/// By default 256 KiB, nested 128 deep. A page written by hand is a few
/// tens of kilobytes, and nests a dozen deep. 256 KiB takes the parser well
/// under a second for prose, and up to two seconds for the slowest shape
/// that is read, thousands of small tables. 128 holds every document written by
/// hand or by a tool, and takes little of a thread's stack.
pub type Limits = lunarlight_lines::Limits<{ 256 * 1024 }, 128>;
