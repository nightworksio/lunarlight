//! A directive, read from the text of one comment.

/// What a directive asks of its tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Form {
    /// `<tool>-ignore`: the line the comment starts on, where code is before
    /// it there, and else the line after it.
    Ignore,
    /// `<tool>-ignore-next-line`: the line after the comment, wherever it
    /// stands.
    IgnoreNextLine,
    /// `<tool>-ignore-file`: the whole file.
    IgnoreFile,
    /// `<tool>-disable`: from the comment on, until an enable of its rules.
    Disable,
    /// `<tool>-enable`: the end of the regions of its rules.
    Enable,
}

/// The forms by the words after the tool's name, each before any other
/// that starts it, so the longest is found.
const FORMS: [(&str, Form); 5] = [
    ("ignore-next-line", Form::IgnoreNextLine),
    ("ignore-file", Form::IgnoreFile),
    ("ignore", Form::Ignore),
    ("disable", Form::Disable),
    ("enable", Form::Enable),
];

/// A directive a comment holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Directive {
    /// What it asks.
    pub form: Form,
    /// The rules it names, in their order. One that names none is about
    /// every rule.
    pub rules: Vec<String>,
    /// Why, as the text after ` -- ` says.
    pub reason: Option<String>,
}

/// The directive for `tool` that the text of a comment holds, between the
/// comment's marks, if it holds one.
///
/// A directive starts a line of the text, after blanks and the `*` that
/// starts a line of a doc comment, and may start with `@`, as the
/// directives of a doc block do. Its name is the tool's, a `-` and its
/// form, and the form ends where the line or a blank does, so
/// `<tool>-ignored` is none. The rules follow, apart by commas or blanks,
/// and then ` -- ` and the reason, up to the end of the line. Of the lines
/// of a comment, the first that holds a directive is read.
///
/// Anything before ` -- ` is a rule: a tool whose own reason is written
/// another way, as `(why)` after the rules, has its words read as rules
/// here, which no rule a caller looks for matches. Only the text after
/// ` -- ` is a reason.
///
/// ```
/// use lunarlight_directive::{Form, read};
///
/// let read = read(" lint-ignore-next-line a, b -- it is generated", "lint").unwrap();
/// assert_eq!(read.form, Form::IgnoreNextLine);
/// assert_eq!(read.rules, ["a", "b"]);
/// assert_eq!(read.reason.as_deref(), Some("it is generated"));
///
/// let parenthesised = lunarlight_directive::read(" lint-ignore a (why)", "lint").unwrap();
/// assert_eq!(parenthesised.rules, ["a", "(why)"]);
/// assert_eq!(parenthesised.reason, None);
/// ```
#[must_use]
pub fn read(text: &str, tool: &str) -> Option<Directive> {
    if tool.is_empty() {
        return None;
    }
    text.lines().find_map(|line| directive(line, tool))
}

/// The directive for `tool` that starts `line`, if one does.
fn directive(line: &str, tool: &str) -> Option<Directive> {
    let line = line.trim_start().trim_start_matches('*').trim_start();
    let line = line.strip_prefix('@').unwrap_or(line);
    let named = line.strip_prefix(tool)?.strip_prefix('-')?;
    let (form, rest) = FORMS.iter().find_map(|(word, form)| {
        let rest = named.strip_prefix(word)?;
        let ended = rest.chars().next().is_none_or(char::is_whitespace);
        ended.then_some((*form, rest))
    })?;
    let (rules, reason) = match apart(rest) {
        Some(at) => (
            rest.get(..at).unwrap_or_default(),
            rest.get(at.saturating_add(2)..).map(str::trim),
        ),
        None => (rest, None),
    };
    let rules = rules
        .split(|character: char| character == ',' || character.is_whitespace())
        .filter(|rule| !rule.is_empty())
        .map(str::to_owned)
        .collect();
    Some(Directive {
        form,
        rules,
        reason: reason
            .filter(|reason| !reason.is_empty())
            .map(str::to_owned),
    })
}

/// Where the `--` that sets the reason apart from the rules is in `rest`:
/// the first with a blank before it and a blank or the end after it, so a
/// rule's own `--` is part of its name.
fn apart(rest: &str) -> Option<usize> {
    rest.match_indices("--").map(|(at, _)| at).find(|&at| {
        let before = rest.get(..at).unwrap_or_default();
        let after = rest.get(at.saturating_add(2)..).unwrap_or_default();
        before.ends_with(char::is_whitespace)
            && after.chars().next().is_none_or(char::is_whitespace)
    })
}

#[cfg(test)]
mod tests;
