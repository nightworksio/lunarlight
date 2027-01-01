//! A value of a TOML file: read from what the file writes, and written so
//! that a TOML reader reads back exactly it.

use std::collections::BTreeSet;
use std::fmt;

use crate::document::Scalar;

/// A value a TOML file holds, of a type every language reads the same way.
///
/// A float has no one spelling in every language, and a date or a time is
/// held differently by each reader, so neither is one: reading one answers
/// nothing, and a caller that sets one writes it as text.
#[derive(Clone)]
pub enum Value {
    /// A string, of any of TOML's four kinds.
    Text(String),
    /// An integer that fits in 64 bits, in decimal, hexadecimal, octal or
    /// binary, with `_` between its digits or not. One past those bits is
    /// no value here, as a TOML reader refuses it.
    Integer(i64),
    /// `true` or `false`.
    Bool(bool),
    /// An array, each item a value of its own.
    List(Vec<Value>),
    /// A table, each key with its value, in the order they are written.
    ///
    /// Where a header can open it, a table set into a file is written as a
    /// section of its own, `[a.b]` and its keys' lines, and a list of
    /// tables as an array of tables, `[[a.b]]` for each item; anywhere
    /// else, in an inline table or an array, in braces. A table read from a
    /// file is always one, however the file writes it.
    Table(Vec<(String, Value)>),
    /// A table written in braces wherever it is set, `{ key = value }`, on
    /// the line of its key or within the value that holds it: a table its
    /// author keeps on one line, such as `token = { secret = "NAME" }`, or a
    /// list of them, which is an array and never an array of tables.
    ///
    /// It is how a table is written, and says what a [`Table`](Self::Table)
    /// of the same keys says: the two are equal, a file is never read as
    /// one, an inline table the file writes being a `Table` like any other,
    /// and one set over a table that already holds its keys leaves that
    /// table as it is written.
    Inline(Vec<(String, Value)>),
}

impl PartialEq for Value {
    /// Whether the two say the same: a table equal to another of the same
    /// keys in the same order, written in braces or not.
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Text(mine), Self::Text(theirs)) => mine == theirs,
            (Self::Integer(mine), Self::Integer(theirs)) => mine == theirs,
            (Self::Bool(mine), Self::Bool(theirs)) => mine == theirs,
            (Self::List(mine), Self::List(theirs)) => mine == theirs,
            (
                Self::Table(mine) | Self::Inline(mine),
                Self::Table(theirs) | Self::Inline(theirs),
            ) => mine == theirs,
            _ => false,
        }
    }
}

impl Eq for Value {}

impl fmt::Debug for Value {
    /// Which kind of value it is, and not what it says: a setting may be a
    /// credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Text(_) => "Text",
            Self::Integer(_) => "Integer",
            Self::Bool(_) => "Bool",
            Self::List(_) => "List",
            Self::Table(_) => "Table",
            Self::Inline(_) => "Inline",
        })
    }
}

impl Value {
    /// The value as TOML writes it: text in the quotes `spelt` names
    /// where it can be, and in double quotes on one line otherwise, an
    /// integer in decimal, an array's items parted by `, `, and a table in
    /// braces, `{ key = value }`, or `{}` where it is empty.
    ///
    /// A text written over one keeps its quotes where it can, as the author
    /// chose them, which is why `spelt` is asked. Text in single quotes
    /// stays in them where nothing in it needs an escape. Text in three
    /// quotes stays in them where it has a line feed, each line on a line
    /// of its own after one that opens it, so that a change to one line of
    /// it changes one line of the file; text of one line is written on
    /// one, in double quotes. An item of a list is always in
    /// double quotes on one line: a list is written whole, with no item of
    /// it the author's.
    pub(crate) fn written(&self, spelt: Scalar) -> String {
        let mut out = String::new();
        self.write(spelt, &mut out);
        out
    }

