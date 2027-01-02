//! Text from anywhere, written so that whatever reads a doc comment takes
//! it as plain text.
//!
//! A doc comment has more readers than the language it is in. Rustdoc and
//! an editor's hover read it as Markdown, and rustdoc runs each code block
//! of it as a test of the crate. Python's `doctest` runs every line after
//! `>>>`. The tools of PHP and TypeScript read a tag, `@var` or `{@link}`,
//! as an instruction. Some readers take it as HTML. So a description copied
//! from a stranger's file into a doc comment can run code on the machine
//! that tests the generated crate, change what a static analysis believes
//! of a type, and show a link that leads elsewhere than it says.
//!
//! [`inert`] writes such a text so that each of them reads the characters
//! it holds and nothing else, and [`span`] writes one as Markdown's inline
//! code. What either answers is handed to [`Writer::doc`], which keeps it
//! from ending the comment and shows every character that hides.
//!
//! [`Writer::doc`]: crate::Writer::doc

use crate::writer::lines;

/// The characters written after a backslash wherever they stand. Markdown
/// reads the backslash before a mark as that mark alone, and each of these
/// starts or ends something in it: the backslash an escape, `` ` `` code
/// and a fence, `*` and `_` emphasis, a list and a rule, `[` and `]` a
/// link, a footnote and Rust's link to an item, `|` a table, `~` a fence
/// and text struck out. `@` starts a tag of `PHPDoc`, `JSDoc` and `TSDoc`,
/// alone or after `{`, and an address that is linked.
pub(crate) const ESCAPED: [char; 9] = ['\\', '`', '*', '_', '[', ']', '|', '~', '@'];

/// The characters written as the entity that names them, wherever they
/// stand. A reader of HTML knows no backslash, and one of Markdown reads an
/// entity as its character, so both take these for text: `<` starts a tag
/// and a link, `&` an entity, which could spell any character without
/// showing it, and `>` a quote, and three of them a line `doctest` runs.
pub(crate) const NAMED: [(char, &str); 3] = [('&', "&amp;"), ('<', "&lt;"), ('>', "&gt;")];

/// The characters written after a backslash where a line starts with one:
/// `#` a heading, `+` and `-` a list, `-` and `=` the line under a heading
/// and `-` a rule, `:` a table's second row, a definition and a field of
/// `reStructuredText`, and `.` a directive of it.
pub(crate) const START: [char; 6] = ['#', '+', '-', '=', ':', '.'];

/// `text` written so that a doc comment's readers take it for plain text,
/// a line for each of its lines, to be handed to [`Writer::doc`].
///
/// A line loses the spaces and tabs around it, since four spaces start a
/// block of code, which rustdoc runs, and two at the end break the line.
/// Each character Markdown, HTML or a tag gives a meaning is written so
/// that it has none:
///
/// - `` \ ` * _ [ ] | ~ @ `` each after a backslash, wherever it stands;
/// - `&`, `<` and `>` as `&amp;`, `&lt;` and `&gt;`;
/// - `#`, `+`, `-`, `=`, `:` and `.` after a backslash where a line starts
///   with one, and so is the `.` or `)` after the digits a line starts
///   with, which number a list;
/// - the `:` before a `/` and the `.` after `www`, in either case, after a
///   backslash, so that no address is linked.
///
/// An empty line stays, and parts two paragraphs. What is left as it is
/// reads the same to every reader: `{` and `}`, which open a tag only
/// with its `@`, quotes, and the marks rustdoc alone writes in another
/// way, `--` and `...`.
///
/// ```
/// use lunarlight_codegen::inert;
///
/// assert_eq!(inert("See [`exit`]"), "See \\[\\`exit\\`\\]");
/// assert_eq!(inert("<b>R&D</b>"), "&lt;b&gt;R&amp;D&lt;/b&gt;");
/// assert_eq!(inert("    exit(1);\n@var int"), "exit(1);\n\\@var int");
/// assert_eq!(inert("1. first\n# second"), "1\\. first\n\\# second");
/// ```
///
/// [`Writer::doc`]: crate::Writer::doc
#[must_use]
pub fn inert(text: &str) -> String {
    let mut written = String::with_capacity(text.len());
    for (at, line) in lines(text).enumerate() {
        if at > 0 {
            written.push('\n');
        }
        plain(line.trim_matches([' ', '\t']), &mut written);
    }
    written
}

