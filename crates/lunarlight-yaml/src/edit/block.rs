//! Text written over a block as a block of the same mark, where one can
//! hold it.
//!
//! An author who wrote a value as a block, a `|` or a `>` and its lines
//! below it, chose to read it as lines, so a new text is written the same
//! way: at the column the block's lines stood at, with the line end that
//! follows it, and with the comment after its mark where it has one.
//!
//! The chomping indicator is the one that says how the new text ends: `-`
//! for no line end, none for one, `+` for more. The indentation indicator
//! the block was written with is kept. One is written where the text's
//! first line that holds anything starts with a space, which would
//! otherwise be read as indentation, or with a tab, which some readers
//! refuse where they look for the indentation themselves.
//!
//! A folded block, after `>`, reads the end of one line before another as a
//! space, and each empty line between the two as a line end. So a line end
//! between two lines is written as one more than the text has. Beside a
//! line that starts with a space or a tab, and before the first line that
//! holds anything, a folded block keeps each line end as it is, and so does
//! this writer.
//!
//! A block cannot hold every text. A carriage return in it would read back
//! as a line feed, and a character that does not stand as itself cannot be
//! written at all. Nor is a block written where how it reads depends on
//! what this writer does not know: where the block is not a value of a
//! block mapping or an item of a block sequence whose `-` is on its line,
//! as the document's own value is, since an indentation indicator counts
//! from the column of what holds the block and readers count differently
//! for a document's own value; where an indicator would pass 9; where
//! blank lines after the block would join a text that keeps its last line
//! ends; and where a line that is none of its own follows a block of no
//! lines, a comment or a tab deeper than what holds it or a tab right
//! after its header, which a reader takes for its first line or refuses.
//! Such a text is written as any other is.

use saphyr_parser::ScalarStyle;

use super::{STEP, Target, line_end, own, spell};

/// What a block starts with, which says how its line ends read.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mark {
    /// `|`: each line end is one of the text.
    Literal,
    /// `>`: a line end between two lines joins them with a space.
    Folded,
}

impl Mark {
    /// The mark a scalar of `style` starts with, where it is a block.
    pub(super) const fn of(style: ScalarStyle) -> Option<Self> {
        match style {
            ScalarStyle::Literal => Some(Self::Literal),
            ScalarStyle::Folded => Some(Self::Folded),
            ScalarStyle::Plain | ScalarStyle::SingleQuoted | ScalarStyle::DoubleQuoted => None,
        }
    }

    const fn character(self) -> char {
        match self {
            Self::Literal => '|',
            Self::Folded => '>',
        }
    }
}

/// The bytes of `text` from the target's start to the end of its block's
/// last line, and the block of `mark` that takes their place, or none where
/// a block cannot hold `value` there.
pub(super) fn written(
    text: &str,
    target: &Target,
    mark: Mark,
    value: &str,
) -> Option<(usize, String)> {
    if !value
        .chars()
        .all(|character| character == '\n' || spell::stands(character))
    {
        return None;
    }
    let holder = target.holder?;
    let header = Header::read(text, own(text, target.start), mark)?;
    let rest = text.get(header.end..)?;
    let line = header
        .end
        .saturating_add(rest.find(['\n', '\r']).unwrap_or(rest.len()));
    let column = match header.indent {
        Some(indent) => holder.saturating_add(indent),
        // A block of no lines says nothing of where its lines start.
        None => detected(text, line, holder).unwrap_or(holder.saturating_add(STEP)),
    };
    let end = last_line(text, line, column).unwrap_or(line);
    let body = value.trim_end_matches('\n');
    let breaks = value.len().saturating_sub(body.len());
    let lines: Vec<&str> = match mark {
        _ if body.is_empty() => Vec::new(),
        Mark::Literal => body.split('\n').collect(),
        Mark::Folded => unfolded(body),
    };
    let indent = match header.indent {
        Some(indent) => Some(indent),
        None if spaced(&lines) => {
            let indent = column.saturating_sub(holder);
            if indent > 9 {
                return None;
            }
            Some(indent)
        }
        None => None,
    };
    if lines.is_empty() && borrows(text, end, holder) {
        return None;
    }
    let chomping = match (lines.is_empty(), breaks) {
        (_, 0) => "-",
        (false, 1) => "",
        _ => {
            if blank_after(text, end) {
                return None;
            }
            "+"
        }
    };
    let ending = ending_at(text, end);
    let mut written = String::from(mark.character());
    if let Some(indent) = indent {
        written.push_str(&indent.to_string());
    }
    written.push_str(chomping);
    written.push_str(text.get(header.end..line).unwrap_or_default());
    let margin = " ".repeat(column);
    for each in &lines {
        written.push_str(ending);
        if !each.is_empty() {
            written.push_str(&margin);
            written.push_str(each);
        }
    }
    // The line end after the block's last line is the text's own, and is
    // the text's last break; a block of no lines has none of its own.
    let extra = if lines.is_empty() {
        breaks
    } else {
        breaks.saturating_sub(1)
    };
    for _ in 0..extra {
        written.push_str(ending);
    }
    // At the end of the text, a reader counts the line end the block's last
    // line does not have, but not an empty line after it: the line end that
    // would follow the block, and end the last of them, is written.
    if end == text.len() && extra > 0 {
        written.push_str(ending);
    }
    Some((end, written))
}