    fn write(&self, spelt: Scalar, out: &mut String) {
        match self {
            Self::Text(text) => text_into(out, text, spelt),
            Self::Integer(number) => out.push_str(&number.to_string()),
            Self::Bool(flag) => out.push_str(if *flag { "true" } else { "false" }),
            Self::List(items) => {
                out.push('[');
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    item.write(Scalar::Basic, out);
                }
                out.push(']');
            }
            Self::Table(entries) | Self::Inline(entries) if entries.is_empty() => {
                out.push_str("{}");
            }
            Self::Table(entries) | Self::Inline(entries) => {
                out.push_str("{ ");
                for (index, (step, item)) in entries.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    out.push_str(&key(step));
                    out.push_str(" = ");
                    item.write(Scalar::Basic, out);
                }
                out.push_str(" }");
            }
        }
    }

    /// Whether the value is written as sections of its own where a header
    /// can open it: a table, or a list that holds tables and nothing else,
    /// which is an array of tables. An empty list is an array, and so is a
    /// list that holds an [`Inline`](Self::Inline) table.
    pub(crate) fn sectioned(&self) -> bool {
        matches!(self, Self::Table(_)) || self.items_tables().is_some()
    }

    /// The tables of a list that holds tables and nothing else, which is
    /// an array of tables, each its entries; nothing for any other value,
    /// an empty list among them, which is an array.
    fn items_tables(&self) -> Option<Vec<&[(String, Self)]>> {
        let Self::List(items) = self else {
            return None;
        };
        let tables = items
            .iter()
            .map(|item| match item {
                Self::Table(entries) => Some(entries.as_slice()),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        (!tables.is_empty()).then_some(tables)
    }

    /// The value at the key path `keys` written as sections, each line
    /// ended by `end`: a table its header and the lines of its keys, an
    /// array of tables a `[[…]]` header and its item's lines for each item.
    /// A table's own tables and arrays of tables follow its lines, each
    /// after a blank line, as TOML has every line of a section before the
    /// next header. A value that is not [`sectioned`](Self::sectioned)
    /// writes nothing.
    ///
    /// It is written only until `out` passes `most` bytes. Each header
    /// names its table's whole key path, which the file may write as long
    /// as it likes, so what a value of many tables is written as grows
    /// with that path for each of them: what passes the bytes a file may
    /// have is refused for them, so it is written no further.
    pub(crate) fn sections_within(
        &self,
        keys: &mut Vec<String>,
        end: &str,
        most: usize,
        out: &mut String,
    ) {
        if let Self::Table(entries) = self {
            out.push('[');
            out.push_str(&dotted(keys));
            out.push(']');
            out.push_str(end);
            body(entries, keys, end, most, Scalar::Basic, out);
        }
        for (index, entries) in self
            .items_tables()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
        {
            if out.len() > most {
                return;
            }
            if index > 0 {
                out.push_str(end);
            }
            out.push_str("[[");
            out.push_str(&dotted(keys));
            out.push_str("]]");
            out.push_str(end);
            body(entries, keys, end, most, Scalar::Basic, out);
        }
    }

    /// What a table says, written below its header, which names it by the
    /// key path `keys`: the lines of its keys, a text on a line of its own as
    /// `texts` spells one, and its sections, as
    /// [`sections_within`](Self::sections_within) writes them and as far.
    /// Any other value writes nothing.
    pub(crate) fn lines_within(
        &self,
        keys: &mut Vec<String>,
        end: &str,
        most: usize,
        texts: Scalar,
        out: &mut String,
    ) {
        if let Self::Table(entries) = self {
            body(entries, keys, end, most, texts, out);
        }
    }

    /// Whether its lists and tables are nested more than `most` deep, a
    /// list or a table in no other one deep: found on a stack of its own,
    /// and never looked for past `most`, so that no value is too deep to be
    /// asked about.
    pub(crate) fn nested_past(&self, most: usize) -> bool {
        let mut open = vec![(self, 0_usize)];
        while let Some((value, outer)) = open.pop() {
            let depth = outer.saturating_add(1);
            match value {
                Self::List(items) if depth <= most => {
                    open.extend(items.iter().map(|item| (item, depth)));
                }
                Self::Table(entries) | Self::Inline(entries) if depth <= most => {
                    open.extend(entries.iter().map(|(_, item)| (item, depth)));
                }
                Self::List(_) | Self::Table(_) | Self::Inline(_) => return true,
                Self::Text(_) | Self::Integer(_) | Self::Bool(_) => {}
            }
        }
        false
    }

    /// The key path within the value of the first key a table of it holds
    /// twice, which no TOML reader takes; an item of a list is the step of
    /// its index. Nothing where every table holds each key once.
    pub(crate) fn repeated(&self) -> Option<Vec<String>> {
        let within: Vec<(String, &Self)> = match self {
            Self::Table(entries) | Self::Inline(entries) => {
                let mut seen = BTreeSet::new();
                if let Some((step, _)) = entries.iter().find(|(step, _)| !seen.insert(step)) {
                    return Some(vec![step.clone()]);
                }
                entries
                    .iter()
                    .map(|(step, item)| (step.clone(), item))
                    .collect()
            }
            Self::List(items) => items
                .iter()
                .enumerate()
                .map(|(index, item)| (index.to_string(), item))
                .collect(),
            _ => return None,
        };
        within.into_iter().find_map(|(step, item)| {
            let mut steps = item.repeated()?;
            steps.insert(0, step);
            Some(steps)
        })
    }
}

/// The lines of the keys of a table's `entries` at the key path `keys`,
/// each text as `texts` spells one, and after them the sections of its own
/// tables and arrays of tables, written only until `out` passes `most`
/// bytes.
fn body(
    entries: &[(String, Value)],
    keys: &mut Vec<String>,
    end: &str,
    most: usize,
    texts: Scalar,
    out: &mut String,
) {
    for (step, item) in entries.iter().filter(|(_, item)| !item.sectioned()) {
        out.push_str(&key(step));
        out.push_str(" = ");
        item.write(texts, out);
        out.push_str(end);
    }
    for (step, item) in entries.iter().filter(|(_, item)| item.sectioned()) {
        if out.len() > most {
            return;
        }
        out.push_str(end);
        keys.push(step.clone());
        item.sections_within(keys, end, most, out);
        keys.pop();
    }
}

/// Whether `byte` is a control character no TOML string or comment holds
/// as it is: any below a space but the tab, and DEL.
pub(crate) const fn control(byte: u8) -> bool {
    (byte < 0x20 && byte != b'\t') || byte == 0x7f
}

/// Whether `text` can be written between single quotes, which escape
/// nothing: it holds no `'` and no control character but the tab.
fn literal_holds(text: &str) -> bool {
    !text.bytes().any(|byte| byte == b'\'' || control(byte))
}

/// `text` as a TOML basic string, in double quotes on one line, which a
/// TOML reader reads back as exactly `text`.
///
/// TOML 1.0 names what a basic string cannot hold as it is: a `"`, a `\`,
/// and the control characters U+0000 to U+0008, U+000A to U+001F and
/// U+007F. Each is escaped, by its short escape where TOML 1.0 has one,
/// `\b`, `\n`, `\f`, `\r`, `\"` and `\\`, and by its code otherwise,
/// `\u0000`, in four upper-case digits. A tab is written `\t`, which TOML
/// allows either way, so that it is seen. Every other character is written
/// as it is, those from U+0080 on among them: TOML lets a string hold
/// them, and an escape would only hide what an editor shows.
///
/// It is the one writer of a TOML string: a value [`Toml`](crate::Toml)
/// sets and a key it adds are written through it.
///
/// ```
/// assert_eq!(lunarlight_toml::quoted("a \"b\"\n"), r#""a \"b\"\n""#);
/// assert_eq!(lunarlight_toml::quoted("\u{8}\u{1b}\u{85}"), "\"\\b\\u001B\u{85}\"");
/// ```
#[must_use]
pub fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len().saturating_add(2));
    quote_into(&mut out, text);
    out
}