/// Writes `line`, which no space starts, into `into` as [`inert`] writes a
/// line.
fn plain(line: &str, into: &mut String) {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    // How many of the letter `w` stand before this character, unbroken.
    let mut ws: usize = 0;
    let mut characters = line.chars().enumerate().peekable();
    while let Some((at, character)) = characters.next() {
        let next = characters.peek().map(|(_, after)| *after);
        let named = NAMED.iter().find(|(one, _)| *one == character);
        if let Some((_, entity)) = named {
            into.push_str(entity);
        } else {
            let marks = ESCAPED.contains(&character)
                || (at == 0 && START.contains(&character))
                || (at > 0 && at == digits && matches!(character, '.' | ')'))
                || (character == ':' && next == Some('/'))
                || (character == '.' && ws >= 3);
            if marks {
                into.push('\\');
            }
            into.push(character);
        }
        ws = if character.eq_ignore_ascii_case(&'w') {
            ws.saturating_add(1)
        } else {
            0
        };
    }
}

/// `text` as Markdown's inline code, which nothing in it ends: between
/// runs of `` ` `` one longer than the longest it holds, on one line, a
/// space for each end of a line within it.
///
/// A space stands inside each run where the text starts or ends with a
/// `` ` `` or a space, since Markdown takes one space off each side of
/// such a span, and a text of nothing is a span of one space. Markdown
/// reads nothing between the runs but the characters, so nothing there is
/// escaped; a reader that knows no Markdown reads the text as it would any
/// other, and is handed [`inert`] text instead.
///
/// ```
/// use lunarlight_codegen::span;
///
/// assert_eq!(span("user.name"), "`user.name`");
/// assert_eq!(span("a `b` c"), "``a `b` c``");
/// assert_eq!(span("`b`"), "`` `b` ``");
/// ```
#[must_use]
pub fn span(text: &str) -> String {
    let code = lines(text).collect::<Vec<&str>>().join(" ");
    if code.is_empty() {
        return "` `".to_owned();
    }
    let mut longest: usize = 0;
    let mut run: usize = 0;
    for character in code.chars() {
        run = if character == '`' {
            run.saturating_add(1)
        } else {
            0
        };
        longest = longest.max(run);
    }
    let fence = "`".repeat(longest.saturating_add(1));
    let edge = |character: &str| code.starts_with(character) || code.ends_with(character);
    let blank = code.chars().all(|character| character == ' ');
    let pad = if !blank && (edge("`") || edge(" ")) {
        " "
    } else {
        ""
    };
    format!("{fence}{pad}{code}{pad}{fence}")
}

/// `text`, Markdown that is kept, written so that it holds no block of
/// code, for the doc comment of a language whose tools run one.
///
/// Rustdoc compiles and runs every block of code it reads as Rust, as a
/// test of the crate the comment is in, and it reads one as Rust unless
/// the block names another language. Markdown opens a block in two ways:
/// with a fence, three or more `` ` `` or `~` in a row, and with a line
/// indented by four columns, which a tab reaches too. Either can stand in
/// a quote or in an item of a list, and a text that follows Markdown's
/// rules less closely than rustdoc's reader does cannot say where each
/// starts and ends. So none is left to find:
///
/// - each `` ` `` and `~` of three or more in a row is written after a
///   backslash, so that no three stand together;
/// - a tab is written as a space;
/// - four spaces or more in a row are written as three.
///
/// What a block held is read as the text around it, and everything else
/// of the Markdown stays: emphasis, a link, a list, a span of code.
pub(crate) fn blockless(text: &str) -> String {
    let spaced: Vec<char> = text
        .chars()
        .map(|character| if character == '\t' { ' ' } else { character })
        .collect();
    let mut written = String::with_capacity(text.len());
    for run in spaced.chunk_by(|one, next| one == next) {
        match run.first().copied() {
            Some(' ') => written.extend(run.iter().take(MOST_SPACES)),
            Some(mark @ ('`' | '~')) if run.len() >= FENCE => {
                for _ in run {
                    written.push('\\');
                    written.push(mark);
                }
            }
            _ => written.extend(run),
        }
    }
    written
}

/// How many `` ` `` or `~` in a row open a fence.
const FENCE: usize = 3;

/// The most spaces left in a row: one fewer than indent a block of code.
const MOST_SPACES: usize = 3;

#[cfg(test)]
mod tests;
