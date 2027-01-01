//! What this crate says to a person, each message a function of its arguments.
//!
//! Written from `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test fails
//! where the two differ.

use lunarlight_said::{Message, Says, Whole};
#[cfg(feature = "problem")]
use lunarlight_said::Sentence;

/// MDX is Markdown that may hold JSX, tags such as those of a web page.
pub(crate) const fn kind_syntax() -> Message<'static> {
    Message::plain("markdown.kind.syntax", "the MDX is not whole")
}

/// MDX is Markdown that may hold JSX, tags such as those of a web page.
pub(crate) const fn kind_crossing() -> Message<'static> {
    Message::plain("markdown.kind.crossing", "a JSX element and a link's bracket may cross each other")
}

/// A block is a part of the text, such as a paragraph or a piece of code.
pub(crate) const fn kind_open_block() -> Message<'static> {
    Message::plain("markdown.kind.open_block", "a list item starts where a block of another list's item is still open")
}

/// A line of = or - under a text makes it a heading.
pub(crate) const fn kind_loose_underline() -> Message<'static> {
    Message::plain("markdown.kind.loose_underline", "a line that underlines nothing comes before text with an underline of its own")
}

/// A container is a block quote, a list item or a footnote.
pub(crate) const fn kind_unended_table() -> Message<'static> {
    Message::plain("markdown.kind.unended_table", "a line that opens a container straight after a table may be read as its row")
}

/// A title is a text a link or an image shows beside its address, written between quotes after it. A label is the name, in square brackets, by which a link finds its address elsewhere in the document. An image's description is the text shown where the image is not.
pub(crate) const fn kind_unclear_title() -> Message<'static> {
    Message::plain("markdown.kind.unclear_title", "whether a text after a link is its title or its label cannot be told here")
}

/// An image's description is the text shown where the image is not.
pub(crate) const fn kind_unclear_link() -> Message<'static> {
    Message::plain("markdown.kind.unclear_link", "whether an image's description holds a link that starts with an image cannot be told")
}

/// A character reference writes a character by its name or number, as `&amp;` does for an ampersand. A CDATA section is a part of a web page that is read as plain text.
pub(crate) const fn kind_unfinished() -> Message<'static> {
    Message::plain("markdown.kind.unfinished", "the document begins a character reference or a CDATA section and does not finish it")
}

/// The front matter is a part above the text that holds settings, such as its title.
pub(crate) const fn kind_front_matter() -> Message<'static> {
    Message::plain("markdown.kind.front_matter", "the front matter is not written in its language")
}

/// The front matter is a part above the text that holds settings, such as its title. The path names a field by the keys that lead to it.
pub(crate) const fn kind_no_field() -> Message<'static> {
    Message::plain("markdown.kind.no_field", "the front matter has no field of that path")
}

/// The front matter is a part above the text that holds settings, such as its title.
pub(crate) const fn kind_unwritable() -> Message<'static> {
    Message::plain("markdown.kind.unwritable", "the value cannot be written so that it reads back as itself")
}

/// Markdown is a way to write a formatted text in plain characters.
pub(crate) fn kind_too_many_lines(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("the text has more lines than {limit}");
    Message::new("markdown.kind.too_many_lines", english)
        .public("limit", limit)
}

/// A mark is a character that formats the text around it, such as a bracket, an asterisk or a backtick.
pub(crate) const fn kind_too_many_marks() -> Message<'static> {
    Message::plain("markdown.kind.too_many_marks", "a paragraph or a table has too many marks for its length")
}

/// A long message is cut into parts, and a link is a piece that is never cut.
pub(crate) fn kind_too_narrow(limit: impl Into<Whole>) -> Message<'static> {
    let limit: Whole = limit.into();
    let english = format!("a piece that cannot be cut is longer than {limit}");
    Message::new("markdown.kind.too_narrow", english)
        .public("limit", limit)
}

/// A long message is cut into parts, and a link is a piece that is never cut.
pub(crate) const fn kind_too_narrow_unfit() -> Message<'static> {
    Message::plain("markdown.kind.too_narrow_unfit", "a piece that cannot be cut does not fit in one part")
}

/// What is the line and what is wrong there. The rule is the name the reader has for the fault, such as end-tag-mismatch.
pub(crate) fn part_rule<'m>(what: &'m dyn Says, rule: &'m str) -> Message<'m> {
    let english = format!("{what} ({rule})");
    Message::new("markdown.part.rule", english)
        .public("what", what.said())
        .public("rule", rule)
}