/// `text` written as [`quoted`] writes it, onto the end of `out`: for a
/// writer that builds a line or a file in one buffer.
pub fn quote_into(out: &mut String, text: &str) {
    out.push('"');
    for character in text.chars() {
        escape_into(out, character);
    }
    out.push('"');
}

/// `text` in the quotes `spelt` names where it can be in them, as
/// [`Value::written`] says, onto the end of `out`.
fn text_into(out: &mut String, text: &str, spelt: Scalar) {
    let lines = text.contains('\n');
    match spelt {
        Scalar::Literal if literal_holds(text) => {
            out.push('\'');
            out.push_str(text);
            out.push('\'');
        }
        Scalar::MultiLiteral if lines && literal_lines_hold(text) => {
            out.push_str("'''\n");
            out.push_str(text);
            out.push_str("'''");
        }
        Scalar::MultiBasic | Scalar::MultiLiteral if lines => lines_into(out, text),
        _ => quote_into(out, text),
    }
}

/// Whether `text` can be written between three single quotes, which
/// escape nothing: it holds no control character but a line feed and a
/// tab, no three single quotes in a row, and does not end in one, which
/// would be read as one of the three that close it.
fn literal_lines_hold(text: &str) -> bool {
    !text.contains("'''")
        && !text.ends_with('\'')
        && !text.bytes().any(|byte| byte != b'\n' && control(byte))
}

