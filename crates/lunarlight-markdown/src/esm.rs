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
    // Each turn takes at least a character, so the reading ends whatever
    // the code is.
    let mut chars = code.chars();
    loop {
        let rest = chars.as_str();
        let Some(next) = chars.next() else {
            break;
        };
        match until {
            Some(end) if rest.starts_with(end) => {
                until = None;
                pass(&mut chars, end);
            }
            // A line comment and a block comment have no escapes.
            Some("\n" | "*/") => {}
            // The character after a backslash is passed over with it.
            Some(_) if next == '\\' => {
                chars.next();
            }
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
                    pass(&mut chars, start);
                } else {
                    match next {
                        '(' | '[' | '{' => depth = depth.saturating_add(1),
                        ')' | ']' | '}' => depth = depth.saturating_sub(1),
                        _ => {}
                    }
                }
            }
        }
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

/// Passes over what is left of `token` after its first character, which
/// is already read.
fn pass(chars: &mut std::str::Chars<'_>, token: &str) {
    for _ in token.chars().skip(1) {
        chars.next();
    }
}

#[cfg(test)]
mod tests;