/// A profile says how a message is written for one chat application, and the target is that application. To escape a text is to write it so that none of it is markup.
#[cfg(feature = "parse")]
pub(crate) const fn fault_escape() -> Message<'static> {
    Message::plain("markdown.fault.escape", "the profile escapes text otherwise")
}

/// A profile says how a message is written for one chat application, and the target is that application.
#[cfg(feature = "parse")]
pub(crate) const fn fault_links() -> Message<'static> {
    Message::plain("markdown.fault.links", "the profile writes links otherwise")
}

/// A profile says how a message is written for one chat application, and the target is that application. A link's own target is the address it leads to.
#[cfg(feature = "parse")]
pub(crate) const fn fault_targets_as_written() -> Message<'static> {
    Message::plain("markdown.fault.targets_as_written", "the profile shows a link's target otherwise")
}

/// A profile says how a message is written for one chat application, and the target is that application.
#[cfg(feature = "parse")]
pub(crate) const fn fault_html() -> Message<'static> {
    Message::plain("markdown.fault.html", "the profile writes HTML otherwise")
}

/// A profile says how a message is written for one chat application, and the target is that application. A sigil is a character that begins a mention, such as @.
#[cfg(feature = "parse")]
pub(crate) const fn fault_sigils() -> Message<'static> {
    Message::plain("markdown.fault.sigils", "the profile leaves a sigil whole that is to be broken")
}

/// A profile says how a message is written for one chat application, and the target is that application. A mention names a person, who is told of the message.
#[cfg(feature = "parse")]
pub(crate) const fn fault_mentions() -> Message<'static> {
    Message::plain("markdown.fault.mentions", "the profile keeps a mention's link as a link")
}

/// A profile says how a message is written for one chat application, and the target is that application. A fence is the line before and after a piece of code.
#[cfg(feature = "parse")]
pub(crate) const fn fault_fences() -> Message<'static> {
    Message::plain("markdown.fault.fences", "the profile fences code that is to be escaped")
}

/// A profile says how a message is written for one chat application, and the target is that application. A mark is what is written before or around a text.
#[cfg(feature = "parse")]
pub(crate) const fn fault_heading() -> Message<'static> {
    Message::plain("markdown.fault.heading", "the profile's heading mark is not one held")
}

/// A profile says how a message is written for one chat application, and the target is that application. A mark is what is written before or around a text.
#[cfg(feature = "parse")]
pub(crate) const fn fault_emphasis() -> Message<'static> {
    Message::plain("markdown.fault.emphasis", "the profile's emphasis mark is not one held")
}

/// A profile says how a message is written for one chat application, and the target is that application. A mark is what is written before or around a text.
#[cfg(feature = "parse")]
pub(crate) const fn fault_strong() -> Message<'static> {
    Message::plain("markdown.fault.strong", "the profile's strong mark is not one held")
}

/// A profile says how a message is written for one chat application, and the target is that application. A mark is what is written before or around a text.
#[cfg(feature = "parse")]
pub(crate) const fn fault_strike() -> Message<'static> {
    Message::plain("markdown.fault.strike", "the profile's strike mark is not one held")
}

/// A profile says how a message is written for one chat application, and the target is that application. A bullet stands before an item of a list.
#[cfg(feature = "parse")]
pub(crate) const fn fault_bullet() -> Message<'static> {
    Message::plain("markdown.fault.bullet", "the profile's bullet is not one held")
}

/// A profile says how a message is written for one chat application, and the target is that application. A task mark says whether an item of a list is done.
#[cfg(feature = "parse")]
pub(crate) const fn fault_tasks() -> Message<'static> {
    Message::plain("markdown.fault.tasks", "the profile's task mark is not one held")
}

/// A profile says how a message is written for one chat application, and the target is that application. A rule is a line across the message.
#[cfg(feature = "parse")]
pub(crate) const fn fault_rule() -> Message<'static> {
    Message::plain("markdown.fault.rule", "the profile's rule is not one held")
}

/// MDX is Markdown that may hold JSX, tags such as those of a web page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_mdx() -> Sentence<'static> {
    Sentence::plain("markdown.explained.what.mdx", "The MDX cannot be read.")
}

