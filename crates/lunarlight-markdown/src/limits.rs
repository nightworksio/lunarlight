//! How far a reader goes: for a document, its front matter and the HTML read
//! into Markdown alike.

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
/// tables, lists and arrays, the outermost counting as one. For HTML read
/// into Markdown, the bytes are the HTML's, and the depth is that of its
/// elements.
///
/// By default 256 KiB, nested 128 deep. A page written by hand is a few
/// tens of kilobytes, and nests a dozen deep. 256 KiB takes the parser well
/// under a second for prose, and some tens of seconds for the slowest
/// shape, a table of thousands of rows. 128 holds every document written by
/// hand or by a tool, and takes little of a thread's stack.
pub type Limits = lunarlight_lines::Limits<{ 256 * 1024 }, 128>;