/// `text` between three double quotes, a line feed after those that open
/// it, which TOML does not read as text, and each of its line feeds as it
/// is. A double quote is written as it is but where it would be the third
/// in a row, or the last of the text, where it would close the string.
fn lines_into(out: &mut String, text: &str) {
    out.push_str("\"\"\"\n");
    let mut run = 0_usize;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '"' => {
                run = run.saturating_add(1);
                if run == 3 || characters.peek().is_none() {
                    out.push_str("\\\"");
                    run = 0;
                } else {
                    out.push('"');
                }
            }
            '\n' => {
                run = 0;
                out.push('\n');
            }
            other => {
                run = 0;
                escape_into(out, other);
            }
        }
    }
    out.push_str("\"\"\"");
}

/// `character` as a basic string holds it: by its escape where it needs
/// one, as [`quoted`] says, and as it is otherwise.
fn escape_into(out: &mut String, character: char) {
    match character {
        '"' => out.push_str("\\\""),
        '\\' => out.push_str("\\\\"),
        '\u{8}' => out.push_str("\\b"),
        '\t' => out.push_str("\\t"),
        '\n' => out.push_str("\\n"),
        '\u{c}' => out.push_str("\\f"),
        '\r' => out.push_str("\\r"),
        other if u8::try_from(other).is_ok_and(control) => {
            // A control character is below 0x80, so two of its four
            // digits are always `00`.
            let code = u32::from(other);
            out.push_str("\\u00");
            for nibble in [code >> 4, code & 0xf] {
                out.extend(char::from_digit(nibble, 16).map(|digit| digit.to_ascii_uppercase()));
            }
        }
        other => out.push(other),
    }
}

/// Whether `byte` may be in a bare key: an ASCII letter or digit, `_` or
/// `-`.
pub(crate) const fn bare_key(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-'
}

/// The key `step` as TOML writes it: bare where every byte of it may be,
/// and in double quotes otherwise.
pub(crate) fn key(step: &str) -> String {
    if !step.is_empty() && step.bytes().all(bare_key) {
        return step.to_owned();
    }
    quoted(step)
}

/// The keys `steps` as one dotted key.
pub(crate) fn dotted<S: AsRef<str>>(steps: &[S]) -> String {
    let keys: Vec<String> = steps.iter().map(|step| key(step.as_ref())).collect();
    keys.join(".")
}

/// The integer a bare value `word` writes, as TOML reads one: a sign and
/// decimal digits without a leading zero, or `0x`, `0o` or `0b` and digits
/// of that base without a sign; a `_` only between two digits. Nothing for
/// any other word, and for one past 64 bits.
pub(crate) fn integer(word: &str) -> Option<i64> {
    let based = [("0x", 16), ("0o", 8), ("0b", 2)]
        .into_iter()
        .find_map(|(prefix, radix)| word.strip_prefix(prefix).map(|digits| (digits, radix)));
    let (negative, digits, radix) = if let Some((digits, radix)) = based {
        (false, digits, radix)
    } else {
        let (negative, digits) = match word.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, word.strip_prefix('+').unwrap_or(word)),
        };
        if digits.len() > 1 && digits.starts_with('0') {
            return None;
        }
        (negative, digits, 10)
    };
    let parted = digits.split('_');
    let mut clean = String::with_capacity(digits.len());
    for part in parted {
        if part.is_empty() || !part.chars().all(|digit| digit.is_digit(radix)) {
            return None;
        }
        clean.push_str(part);
    }
    let magnitude = u64::from_str_radix(&clean, radix).ok()?;
    if negative {
        0_i64.checked_sub_unsigned(magnitude)
    } else {
        i64::try_from(magnitude).ok()
    }
}

#[cfg(test)]
pub(crate) mod tests;
