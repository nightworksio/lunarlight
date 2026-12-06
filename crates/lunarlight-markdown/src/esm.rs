//! Where an MDX import or export ends.
//!
//! The parser reads `import` and `export` only when it is handed a function
//! that says whether the lines so far are a whole statement. A JavaScript
//! parser would say it best, and none is carried here: the code is kept as
//! it is written, and only where it ends is needed.

use markdown::MdxSignal;

/// Whether `code` is whole: its brackets are closed, and it does not end
/// within a string or a block comment. Nothing else of it is read.
///
/// A statement that is not whole asks the parser for its next line, and one
/// that is still not whole at the end of the document is refused there.
pub(crate) fn whole(code: &str) -> MdxSignal {
    let mut depth = 0_i64;
    // What ends the string or the comment the code is in.
    let mut until: Option<&str> = None;
    let mut at = 0;
    while let Some(rest) = code.get(at..).filter(|rest| !rest.is_empty()) {
        let step = |rest: &str| rest.chars().next().map_or(1, char::len_utf8);
        match until {
            Some(end) if rest.starts_with(end) => {
                until = None;
                at += end.len();
                continue;
            }
            // A line comment and a block comment have no escapes.
            Some("\n" | "*/") => {}
            // The character after a backslash, and the backslash below.
            Some(_) if rest.starts_with('\\') => at += rest.get(1..).map_or(0, step),
            Some(_) => {}
            None => {
                // The whole of what opens a comment is passed over, so that
                // the `*` of `/*` does not also close it.
                let opens = ["//", "/*", "\"", "'", "`"]
                    .into_iter()
                    .find(|start| rest.starts_with(start));
                if let Some(start) = opens {
                    until = Some(match start {
                        "//" => "\n",
                        "/*" => "*/",
                        quote => quote,
                    });
                    at += start.len();
                    continue;
                }
                match rest.chars().next() {
                    Some('(' | '[' | '{') => depth += 1,
                    Some(')' | ']' | '}') => depth -= 1,
                    _ => {}
                }
            }
        }
        at += step(rest);
    }
    // A line comment ends at the end of the code as well as at a line end.
    if depth > 0 || until.is_some_and(|until| until != "\n") {
        MdxSignal::Eof(
            "the import or export goes on".to_owned(),
            Box::new("lunarlight-markdown".to_owned()),
            Box::new("unexpected-eof".to_owned()),
        )
    } else {
        MdxSignal::Ok
    }
}

#[cfg(test)]
mod tests;