/// Markdown is a way to write a formatted text in plain characters.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_document() -> Sentence<'static> {
    Sentence::plain("markdown.explained.what.document", "The document cannot be read.")
}

/// The front matter is a part above the text that holds settings, such as its title.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_front_matter() -> Sentence<'static> {
    Sentence::plain("markdown.explained.what.front_matter", "The front matter cannot be read.")
}

/// The front matter is a part above the text that holds settings, such as its title.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_field() -> Sentence<'static> {
    Sentence::plain("markdown.explained.what.field", "The field cannot be changed.")
}

/// A long message is cut into parts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_what_uncut() -> Sentence<'static> {
    Sentence::plain("markdown.explained.what.uncut", "The text cannot be cut into parts that each fit.")
}

/// A long message is cut into parts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_means_uncut() -> Sentence<'static> {
    Sentence::plain("markdown.explained.means.uncut", "A piece of it that is never cut, such as a link, is longer than one part may be.")
}

/// MDX is Markdown that may hold JSX, tags such as those of a web page. What is in backquotes is written so and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_syntax() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.syntax", "Close the JSX tag, the expression or the import at that line, or escape the `<` or `{` that starts it.")
}

/// MDX is Markdown that may hold JSX, tags such as those of a web page.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_crossing() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.crossing", "Close the JSX element on the same side of the link's bracket as it opens, or move a bracket, backtick or brace out of its attribute values and out of the link's address, title and label.")
}

/// A block is a part of the text, such as a piece of code.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_open_block() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.open_block", "Close the code block or the HTML block before the list item at that line, or indent the item so that it is within the block.")
}

/// What is in backquotes is written so and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_loose_underline() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.loose_underline", "Put a blank line after the line of `=` or `-` at that line, or take the line out.")
}

/// Markdown is a way to write a formatted text in plain characters.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unended_table() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.unended_table", "Put a blank line between the table and the block quote, list item or footnote at that line.")
}

/// A title is a text a link or an image shows beside its address, written between quotes after it. A label is the name, in square brackets, by which a link finds its address elsewhere in the document. An image's description is the text shown where the image is not.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unclear_title() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.unclear_title", "Write the title or the label after that place on one line, or take the link out of the image's description.")
}

/// An image's description is the text shown where the image is not. What is in backquotes is written so and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unclear_link() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.unclear_link", "Take the `^` or the link out of the image's description at that place.")
}

/// A character reference writes a character by its name or number, as `&amp;` does for an ampersand. A CDATA section is a part of a web page that is read as plain text. What is in backquotes is written so and stays as it is.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unfinished() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.unfinished", "End the character reference at that place with a `;`, write its `&` as `&amp;`, or write a backslash before the `<` that begins the section.")
}

/// The front matter is a part above the text that holds settings, such as its title.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_front_matter() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.front_matter", "Check the front matter at that line, or ask for a copy that is whole.")
}

/// The front matter is a part above the text that holds settings, such as its title.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_no_field() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.no_field", "Name a field the front matter has, by every key that leads to it.")
}

/// The front matter is a part above the text that holds settings, such as its title.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_unwritable() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.unwritable", "Change the value by hand, or write the front matter in another style.")
}

/// A long message is cut into parts.
#[cfg(feature = "problem")]
pub(crate) const fn explained_todo_uncut() -> Sentence<'static> {
    Sentence::plain("markdown.explained.todo.uncut", "Shorten the link, the code block's language or the character at that line, or allow longer parts.")
}

/// A profile says how a message is written for one chat application, and the target is that application.
#[cfg(all(feature = "problem", feature = "parse"))]
pub(crate) const fn explained_profile_what() -> Sentence<'static> {
    Sentence::plain("markdown.explained.profile.what", "The profile cannot write for that target.")
}

/// A profile says how a message is written for one chat application, and the target is that application. Markup is what formats a message.
#[cfg(all(feature = "problem", feature = "parse"))]
pub(crate) const fn explained_profile_means() -> Sentence<'static> {
    Sentence::plain("markdown.explained.profile.means", "It writes the target's markup otherwise than the target's own profile does, so a message could hold markup it was not meant to.")
}

/// A profile says how a message is written for one chat application, and the target is that application.
#[cfg(all(feature = "problem", feature = "parse"))]
pub(crate) const fn explained_profile_todo() -> Sentence<'static> {
    Sentence::plain("markdown.explained.profile.todo", "Start from the target's own profile, and change only what it keeps the same.")
}
