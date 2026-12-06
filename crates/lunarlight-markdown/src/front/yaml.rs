//! The text values of YAML front matter, by the keys of the mappings that
//! lead to them.

use std::ops::Range;

use saphyr_parser::{Event, Parser, ScalarStyle};

use super::{Found, Layout, Style};
use crate::Kind;

/// Every value in `written` under keys that are text, with where it is
/// written and how. Mappings and lists nest at most `depth` deep.
pub(super) fn fields(written: &str, depth: usize) -> Result<Vec<Found>, (Kind, usize)> {
    // The parser counts characters, and the text is cut in bytes.
    let bytes: Vec<usize> = written
        .char_indices()
        .map(|(at, _)| at)
        .chain([written.len()])
        .collect();
    let byte = |index: usize| bytes.get(index).copied().unwrap_or(written.len());
    // The collections the value being read is in, the outermost first.
    let mut frames: Vec<Frame> = Vec::new();
    let mut fields = Vec::new();
    for event in Parser::new_from_str(written) {
        let (event, span) =
            event.map_err(|error| (Kind::FrontMatter, byte(error.marker().index())))?;
        let range = byte(span.start.index())..byte(span.end.index());
        match event {
            Event::MappingStart(..) | Event::SequenceStart(..) => {
                if frames.len() >= depth {
                    return Err((Kind::TooDeep { limit: depth }, range.start));
                }
                frames.push(match event {
                    Event::MappingStart(..) => Frame::Mapping(Key::Awaited),
                    _ => Frame::Sequence,
                });
            }
            Event::MappingEnd | Event::SequenceEnd => {
                frames.pop();
                read(&mut frames);
            }
            Event::Scalar(value, style, ..) => {
                if let Some(Frame::Mapping(key @ Key::Awaited)) = frames.last_mut() {
                    *key = Key::Named(value.into_owned());
                    continue;
                }
                if let Some(path) = path(&frames) {
                    let at = bare(written, range);
                    let layout = layout(written, &at, style);
                    fields.push((path, value.into_owned(), at, layout));
                }
                read(&mut frames);
            }
            // An alias repeats what its anchor says, which is a field where
            // the anchor is, if anywhere.
            Event::Alias(_) => read(&mut frames),
            _ => {}
        }
    }
    Ok(fields)
}

/// A collection the value being read is in.
enum Frame {
    /// A mapping, and where it is between a key and its value.
    Mapping(Key),
    /// A list. What is in it is no field.
    Sequence,
}

/// Where a mapping is between a key and its value.
enum Key {
    /// A key is next.
    Awaited,
    /// The value of a key that is text is next.
    Named(String),
    /// The value of a key that is no text, such as a list or an alias, is
    /// next. It is no field.
    Unnamed,
}

/// A node has been read in the innermost collection: after a mapping's
/// key, its value is next, and after its value, the next key.
fn read(frames: &mut [Frame]) {
    if let Some(Frame::Mapping(key)) = frames.last_mut() {
        *key = match key {
            Key::Awaited => Key::Unnamed,
            Key::Named(_) | Key::Unnamed => Key::Awaited,
        };
    }
}

/// The keys that lead to the value being read, if each is text and no list
/// is on the way.
fn path(frames: &[Frame]) -> Option<Vec<String>> {
    let keys: Option<Vec<String>> = frames
        .iter()
        .map(|frame| match frame {
            Frame::Mapping(Key::Named(key)) => Some(key.clone()),
            Frame::Mapping(Key::Awaited | Key::Unnamed) | Frame::Sequence => None,
        })
        .collect();
    keys.filter(|keys| !keys.is_empty())
}

/// What YAML reads as white space between the parts of a node: a space, a
/// tab or a line end. Any other white space, such as a no-break space, is
/// part of what it is in.
const BLANK: [char; 4] = [' ', '\t', '\n', '\r'];

/// Where a scalar's own text is within `range`: after the anchor, the tag
/// and any comment the parser counts as part of it.
///
/// The parser places an empty value at the `:` before it, so it is placed
/// after the `:` instead, where a new value is written.
fn bare(written: &str, range: Range<usize>) -> Range<usize> {
    if range.is_empty() && written.as_bytes().get(range.start) == Some(&b':') {
        return range.start.saturating_add(1)..range.end.saturating_add(1);
    }
    // One pass over the characters, each read as what the last left off
    // in, so that it ends whatever the text is.
    let mut within = Before::Gap;
    for (at, char) in written
        .get(range.clone())
        .unwrap_or_default()
        .char_indices()
    {
        within = match (within, char) {
            (Before::Property, char) if BLANK.contains(&char) => Before::Gap,
            (Before::Comment, '\n' | '\r') => Before::Gap,
            (Before::Property | Before::Comment, _) => within,
            (Before::Gap, char) if BLANK.contains(&char) => Before::Gap,
            (Before::Gap, '&' | '!') => Before::Property,
            (Before::Gap, '#') => Before::Comment,
            (Before::Gap, _) => return range.start.saturating_add(at)..range.end,
        };
    }
    range.end..range.end
}

/// What is being read before a scalar's own text.
#[derive(Clone, Copy)]
enum Before {
    /// White space, or nothing yet.
    Gap,
    /// An anchor, after `&`, or a tag, after `!`. Either ends at white space.
    Property,
    /// A comment, after `#`. It ends at the line's end.
    Comment,
}

/// How the scalar at `range` is laid out.
fn layout(written: &str, range: &Range<usize>, style: ScalarStyle) -> Layout {
    match style {
        ScalarStyle::Plain => Layout::Inline(Style::Plain),
        ScalarStyle::SingleQuoted => Layout::Inline(Style::Single),
        ScalarStyle::DoubleQuoted => Layout::Inline(Style::Double),
        ScalarStyle::Literal | ScalarStyle::Folded => {
            let block = written.get(range.clone()).unwrap_or_default();
            let (head, lines) = block.split_once('\n').unwrap_or((block, ""));
            // A block is indented with spaces alone, as deep as its first
            // line that holds more than them.
            let indent = lines
                .lines()
                .find_map(|line| {
                    let content = line.trim_start_matches(' ');
                    if content.is_empty() {
                        None
                    } else {
                        line.strip_suffix(content)
                    }
                })
                .unwrap_or("  ");
            let end = if block.ends_with("\r\n") {
                "\r\n"
            } else if block.ends_with('\n') {
                "\n"
            } else {
                ""
            };
            Layout::Block {
                head: head.trim_end_matches('\r').to_owned(),
                indent: indent.to_owned(),
                end: end.to_owned(),
                newline: if block.contains("\r\n") { "\r\n" } else { "\n" },
            }
        }
    }
}

#[cfg(test)]
mod tests;
