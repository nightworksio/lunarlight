//! Where an MDX import or export ends.
//!
//! The parser reads `import` and `export` only when it is handed a function
//! that says whether the lines so far are a whole statement. A JavaScript
//! parser would say it best, and none is carried here: the code is kept as
//! it is written, and only where it ends is needed.

use std::cell::Cell;

use markdown::MdxSignal;

/// What opens a comment or a string, outside of one.
const OPENS: [&str; 5] = ["//", "/*", "\"", "'", "`"];

/// Says whether the lines of an import or export so far are whole, and
/// keeps what it read of them.
///
/// The parser asks at each blank line within a statement, each time with
/// the whole statement so far. Read from its first byte each time, a
/// statement of many blank lines would be read once for each of them, a
/// time that grows with the square of its length. So what is read is kept,
/// and the next question about the same statement starts where the last one
/// stopped: the parser asks again only about a statement it was told goes
/// on, with the lines after it added, and a statement it was told is whole
/// is over.
///
/// The parser gathers the statement's lines into a text of their own for
/// each question, a copy of its bytes and no more, which is the part of the
/// time that still grows with the number of blank lines.
#[derive(Default)]
pub(crate) struct Guard {
    held: Cell<Held>,
}

/// How far into the statement asked about last it was read, and what was
/// open there.
#[derive(Clone, Copy, Default)]
struct Held {
    scan: Scan,
    read: usize,
}

/// What is open at a place of the code: how deep its brackets are, and
/// what ends the string or the comment it is in.
#[derive(Clone, Copy, Default)]
struct Scan {
    depth: i64,
    until: Option<&'static str>,
}

impl Guard {
    /// Whether `code` is whole: its brackets are closed, and it does not end
    /// within a string or a block comment. Nothing else of it is read.
    ///
    /// A statement that is not whole asks the parser for its next line, and
    /// one that is still not whole at the end of the document is refused
    /// there.
    pub(crate) fn whole(&self, code: &str) -> MdxSignal {
        let mut held = self.held.get();
        // A text that ends before where the last was read to is a statement
        // of its own.
        if !code.is_char_boundary(held.read) {
            held = Held::default();
        }
        // What a step reads is settled by its next two characters at most,
        // so it is kept only while two are there: a line added after the
        // last character could change what it reads.
        while let Some(rest) = code.get(held.read..) {
            let mut ahead = rest.chars();
            let (Some(next), Some(_)) = (ahead.next(), ahead.next()) else {
                break;
            };
            held.read = held.read.saturating_add(held.scan.step(rest, next));
        }
        // The last character is read on a copy, and not kept.
        let mut end = held.scan;
        let mut at = held.read;
        while let Some((rest, next)) = code
            .get(at..)
            .and_then(|rest| Some((rest, rest.chars().next()?)))
        {
            at = at.saturating_add(end.step(rest, next));
        }
        // A line comment ends at the end of the code as well as at a line
        // end.
        if end.depth > 0 || end.until.is_some_and(|until| until != "\n") {
            self.held.set(held);
            MdxSignal::Eof(
                "the import or export goes on".to_owned(),
                Box::new("lunarlight-markdown".to_owned()),
                Box::new("unexpected-eof".to_owned()),
            )
        } else {
            self.held.set(Held::default());
            MdxSignal::Ok
        }
    }
}

impl Scan {
    /// Reads the first step of `rest`, whose first character is `next`, and
    /// answers how many bytes it took: at least that character, so a reading
    /// ends whatever the code is.
    fn step(&mut self, rest: &str, next: char) -> usize {
        match self.until {
            Some(end) if rest.starts_with(end) => {
                self.until = None;
                return end.len();
            }
            // A line comment and a block comment have no escapes.
            Some("\n" | "*/") => {}
            // The character after a backslash is passed over with it.
            Some(_) if next == '\\' => {
                let after = rest.chars().nth(1).map_or(0, char::len_utf8);
                return next.len_utf8().saturating_add(after);
            }
            Some(_) => {}
            None => {
                // The whole of what opens a comment is passed over, so that
                // the `*` of `/*` does not also close it.
                if let Some(start) = OPENS.into_iter().find(|start| rest.starts_with(start)) {
                    self.until = Some(match start {
                        "//" => "\n",
                        "/*" => "*/",
                        quote => quote,
                    });
                    return start.len();
                }
                match next {
                    '(' | '[' | '{' => self.depth = self.depth.saturating_add(1),
                    ')' | ']' | '}' => self.depth = self.depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
        next.len_utf8()
    }
}

#[cfg(test)]
mod tests;