/// The line end at `end`, which follows the block's last line, or the
/// text's own where none follows. The block's line ends are of its kind,
/// so the last of them meets it as two: a `\r` written before a `\n`
/// would read as one line end with it, and lose a line the text keeps.
fn ending_at(text: &str, end: usize) -> &'static str {
    let rest = text.get(end..).unwrap_or_default();
    if rest.starts_with("\r\n") {
        "\r\n"
    } else if rest.starts_with('\r') {
        "\r"
    } else if rest.starts_with('\n') {
        "\n"
    } else {
        line_end(text)
    }
}

/// The lines a folded block reads `body` from, which ends in no line end:
/// its own, with an empty line more between two that a block would join.
fn unfolded(body: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    // Whether the last line that holds anything is one a block joins.
    let mut joins = false;
    for line in body.split('\n') {
        if !line.is_empty() {
            let folds = !line.starts_with([' ', '\t']);
            if joins && folds {
                lines.push("");
            }
            joins = folds;
        }
        lines.push(line);
    }
    lines
}

/// A block's header: the indentation indicator it was written with, and
/// where its indicators end.
struct Header {
    indent: Option<usize>,
    end: usize,
}

impl Header {
    /// The header of the block whose `mark` is at byte `at`, or none where
    /// none is there. A header has two indicators at most, which the reader
    /// checked.
    fn read(text: &str, at: usize, mark: Mark) -> Option<Self> {
        let rest = text.get(at..)?.strip_prefix(mark.character())?;
        let length = rest
            .find(|character| !"+-123456789".contains(character))
            .unwrap_or(rest.len());
        let indicators = rest.get(..length)?;
        let indent = indicators
            .chars()
            .find_map(|character| character.to_digit(10))
            .and_then(|digit| usize::try_from(digit).ok());
        let end = at.saturating_add(1).saturating_add(length);
        Some(Self { indent, end })
    }
}

/// The lines of `text` from byte `from`, a line end before each, with
/// where each starts and ends.
fn lines(text: &str, from: usize) -> impl Iterator<Item = (usize, &str)> {
    let mut at = from;
    std::iter::from_fn(move || {
        let rest = text.get(at..)?;
        let skip = if rest.starts_with("\r\n") {
            2
        } else if rest.starts_with(['\n', '\r']) {
            1
        } else {
            return None;
        };
        let start = at.saturating_add(skip);
        let line = text.get(start..)?;
        let line = line.get(..line.find(['\n', '\r']).unwrap_or(line.len()))?;
        at = start.saturating_add(line.len());
        Some((start, line))
    })
}

/// The column the block whose header line ends at `line` writes its lines
/// at, as a reader detects it: that of its first line holding more than
/// spaces. None where it has no such line, its first being one that stands
/// no deeper than what holds the block, at `holder`, and so ends it.
fn detected(text: &str, line: usize, holder: usize) -> Option<usize> {
    let (_, first) =
        lines(text, line).find(|(_, each)| !each.trim_start_matches(' ').is_empty())?;
    let column = margin(first);
    (column > holder).then_some(column)
}

/// Whether a block of no lines that ends at `end`, held at `holder`, would
/// be read from a line of the text after it, which is none of its own.
///
/// A reader takes the column of a block's lines from the first line after
/// its header that holds more than spaces, where the block does not say
/// it, and refuses that line where the block does and it stands less deep
/// than it says but deeper than what holds the block. It refuses a tab
/// that starts the line after the header whatever the block says.
fn borrows(text: &str, end: usize, holder: usize) -> bool {
    let tabbed = lines(text, end)
        .next()
        .is_some_and(|(_, each)| each.starts_with('\t'));
    tabbed || detected(text, end, holder).is_some()
}

/// How many spaces `line` starts with.
fn margin(line: &str) -> usize {
    line.len()
        .saturating_sub(line.trim_start_matches(' ').len())
}

/// Where the block whose header line ends at `line`, its lines at
/// `column`, ends: past the last of its lines that holds more than its
/// margin. None where it has none. A line of spaces alone deeper than the
/// margin is one of its lines, and a blank line one only where a line of
/// it follows.
fn last_line(text: &str, line: usize, column: usize) -> Option<usize> {
    let mut last = None;
    for (start, each) in lines(text, line) {
        if each.len() > column && margin(each) >= column {
            last = Some(start.saturating_add(each.len()));
        } else if !each.trim_start_matches(' ').is_empty() {
            break;
        }
    }
    last
}

/// Whether the line after the one that ends at `end` is blank, and so
/// would be read as a line end of a block that keeps them.
fn blank_after(text: &str, end: usize) -> bool {
    lines(text, end).next().is_some_and(|(start, each)| {
        start < text.len() && each.trim_matches([' ', '\t']).is_empty()
    })
}

/// Whether the first of `lines` that holds anything starts with white space,
/// which a reader would take for the block's indentation.
fn spaced(lines: &[&str]) -> bool {
    lines
        .iter()
        .find(|line| !line.is_empty())
        .is_some_and(|line| line.starts_with([' ', '\t']))
}

#[cfg(test)]
mod tests;
